use std::env;
use std::fs;
use std::path::Path;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-env-changed=BAIDUPCS_BUILD_ID");
    println!("cargo:rerun-if-changed=build.rs");

    let build_id = env::var("BAIDUPCS_BUILD_ID")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .or_else(git_build_id)
        .unwrap_or_else(|| env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "dev".into()));

    println!("cargo:rustc-env=BAIDUPCS_BUILD_ID={build_id}");
    println!(
        "cargo:rustc-env=BAIDUPCS_PRODUCT_VERSION={}",
        product_version()
    );
}

fn product_version() -> String {
    let version_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("VERSION");
    println!("cargo:rerun-if-changed={}", version_path.display());

    let version = fs::read_to_string(&version_path)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", version_path.display()))
        .trim()
        .to_string();
    let prefix = version
        .rsplit_once('.')
        .map(|(prefix, _)| prefix)
        .unwrap_or_else(|| panic!("invalid product version: {version}"));
    let package_version = env::var("CARGO_PKG_VERSION").expect("CARGO_PKG_VERSION is not set");
    assert_eq!(
        prefix, package_version,
        "VERSION must match the first three Cargo package version components"
    );
    version
}

fn git_build_id() -> Option<String> {
    let output = Command::new("git")
        .args(["rev-parse", "--short=12", "HEAD"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let sha = String::from_utf8(output.stdout).ok()?.trim().to_string();
    if sha.is_empty() {
        return None;
    }
    let dirty = Command::new("git")
        .args(["status", "--porcelain"])
        .output()
        .ok()
        .is_some_and(|status| status.status.success() && !status.stdout.is_empty());
    Some(if dirty { format!("{sha}-dirty") } else { sha })
}
