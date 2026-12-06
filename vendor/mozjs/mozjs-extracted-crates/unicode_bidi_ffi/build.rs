fn main() {
    // BAO PATCH (issue #66, 2026-12-06): cbindgen shells out to `cargo metadata`,
    // whose rustc probe runs on the HOST target. Target-build rustflags (cargo
    // xwin's `-C linker-flavor=lld-link`, `-Lnative=…`) poison that probe with
    // "linker flavor `lld-link` is incompatible with the current target". Metadata
    // needs resolution data only, never link flags — strip the inherited rustflags
    // channel for the child process.
    std::env::remove_var("RUSTFLAGS");
    std::env::remove_var("CARGO_ENCODED_RUSTFLAGS");
    let out_dir = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let include_dir = out_dir.join("include");
    std::fs::create_dir_all(&include_dir).unwrap();
    println!("cargo:include={}", include_dir.to_str().unwrap());
    cbindgen::generate(".")
        .expect("Unable to generate bindings")
        .write_to_file(include_dir.join("unicode_bidi_ffi_generated.h"));
}
