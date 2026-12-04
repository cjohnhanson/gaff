//! A build from main between releases carries the last release's
//! version in `Cargo.toml`, so `gaff --version` alone could not tell it
//! from the release. A build from a git checkout that is not the
//! release tag names its commit; the tagged build prints the version
//! alone.

use std::path::Path;
use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .args(args)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

#[test]
fn a_build_off_the_release_tag_names_its_commit() {
    let out = Command::new(env!("CARGO_BIN_EXE_gaff"))
        .arg("--version")
        .output()
        .expect("binary runs");
    let printed = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let plain = format!("gaff {}", env!("CARGO_PKG_VERSION"));

    // A crate unpacked from the registry is no checkout, and is the
    // release itself.
    if !Path::new(env!("CARGO_MANIFEST_DIR")).join(".git").exists() {
        assert_eq!(printed, plain);
        return;
    }
    let tag = format!("v{}", env!("CARGO_PKG_VERSION"));
    let tagged =
        git(&["tag", "--points-at", "HEAD"]).is_some_and(|tags| tags.lines().any(|t| t == tag));
    if tagged {
        assert_eq!(printed, plain, "the release build prints the version alone");
    } else {
        let commit = git(&["rev-parse", "--short", "HEAD"]).expect("HEAD resolves");
        assert_eq!(printed, format!("{plain} ({commit})"));
    }
}
