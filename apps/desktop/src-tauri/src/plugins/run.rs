//! Runs a plugin's module: a function from bytes to bytes, with nothing else it could reach.

use std::time::{Duration, Instant};

use wasmi::{
    CompilationMode, Config, EnforcedLimits, Engine, Instance, Linker, Memory, Module, Store,
    StoreLimits, StoreLimitsBuilder, TypedFunc, TypedResumableCall, WasmParams, WasmResults,
};
use wasmparser::{Parser, Payload};

pub const BIGGEST_MODULE: usize = 4 << 20;
/// Of one function. Each call has to clear them all, which costs a module next to nothing.
const MOST_LOCALS: u64 = 1000;

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Steps, by wasmi's measure: about one for each instruction.
    pub steps: u64,
    pub memory: usize,
    pub output: usize,
    pub time: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            steps: 400_000_000,
            memory: 32 << 20,
            output: 256 << 10,
            time: Duration::from_secs(4),
        }
    }
}

/// Steps between two looks at the clock.
const SLICE: u64 = 2_000_000;

fn engine() -> Engine {
    let mut config = Config::default();
    config
        .consume_fuel(true)
        // Translating a function costs steps this way.
        .compilation_mode(CompilationMode::LazyTranslation)
        .enforced_limits(EnforcedLimits::strict())
        .ignore_custom_sections(true)
        // Checking a jump with many targets takes a step for each value it carries.
        .wasm_multi_value(false)
        .wasm_multi_memory(false)
        .wasm_memory64(false)
        .wasm_custom_page_sizes(false)
        .wasm_wide_arithmetic(false)
        .wasm_tail_call(false)
        .wasm_simd(false)
        .wasm_relaxed_simd(false);
    Engine::new(&config)
}

fn broken(e: impl std::fmt::Display) -> String {
    format!("its module can't be used: {e}")
}

fn load(engine: &Engine, bytes: &[u8]) -> Result<Module, String> {
    if bytes.len() > BIGGEST_MODULE {
        let most = BIGGEST_MODULE >> 20;
        return Err(broken(format!("it is larger than {most} MB")));
    }
    for part in Parser::new(0).parse_all(bytes) {
        match part.map_err(broken)? {
            Payload::StartSection { .. } => {
                return Err(broken("it wants to start by itself"));
            }
            Payload::CodeSectionEntry(function) => {
                let mut count = 0;
                for locals in function.get_locals_reader().map_err(broken)? {
                    count += u64::from(locals.map_err(broken)?.0);
                }
                if count > MOST_LOCALS {
                    let why = format!("a function has more than {MOST_LOCALS} variables");
                    return Err(broken(why));
                }
            }
            _ => {}
        }
    }
    let module = Module::new(engine, bytes).map_err(broken)?;
    if let Some(import) = module.imports().next() {
        let (from, name) = (import.module(), import.name());
        let wanted: String = format!("{from}.{name}").chars().take(80).collect();
        return Err(broken(format!(
            "it wants something from outside: {wanted:?}"
        )));
    }
    Ok(module)
}

/// Whether a module could run at all.
pub fn check(bytes: &[u8]) -> Result<(), String> {
    let engine = engine();
    let mut running = Running::start(&engine, &load(&engine, bytes)?, Limits::default())?;
    running.entries().map(|_| ())
}

struct Running {
    store: Store<StoreLimits>,
    instance: Instance,
    steps: u64,
    until: Instant,
}

impl Running {
    fn start(engine: &Engine, module: &Module, limits: Limits) -> Result<Running, String> {
        let room = StoreLimitsBuilder::new()
            .memory_size(limits.memory)
            .memories(1)
            .tables(4)
            .table_elements(20_000)
            .instances(1)
            .build();
        let mut store = Store::new(engine, room);
        store.limiter(|room| room);
        store.set_fuel(SLICE).map_err(broken)?;
        // There is no start function, so this only lays out its memory.
        let instance = Linker::new(engine).instantiate_and_start(&mut store, module);
        Ok(Running {
            instance: instance.map_err(broken)?,
            store,
            steps: limits.steps,
            until: Instant::now() + limits.time,
        })
    }

    #[allow(clippy::type_complexity)]
    fn entries(
        &mut self,
    ) -> Result<(Memory, TypedFunc<u32, u32>, TypedFunc<(u32, u32), u64>), String> {
        let (instance, store) = (&self.instance, &self.store);
        let memory = instance.get_memory(store, "memory");
        let memory = memory.ok_or_else(|| broken("it doesn't show its memory"))?;
        let missing = |name| move |e| broken(format!("{name}: {e}"));
        let give = instance.get_typed_func(store, "alloc");
        let answer = instance.get_typed_func(store, "answer");
        Ok((
            memory,
            give.map_err(missing("alloc"))?,
            answer.map_err(missing("answer"))?,
        ))
    }

    fn call<P: WasmParams, R: WasmResults>(
        &mut self,
        function: &TypedFunc<P, R>,
        params: P,
    ) -> Result<R, String> {
        let failed = |e: wasmi::Error| format!("it stopped with an error: {e}");
        self.refuel(0)?;
        let mut call = function.call_resumable(&mut self.store, params);
        loop {
            match call.map_err(failed)? {
                TypedResumableCall::Finished(result) => return Ok(result),
                TypedResumableCall::OutOfFuel(paused) => {
                    self.refuel(paused.required_fuel())?;
                    call = paused.resume(&mut self.store);
                }
                TypedResumableCall::HostTrap(_) => return Err("it stopped".to_string()),
            }
        }
    }

    /// Gives it another slice, which is at least as many steps as it needs to go on.
    fn refuel(&mut self, least: u64) -> Result<(), String> {
        let left = self.store.get_fuel().map_err(broken)?;
        let more = SLICE.max(least).saturating_sub(left);
        if more > self.steps || Instant::now() > self.until {
            return Err("it takes too long".to_string());
        }
        self.steps -= more;
        self.store.set_fuel(left + more).map_err(broken)
    }
}

/// What the module answers. An error is the plugin's fault, in words that go on after its name.
pub fn call(bytes: &[u8], input: &[u8], limits: Limits) -> Result<Vec<u8>, String> {
    let engine = engine();
    let mut running = Running::start(&engine, &load(&engine, bytes)?, limits)?;
    let (memory, give, answer) = running.entries()?;
    let length = u32::try_from(input.len()).map_err(broken)?;
    let at = running.call(&give, length)?;
    let outside = |_| "it points outside its memory".to_string();
    let written = memory.write(&mut running.store, at as usize, input);
    written.map_err(outside)?;
    let place = running.call(&answer, (at, length))?;
    let (at, length) = ((place >> 32) as usize, (place & 0xFFFF_FFFF) as usize);
    if length > limits.output {
        let most = limits.output >> 10;
        return Err(format!("its answer is larger than {most} KB"));
    }
    let mut out = vec![0; length];
    let read = memory.read(&running.store, at, &mut out);
    read.map_err(outside)?;
    Ok(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A module with these parts beside its memory.
    pub(crate) fn module(memory: &str, alloc: &str, answer: &str, more: &str) -> Vec<u8> {
        let text = format!(
            r#"(module (memory (export "memory") {memory})
                (func (export "alloc") (param i32) (result i32) {alloc})
                (func (export "answer") (param i32 i32) (result i64) {answer})
                {more})"#
        );
        wat::parse_str(text).unwrap()
    }

    const ECHO: &str = "(i64.or (i64.shl (i64.extend_i32_u (local.get 0)) (i64.const 32))
        (i64.extend_i32_u (local.get 1)))";

    fn quick() -> Limits {
        Limits {
            steps: 20_000_000,
            ..Default::default()
        }
    }

    fn fails(module: &[u8], why: &str) {
        let error = call(module, b"{}", quick()).unwrap_err();
        assert!(error.contains(why), "{error}");
    }

    #[test]
    fn a_module_answers_with_bytes_from_its_memory() {
        let echo = module("1", "i32.const 64", ECHO, "");
        check(&echo).unwrap();
        assert_eq!(call(&echo, b"{\"a\":1}", quick()).unwrap(), b"{\"a\":1}");
        // It starts anew each time.
        let count = module(
            "1",
            "i32.const 64",
            "(global.set 0 (i32.add (global.get 0) (i32.const 1)))
             (i32.store8 (i32.const 0) (global.get 0)) i64.const 1",
            "(global (mut i32) (i32.const 0))",
        );
        for _ in 0..2 {
            assert_eq!(call(&count, b"", quick()).unwrap(), [1]);
        }
    }

    #[test]
    fn what_never_ends_is_stopped() {
        let forever = "(loop (br 0)) unreachable";
        fails(
            &module("1", "i32.const 0", forever, ""),
            "it takes too long",
        );
        fails(&module("1", forever, ECHO, ""), "it takes too long");
        let deep = module(
            "1",
            "call 2",
            ECHO,
            "(func (result i32) (i32.add (call 2) (i32.const 1)))",
        );
        fails(&deep, "it stopped with an error");
    }

    #[test]
    fn memory_and_answers_have_a_limit() {
        // As much memory as it gets, and then the answer is how many pages that is.
        let grow = "(local i32) (loop (br_if 0 (i32.ne (i32.const -1)
            (memory.grow (i32.const 16)))))
            (i32.store (i32.const 0) (memory.size)) i64.const 4";
        let grown = call(&module("1", "i32.const 0", grow, ""), b"", quick()).unwrap();
        let pages = u32::from_le_bytes(grown.try_into().unwrap());
        assert!(pages as usize * 65536 <= quick().memory);
        fails(&module("60000", "i32.const 0", ECHO, ""), "can't be used");
        let table = "(table 1000000 funcref)";
        fails(&module("1", "i32.const 0", ECHO, table), "can't be used");

        let answer = |length: u64, at: u64| format!("i64.const {}", (at << 32 | length) as i64);
        let large = answer(300_000, 0);
        fails(
            &module("16", "i32.const 0", &large, ""),
            "larger than 256 KB",
        );
        for (length, at) in [(2, 65535), (100, 0xFFFF_FFFF), (0xFFFF_FFFF, 0)] {
            let outside = module("1", "i32.const 0", &answer(length, at), "");
            let error = call(&outside, b"", quick()).unwrap_err();
            assert!(error.contains("outside") || error.contains("larger"));
        }
        fails(&module("1", "i32.const -1", ECHO, ""), "outside its memory");
    }

    #[test]
    fn a_module_gets_nothing_from_outside() {
        let imports = br#"(module (import "wasi_snapshot_preview1" "clock_time_get" (func)))"#;
        let import = wat::parse_bytes(imports).unwrap();
        fails(&import, "wants something from outside");
        let start = module("1", "i32.const 0", ECHO, "(func) (start 2)");
        fails(&start, "start by itself");
        fails(b"(module)", "can't be used");
        fails(b"", "can't be used");
        let bare = wat::parse_str("(module)").unwrap();
        fails(&bare, "doesn't show its memory");
        let other = r#"(module (memory (export "memory") 1) (func (export "alloc")))"#;
        fails(&wat::parse_str(other).unwrap(), "alloc");
        fails(&vec![0; BIGGEST_MODULE + 1], "larger than 4 MB");
        let many = module("1", "i32.const 0", ECHO, &locals(1001, ""));
        fails(&many, "more than 1000 variables");
    }

    fn locals(count: usize, body: &str) -> String {
        format!("(func {} {body})", "(local i64)".repeat(count))
    }

    /// What a slice of ordinary steps takes here. The best of three: others may be at work, too.
    fn ordinary_slice() -> Duration {
        let add = "(loop (drop (i32.add (i32.const 1) (i32.const 2))) (br 0)) unreachable";
        let module = module("1", "i32.const 0", add, "");
        let limits = || Limits {
            time: Duration::from_secs(60),
            steps: SLICE,
            ..Default::default()
        };
        let one = |_| {
            let start = Instant::now();
            call(&module, b"", limits()).unwrap_err();
            start.elapsed()
        };
        (0..3).map(one).min().unwrap()
    }

    /// Work that costs few steps for the time it takes. The clock is the second limit, and is looked
    /// at after each slice, so no slice may take too much longer than one of ordinary steps.
    #[test]
    fn cheap_steps_do_not_take_long() {
        let forever = |body: &str| format!("(loop {body} (br 0)) unreachable");
        let fill = "(memory.fill (i32.const 0) (i32.const 1) (i32.const 33000000))";
        let copy = "(memory.copy (i32.const 0) (i32.const 1) (i32.const 33000000))";
        let table = "(table.fill 0 (i32.const 0) (ref.null func) (i32.const 20000))";
        let hostile = [
            module("510", "i32.const 0", &forever(fill), ""),
            module("510", "i32.const 0", &forever(copy), ""),
            module("1", "i32.const 0", &forever(table), "(table 20000 funcref)"),
            module("1", "i32.const 0", &forever("(call 2)"), &locals(1000, "")),
            module(
                "1",
                "i32.const 0",
                &forever("(drop (memory.grow (i32.const 1)))"),
                "",
            ),
        ];
        let time = Duration::from_millis(300);
        let most = time + 400 * ordinary_slice();
        for (i, module) in hostile.iter().enumerate() {
            let limits = Limits {
                time,
                ..Default::default()
            };
            let start = Instant::now();
            let error = call(module, b"", limits).unwrap_err();
            let took = start.elapsed();
            println!("{i}: {took:?} of {most:?}");
            assert!(error.contains("too long"), "{i}: {error}");
            assert!(took < most, "{i}: {took:?} of {most:?}");
        }
    }

    /// Loading isn't paid for in steps, so it has to be quick by itself.
    #[test]
    fn the_largest_module_loads_quickly() {
        let functions = |count: usize, body: &str| {
            let one = format!("(func {body})");
            module("1", "i32.const 64", ECHO, &one.repeat(count))
        };
        let nested = format!("{}{}", "(block ".repeat(900), ")".repeat(900));
        let targets = "0 ".repeat(100_000);
        let table = format!("(block (br_table {targets} (i32.const 0)))");
        let results = format!("(result {})", "i32 ".repeat(32));
        let wide = format!(
            "(block {results} {} (br_table {} (i32.const 0))) {}",
            "(i32.const 0)".repeat(32),
            "0 ".repeat(100_000),
            "drop ".repeat(32)
        );
        let wide = functions(38, &wide);
        let start = Instant::now();
        fails(&wide, "can't be used");
        assert!(start.elapsed() < Duration::from_secs(1));
        for (i, module) in [
            functions(9000, &"(drop (i32.const 1))".repeat(60)),
            functions(1000, &nested),
            functions(20, &table),
        ]
        .iter()
        .enumerate()
        {
            let start = Instant::now();
            assert_eq!(call(module, b"{}", quick()).unwrap(), b"{}");
            println!("{i}: {} bytes, {:?}", module.len(), start.elapsed());
            assert!(start.elapsed() < Duration::from_secs(4));
        }
    }
}
