use std::path::Path;

fn main() -> std::io::Result<()> {
    build_commit();
    diataxis::build::embed_docs()
}

/// Sets `GAFF_BUILD_COMMIT` to the short commit for a build from a git
/// checkout whose HEAD is not the release tag `v<version>`, and to an
/// empty string otherwise. A crate from the registry has no checkout,
/// and a repository that cannot be read leaves the version alone.
///
/// This reads the repository through gix, as the binary does, and
/// spawns no `git`. gix does not read `GIT_DIR`, so a build that a git
/// hook starts still reads the repository under the manifest.
fn build_commit() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let commit = if Path::new(&manifest).join(".git").exists() {
        commit_off_tag(Path::new(&manifest), &format!("v{version}")).unwrap_or_default()
    } else {
        String::new()
    };
    println!("cargo:rustc-env=GAFF_BUILD_COMMIT={commit}");
}

/// The short HEAD commit, or an empty string when `tag` names HEAD.
fn commit_off_tag(dir: &Path, tag: &str) -> Option<String> {
    let repo = gix::discover(dir).ok()?;
    let common = repo.common_dir().to_path_buf();
    println!(
        "cargo:rerun-if-changed={}",
        repo.git_dir().join("HEAD").display()
    );
    for path in ["packed-refs", "refs/tags"] {
        println!("cargo:rerun-if-changed={}", common.join(path).display());
    }
    if let Ok(Some(name)) = repo.head_name() {
        println!(
            "cargo:rerun-if-changed={}",
            common.join(name.as_bstr().to_string()).display()
        );
    }
    let head = repo.head_id().ok()?;
    let tagged = repo
        .find_reference(format!("refs/tags/{tag}").as_str())
        .ok()
        .and_then(|mut r| r.peel_to_id().ok())
        .is_some_and(|id| id == head);
    Some(if tagged {
        String::new()
    } else {
        head.shorten_or_id().to_string()
    })
}
