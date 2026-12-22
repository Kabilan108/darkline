//! Windows: the executable's DLL search order. It is shipped standalone and runs from the
//! Downloads folder, where a planted DLL named as one it imports (dnsapi, dwrite, oleaut32,
//! combase, ws2_32: not KnownDLLs) would load before System32's (tests/load_flags.rs).
//!
//! `READER_RELEASE_BUILD` when the Release workflow's `READER_VERSION` stamped this build's version
//! (scripts/set-crate-version.sh), as the app's build.rs sets it: only such a build replaces
//! itself (`update`).

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=READER_VERSION");
    if std::env::var("READER_VERSION").is_ok_and(|v| v == std::env::var("CARGO_PKG_VERSION").unwrap()) {
        println!("cargo:rustc-env=READER_RELEASE_BUILD=1");
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    }
}
