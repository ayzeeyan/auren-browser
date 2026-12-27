fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // Unoptimised builds need more than the default 1 MB to open a transparent window.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/STACK:8388608");
    }
}
