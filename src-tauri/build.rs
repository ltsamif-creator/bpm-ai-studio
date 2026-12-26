//! Встраивает значок приложения (assets/bpm-ai-studio.ico) в ресурсы exe:
//! он используется Проводником, ярлыками и значком в системном трее.

use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../assets/bpm-ai-studio.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir =
        PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is set"));
    let icon = manifest_dir
        .join("..")
        .join("assets")
        .join("bpm-ai-studio.ico");
    if !icon.is_file() {
        println!(
            "cargo:warning=assets/bpm-ai-studio.ico not found; exe icon resource will be missing"
        );
        return;
    }

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR is set"));
    let rc_path = out_dir.join("bpm-ai-studio.rc");
    let obj_path = out_dir.join("bpm-ai-studio-icon.o");
    let icon_path = icon.to_string_lossy().replace('\\', "/");
    let rc_contents = format!("1 ICON \"{}\"\n", icon_path);
    if let Err(error) = std::fs::write(&rc_path, rc_contents) {
        println!("cargo:warning=failed to write icon resource script: {error}");
        return;
    }

    let windres = std::env::var("WINDRES").unwrap_or_else(|_| "windres".to_string());
    match Command::new(&windres)
        .arg("-i")
        .arg(&rc_path)
        .arg("-O")
        .arg("coff")
        .arg("-o")
        .arg(&obj_path)
        .status()
    {
        Ok(status) if status.success() && obj_path.is_file() => {
            println!("cargo:rustc-link-arg={}", obj_path.display());
        }
        Ok(status) => {
            println!("cargo:warning=windres exited with {status}; building without embedded icon");
        }
        Err(error) => {
            println!(
                "cargo:warning=windres is not available ({error}); building without embedded icon"
            );
        }
    }
}
