//! `uniffi-bindgen` for this workspace, pinned to the same UniFFI version as
//! `locuazflow-ffi` so the generated code always matches the library:
//!
//! ```sh
//! cargo run -p uniffi-bindgen -- generate --library liblocuazflow_ffi.so \
//!     --language kotlin --out-dir out/
//! ```

fn main() {
    uniffi::uniffi_bindgen_main()
}
