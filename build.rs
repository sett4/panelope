use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    println!("cargo:rerun-if-changed=packaging/panelope.rc");
    println!("cargo:rerun-if-changed=packaging/panelope.ico");
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("panelope.res");
    let compiler = if cfg!(windows) { "rc.exe" } else { "llvm-rc" };
    let status = Command::new(compiler)
        .arg("/fo")
        .arg(&output)
        .arg("packaging/panelope.rc")
        .status()
        .unwrap_or_else(|error| panic!("failed to run {compiler}: {error}"));
    assert!(status.success(), "failed to compile the Panelope icon");
    println!("cargo:rustc-link-arg-bin=panelope={}", output.display());
}
