use std::env;
use std::fs;
use std::path::{Path, PathBuf};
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

    let version = product_version();
    println!("cargo:rustc-env=BAIDUPCS_BUILD_ID={build_id}");
    println!("cargo:rustc-env=BAIDUPCS_PRODUCT_VERSION={version}");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        compile_windows_resources(&version);
    }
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
    let parts = windows_version_parts(&version);
    let expected_cargo_version = format!("{}.{}.{}+{}", parts[0], parts[1], parts[2], parts[3]);
    let package_version = env::var("CARGO_PKG_VERSION").expect("CARGO_PKG_VERSION is not set");
    assert_eq!(
        expected_cargo_version, package_version,
        "VERSION ({version}) must match Cargo package version ({expected_cargo_version})"
    );
    version
}

fn windows_version_parts(version: &str) -> [u32; 4] {
    let parts: Vec<u32> = version
        .split('.')
        .map(|part| {
            part.parse()
                .unwrap_or_else(|_| panic!("invalid numeric version component: {part}"))
        })
        .collect();
    assert_eq!(
        parts.len(),
        4,
        "VERSION must contain exactly four numeric components"
    );
    [parts[0], parts[1], parts[2], parts[3]]
}

fn compile_windows_resources(product_version: &str) {
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR is not set"));
    let parts = windows_version_parts(product_version);
    let numeric_version = parts
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let source = format!(
        r#"#pragma code_page(65001)
#include <windows.h>

VS_VERSION_INFO VERSIONINFO
 FILEVERSION {numeric_version}
 PRODUCTVERSION {numeric_version}
 FILEFLAGSMASK 0x3fL
 FILEFLAGS 0x0L
 FILEOS VOS_NT_WINDOWS32
 FILETYPE VFT_APP
 FILESUBTYPE 0x0L
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904b0"
        BEGIN
            VALUE "CompanyName", "komorebiCarry / 壹次心"
            VALUE "FileDescription", "BaiduPCS-Rust backend sidecar"
            VALUE "FileVersion", "{product_version}"
            VALUE "InternalName", "baidu-netdisk-rust"
            VALUE "LegalCopyright", "Copyright (c) komorebiCarry (BaiduPCS-Rust) & 壹次心"
            VALUE "OriginalFilename", "baidu-netdisk-rust.exe"
            VALUE "ProductName", "BaiduPCS-Rust"
            VALUE "ProductVersion", "{product_version}"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x409, 1200
    END
END
"#
    );

    let source_path = out_dir.join("baidu-netdisk-rust.resources.rc");
    let resource_path = out_dir.join("baidu-netdisk-rust.resources.res");
    fs::write(&source_path, source).expect("failed to write Windows resource source");

    let rc = find_resource_compiler();
    let output = Command::new(&rc)
        .arg("/nologo")
        .arg("/c65001")
        .arg(format!("/fo{}", resource_path.display()))
        .arg(&source_path)
        .output()
        .unwrap_or_else(|error| panic!("failed to run {}: {error}", rc.display()));
    assert!(
        output.status.success(),
        "resource compiler failed:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    println!("cargo:rustc-link-arg-bins={}", resource_path.display());
}

fn find_resource_compiler() -> PathBuf {
    if let Some(path) = env::var_os("RC").map(PathBuf::from) {
        if path.is_file() {
            return path;
        }
    }
    if let Some(path) = env::var_os("PATH")
        .into_iter()
        .flat_map(|paths| env::split_paths(&paths).collect::<Vec<_>>())
        .map(|path| path.join("rc.exe"))
        .find(|path| path.is_file())
    {
        return path;
    }

    let mut sdk_roots = Vec::new();
    if let Some(root) = env::var_os("WindowsSdkDir") {
        sdk_roots.push(PathBuf::from(root));
    }
    if let Some(program_files) = env::var_os("ProgramFiles(x86)") {
        sdk_roots.push(PathBuf::from(program_files).join("Windows Kits").join("10"));
    }
    for root in sdk_roots {
        let bin = root.join("bin");
        let Ok(entries) = fs::read_dir(&bin) else {
            continue;
        };
        let mut versions: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.is_dir())
            .collect();
        versions.sort_by(|left, right| right.file_name().cmp(&left.file_name()));
        for version in versions {
            let candidate = version.join("x64").join("rc.exe");
            if candidate.is_file() {
                return candidate;
            }
        }
    }

    panic!(
        "rc.exe not found. Run through scripts/check-backend.bat or set the RC environment variable."
    );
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
