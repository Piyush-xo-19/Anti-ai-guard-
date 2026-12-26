//! Compiles the Windows event tracing calls that src/runtime/etw.rs uses.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/runtime/etw.c");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        cc::Build::new()
            .file("src/runtime/etw.c")
            .compile("guard_etw");
        println!("cargo:rustc-link-lib=advapi32");
    }
}
