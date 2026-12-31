use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=assets/NeonClock.ico");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let res = out.join("neonclock.res");
    let rc = env::var_os("RC_EXE").map(PathBuf::from).unwrap_or_else(|| {
        [
            r"C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\rc.exe",
            r"C:\Program Files (x86)\Windows Kits\10\bin\10.0.22621.0\x64\rc.exe",
        ].into_iter().map(PathBuf::from).find(|p| p.exists()).expect("rc.exe not found")
    });
    let status = Command::new(rc)
        .args(["/nologo", "/fo", res.to_str().unwrap(), "app.rc"])
        .status()
        .expect("rc.exe not found; install Windows SDK or remove build.rs");
    assert!(status.success(), "rc.exe failed");
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-arg-bins={}", res.display());
}
