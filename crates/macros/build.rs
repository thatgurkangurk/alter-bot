use std::{
    env,
    error::Error,
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};

fn copy_and_rewrite_dir(src: &Path, dst: &Path) -> io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let path = entry.path();
        let dest_path = dst.join(entry.file_name());
        if path.is_dir() {
            copy_and_rewrite_dir(&path, &dest_path)?;
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            let content = fs::read_to_string(&path)?.replace("crate::", "crate::upstream::");
            fs::write(&dest_path, content)?;
        } else {
            fs::copy(&path, &dest_path)?;
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed=build.rs");

    let manifest_dir = env::var("CARGO_MANIFEST_DIR")?;
    let manifest_path = PathBuf::from(manifest_dir).join("Cargo.toml");
    let cargo = env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());

    let output = Command::new(cargo)
        .args(["metadata", "--format-version", "1", "--manifest-path"])
        .arg(manifest_path)
        .output()?;

    if !output.status.success() {
        return Err("cargo metadata failed".into());
    }

    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout)?;

    let derive_manifest = metadata["packages"]
        .as_array()
        .and_then(|pkgs| {
            pkgs.iter()
                .find(|p| p["name"] == "twilight-interactions-derive")
                .and_then(|p| p["manifest_path"].as_str())
                .map(PathBuf::from)
        })
        .ok_or("twilight-interactions-derive not found in cargo metadata")?;

    let derive_src = derive_manifest
        .parent()
        .ok_or("derive manifest has no parent directory")?
        .join("src");
    let out_dir = env::var("OUT_DIR")?;
    let upstream_out = PathBuf::from(out_dir).join("upstream");
    if upstream_out.exists() {
        fs::remove_dir_all(&upstream_out)?;
    }
    copy_and_rewrite_dir(&derive_src, &upstream_out)?;

    let lib_path = upstream_out.join("lib.rs");
    let lib_src = fs::read_to_string(&lib_path)?;
    let rewritten = lib_src
        .lines()
        .filter(|line| {
            let trimmed = line.trim_start();
            !trimmed.starts_with("#[proc_macro_derive") && !trimmed.starts_with("//!")
        })
        .map(|line| line.replacen("pub fn ", "pub(crate) fn __upstream_", 1))
        .collect::<Vec<_>>()
        .join("\n");
    fs::write(&lib_path, rewritten)?;

    Ok(())
}
