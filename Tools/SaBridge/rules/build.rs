use std::process::Command;

fn main() {
    for path in ["build.rs", "prepare.py", "engine.patch", "../variants/overlays.json", "../variants/rules", "../Cargo.lock", "Cargo.toml"] {
        println!("cargo:rerun-if-changed={path}");
    }
    let python = if cfg!(windows) { "python" } else { "python3" };
    let ok = Command::new(python)
        .args(["-B", "-X", "utf8", "prepare.py"])
        .status().expect("Python is required to prepare the locked SA engine");
    assert!(ok.success(), "SA engine preparation failed");
}
