//! A plugin's module for tests, without a compiler for WebAssembly.

/// Has one answer for being opened and another for a click.
pub fn replies(open: &str, press: &str) -> Vec<u8> {
    let data = |at: usize, text: &str| {
        let hex: String = text.bytes().map(|b| format!("\\{b:02x}")).collect();
        format!("(data (i32.const {at}) \"{hex}\")")
    };
    let reply = |at: usize, text: &str| format!("(i64.const {})", at << 32 | text.len());
    let (first, second) = (0, 1 << 16);
    // The event's kind begins at the 33rd byte of a question: "open" or "press".
    let module = format!(
        r#"(module (memory (export "memory") 48) {} {}
            (func (export "alloc") (param i32) (result i32) (i32.const 0x80000))
            (func (export "answer") (param i32 i32) (result i64)
                (select {} {} (i32.eq (i32.const {})
                    (i32.load8_u (i32.add (local.get 0) (i32.const 32)))))))"#,
        data(first, open),
        data(second, press),
        reply(second, press),
        reply(first, open),
        b'p',
    );
    wat::parse_str(module).unwrap()
}
