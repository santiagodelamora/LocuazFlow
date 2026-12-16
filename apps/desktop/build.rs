//! Compiles the Slint UI into Rust code at build time.

fn main() {
    slint_build::compile("ui/app.slint").expect("Slint UI failed to compile");
}
