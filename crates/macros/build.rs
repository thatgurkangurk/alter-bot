use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn copy_dir_all(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for entry in fs::read_dir(src).unwrap().filter_map(Result::ok) {
        let path = entry.path();
        let dest_path = dst.join(entry.file_name());
        if path.is_dir() {
            copy_dir_all(&path, &dest_path);
        } else {
            fs::copy(&path, &dest_path).unwrap();
        }
    }
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");

    let manifest_path = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("Cargo.toml");
    let cargo = env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());

    let output = Command::new(cargo)
        .args(["metadata", "--format-version", "1", "--manifest-path"])
        .arg(&manifest_path)
        .output()
        .expect("failed to run cargo metadata");

    assert!(output.status.success(), "cargo metadata failed");

    let metadata: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("invalid cargo metadata json");

    let derive_manifest = metadata["packages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "twilight-interactions-derive")
        .and_then(|p| p["manifest_path"].as_str())
        .map(PathBuf::from)
        .expect("twilight-interactions-derive not found in cargo metadata");

    let derive_src = derive_manifest.parent().unwrap().join("src");
    let upstream_out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("upstream");
    if upstream_out.exists() {
        fs::remove_dir_all(&upstream_out).unwrap();
    }
    copy_dir_all(&derive_src, &upstream_out);

    let lib_path = upstream_out.join("lib.rs");
    let lib_src = fs::read_to_string(&lib_path).unwrap();
    let rewritten = lib_src
        .lines()
        .filter(|line| {
            let trimmed = line.trim_start();
            !trimmed.starts_with("#[proc_macro_derive") && !trimmed.starts_with("//!")
        })
        .map(|line| line.replacen("pub fn ", "fn __upstream_", 1))
        .collect::<Vec<_>>()
        .join("\n");
    fs::write(&lib_path, rewritten).unwrap();
}
