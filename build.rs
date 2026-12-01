use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=ChalzWall.manifest");
    println!("cargo:rerun-if-changed=assets/chalzwall.ico");
    println!("cargo:rerun-if-changed=assets/chalzwall.rc");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let manifest =
            PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("ChalzWall.manifest");
        println!("cargo:rustc-link-arg-bin=ChalzWall=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg-bin=ChalzWall=/MANIFESTINPUT:{}",
            manifest.display()
        );
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let res_path = out_dir.join("chalzwall.res");

    if let Some(rc) = find_rc_exe() {
        let status = Command::new(rc)
            .args([
                "/nologo",
                "/fo",
                res_path.to_str().unwrap(),
                "assets/chalzwall.rc",
            ])
            .status();
        if matches!(status, Ok(s) if s.success()) && res_path.exists() {
            println!("cargo:rustc-link-arg-bin=ChalzWall={}", res_path.display());
        }
    }
}

fn find_rc_exe() -> Option<PathBuf> {
    if let Ok(path) = env::var("PATH") {
        for dir in env::split_paths(&path) {
            let cand = dir.join("rc.exe");
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    let kits = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = std::fs::read_dir(&kits) {
        let mut versions: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path().join("x64").join("rc.exe"))
            .filter(|p| p.is_file())
            .collect();
        versions.sort();
        if let Some(latest) = versions.pop() {
            return Some(latest);
        }
    }
    None
}
