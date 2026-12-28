use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=native/media.m");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let obj = out.join("media.o");
    let lib = out.join("libmetismedia.a");
    assert!(
        Command::new("xcrun")
            .args([
                "--sdk",
                "macosx",
                "clang",
                "-fobjc-arc",
                "-Wno-deprecated-declarations",
                "-c",
                "native/media.m",
                "-o"
            ])
            .arg(&obj)
            .status()
            .unwrap()
            .success()
    );
    assert!(
        Command::new("ar")
            .arg("rcs")
            .arg(lib)
            .arg(obj)
            .status()
            .unwrap()
            .success()
    );
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=metismedia");
    for f in [
        "Foundation",
        "AVFoundation",
        "ImageIO",
        "CoreGraphics",
        "CoreMedia",
        "CoreVideo",
        "AppKit",
        "AVKit",
        "QuartzCore",
        "Vision",
    ] {
        println!("cargo:rustc-link-lib=framework={f}");
    }
}
