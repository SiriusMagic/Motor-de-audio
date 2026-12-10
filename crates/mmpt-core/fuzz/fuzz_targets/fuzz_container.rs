#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(c) = mmpt_core::container::Container::open(data) {
        for i in 0..c.tracks().len() {
            let _ = c.payload(i);
            let _ = c.decode_audio(i);
        }
    }
});
