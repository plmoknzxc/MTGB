fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // The Windows default is 1 MiB. Nested priority and mana searches can
    // exhaust it even in release builds. The self-play examples call the
    // same search. Leave the initial commit size at the system default.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let flag = if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
            "/STACK:8388608"
        } else {
            "-Wl,--stack,8388608"
        };
        println!("cargo:rustc-link-arg-bin=mtgb-sa={flag}");
        println!("cargo:rustc-link-arg-examples={flag}");
    }
}
