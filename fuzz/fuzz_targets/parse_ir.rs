#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    // Arbitrary bytes must return an error cleanly, never panic or hang.
    let _ = ir::parse_project_bytes(data);
    let _ = ir::parse_and_validate(data);
});
