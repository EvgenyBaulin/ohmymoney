//! `uniffi-bindgen` pinned to the version of the bridge, so the Swift it writes always matches
//! the scaffolding compiled into the library.

fn main() {
    uniffi::uniffi_bindgen_main()
}
