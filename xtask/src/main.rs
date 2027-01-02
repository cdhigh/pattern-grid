//! Build the core module, validate its embedded WIT and package the three release files.
use std::{env, fs, path::Path, process::Command};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dev = env::args().skip(1).any(|a| a == "--dev");
    let root = env::var_os("CARGO_MANIFEST_DIR")
        .and_then(|dir| Path::new(&dir).parent().map(Path::to_path_buf))
        .unwrap_or(env::current_dir()?);
    env::set_current_dir(&root)?;
    let target = root.join("target");
    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let profile = if dev { "wasm-dev" } else { "release" };
    let status = Command::new(cargo)
        .args([
            "build",
            "--locked",
            "--profile",
            profile,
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
    let module = fs::read(target.join(format!(
        "wasm32-unknown-unknown/{profile}/pattern_grid.wasm"
    )))?;
    let component = wit_component::ComponentEncoder::default()
        .module(&module)?
        .validate(true)
        .encode()?;
    let out = target.join("pattern-grid");
    for stale in ["swatches", "docs"] {
        let p = out.join(stale);
        if p.exists() {
            fs::remove_dir_all(&p)?;
        }
    }
    let out_icons = out.join("icons");
    if out_icons.exists() {
        fs::remove_dir_all(&out_icons)?;
    }
    fs::create_dir_all(&out_icons)?;
    for path in ["plugin.json", "README.md"] {
        fs::copy(path, out.join(path))?;
    }
    for entry in fs::read_dir("icons")? {
        let entry = entry?;
        let path = entry.path();
        if matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("svg" | "png")
        ) {
            fs::copy(&path, out_icons.join(entry.file_name()))?;
        }
    }
    fs::write(out.join("pattern-grid.wasm"), &component)?;
    fs::write("pattern-grid.wasm", &component)?;
    println!("{} ({} bytes of Wasm)", out.display(), component.len());
    Ok(())
}
