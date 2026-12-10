#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    // Un fichero que decodifica bien debe poder volver a codificarse y
    // decodificarse igual (ida y vuelta). Lo que no decodifica, solo no debe hacer pánico.
    if let Ok(pcm) = mmpt_core::gosbi::decode(data) {
        if let Ok(bytes) = mmpt_core::gosbi::encode(&pcm) {
            let again = mmpt_core::gosbi::decode(&bytes).expect("GSBI recodificado debe decodificar");
            assert_eq!(again.samples, pcm.samples);
        }
    }
});
