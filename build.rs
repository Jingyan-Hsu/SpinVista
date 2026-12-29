fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap() != "macos" {
        return;
    }
    println!("cargo:rerun-if-changed=src/touch.m");
    let obj = format!("{}/touch.o", std::env::var("OUT_DIR").unwrap());
    let arch = if std::env::var("CARGO_CFG_TARGET_ARCH").unwrap() == "aarch64" {
        "arm64"
    } else {
        "x86_64"
    };
    assert!(std::process::Command::new("xcrun")
        .args([
            "clang",
            "-arch",
            arch,
            "-fobjc-arc",
            "-c",
            "src/touch.m",
            "-o",
            &obj
        ])
        .status()
        .unwrap()
        .success());
    println!("cargo:rustc-link-arg={obj}");
}
