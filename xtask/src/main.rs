//! Build the core module, validate its embedded WIT and package the three release files.
use std::{env, fs, path::Path, process::Command};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    env::set_current_dir(root)?;
    let target = root.join("target");
    let status = Command::new(env!("CARGO"))
        .args([
            "build",
            "--locked",
            "--release",
            "--target",
            "wasm32-unknown-unknown",
            "-p",
            "pattern-grid",
            "--target-dir",
        ])
        .arg(&target)
        .status()?;
    if !status.success() {
        return Err("Wasm compilation failed".into());
    }
    let module = fs::read(target.join("wasm32-unknown-unknown/release/pattern_grid.wasm"))?;
    let component = wit_component::ComponentEncoder::default()
        .module(&module)?
        .validate(true)
        .encode()?;
    let out = target.join("pattern-grid");
    fs::create_dir_all(out.join("icons"))?;
    for path in ["plugin.json", "icons/pattern-grid.svg"] {
        fs::copy(path, out.join(path))?;
    }
    fs::write(out.join("pattern-grid.wasm"), &component)?;
    fs::write("pattern-grid.wasm", &component)?;
    println!("{} ({} bytes of Wasm)", out.display(), component.len());
    Ok(())
}
