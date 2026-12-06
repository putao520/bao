// Build scripts run on the host before bun_* crates are compiled; std is the only option.
#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    clippy::disallowed_macros
)]
// Dual-mode channel probe (stable ⇄ nightly). Nightly-only `#![feature]`
// attributes in this crate are written as `#![cfg_attr(bao_nightly, …)]`
// (lib.rs `coverage_attribute`; `webcore_faces.rs` `coverage(off)`). Stable
// consumers get the attribute-free form — E0554 never fires. Channel is
// detected from the compiler version string (nightlies carry "-nightly");
// the probe is fail-closed — an unreadable version panics HERE with the
// compiler invocation instead of silently selecting the stable arm on a
// nightly (issue #65; same discipline as bun_alloc/build.rs).
fn main() {
    let rustc = std::env::var("RUSTC")
        .expect("RUSTC must be set by cargo for build scripts");
    let output = std::process::Command::new(&rustc)
        .arg("--version")
        .output()
        .unwrap_or_else(|e| panic!("failed to run {rustc} --version: {e}"));
    if !output.status.success() {
        panic!(
            "{rustc} --version exited with {} — channel probe cannot proceed",
            output.status
        );
    }
    let version = String::from_utf8(output.stdout)
        .unwrap_or_else(|e| panic!("unparseable {rustc} --version output: {e}"));
    if version.contains("nightly") {
        println!("cargo:rustc-cfg=bao_nightly");
    }
    println!("cargo:rustc-check-cfg=cfg(bao_nightly)");
}
