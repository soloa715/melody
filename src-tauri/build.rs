fn main() {
    // whisper.cpp's Metal code asks which macOS it runs on through a function in clang's
    // own runtime library, which Rust leaves out when it links.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        let dir = std::process::Command::new("clang")
            .arg("--print-runtime-dir")
            .output()
            .ok()
            .and_then(|o| String::from_utf8(o.stdout).ok());
        if let Some(dir) = dir {
            println!("cargo:rustc-link-search=native={}", dir.trim());
            println!("cargo:rustc-link-lib=clang_rt.osx");
        }
    }
    tauri_build::build()
}
