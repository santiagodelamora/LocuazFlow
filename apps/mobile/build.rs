//! Compiles the Slint UI and, on iOS, tells the linker where the app
//! bundle keeps its embedded frameworks (sherpa-onnx ships as one).

fn main() {
    slint_build::compile("ui/app.slint").expect("Slint UI failed to compile");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("ios") {
        println!("cargo:rustc-link-arg-bins=-Wl,-rpath,@executable_path/Frameworks");
    }
}
