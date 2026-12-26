//! How the app calls the plugin: it asks for room, writes a question there, and reads the answer
//! where it is told to. What the plugin does is in `log.rs`.

mod log;

/// Room for a question of so many bytes. The app calls this once and never gives it back.
#[unsafe(no_mangle)]
pub extern "C" fn alloc(length: usize) -> *mut u8 {
    Box::leak(vec![0; length].into_boxed_slice()).as_mut_ptr()
}

/// Where the answer is, in the upper half, and how long it is, in the lower one.
///
/// # Safety
/// The app calls it with what `alloc` has given, filled.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn answer(at: *const u8, length: usize) -> u64 {
    let question = unsafe { std::slice::from_raw_parts(at, length) };
    let question = serde_json::from_slice(question).expect("the app asks in JSON");
    let answer = log::answer(&question).to_string().into_bytes().leak();
    ((answer.as_ptr() as u64) << 32) | answer.len() as u64
}
