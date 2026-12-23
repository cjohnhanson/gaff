//! A reminder set without `--id` never replaces one that is already set.

use std::path::Path;
use std::process::{Command, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_gaff");

fn gaff(scratch: &Path, args: &[&str]) {
    let out = Command::new(BIN)
        .args(args)
        .current_dir(scratch)
        .env_clear()
        .env("HOME", scratch)
        .env("GAFF_STATE_DIR", scratch.join("state"))
        .env("GAFF_SESSION_ID", "s")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(out.status.success(), "gaff {args:?}: {out:?}");
}

fn scratch() -> (tempfile::TempDir, std::path::PathBuf) {
    let guard = tempfile::tempdir().unwrap();
    let path = guard.path().canonicalize().unwrap();
    (guard, path)
}

#[test]
fn a_second_hold_without_an_id_keeps_the_first() {
    let (_guard, scratch) = scratch();
    gaff(&scratch, &["remind", "first", "--at", "stop"]);
    gaff(&scratch, &["remind", "second", "--at", "stop"]);
    let store = gaff::state::Store::new(scratch.join("state"));
    let mut texts: Vec<String> = store.holds("s").into_iter().map(|h| h.text).collect();
    texts.sort();
    assert_eq!(texts, ["first", "second"]);
}

/// The third default id must skip `hold-2` as well as `hold`.
#[test]
fn a_third_hold_without_an_id_keeps_the_other_two() {
    let (_guard, scratch) = scratch();
    for text in ["first", "second", "third"] {
        gaff(&scratch, &["remind", text, "--at", "stop"]);
    }
    let store = gaff::state::Store::new(scratch.join("state"));
    let mut texts: Vec<String> = store.holds("s").into_iter().map(|h| h.text).collect();
    texts.sort();
    assert_eq!(texts, ["first", "second", "third"]);
}

/// With `r3` and `r4` taken, the default starts at `r3` and must skip
/// both before it reaches `r5`.
#[test]
fn a_one_shot_without_an_id_skips_every_taken_number() {
    let (_guard, scratch) = scratch();
    gaff(&scratch, &["remind", "three", "--after", "5", "--id", "r3"]);
    gaff(&scratch, &["remind", "four", "--after", "5", "--id", "r4"]);
    gaff(&scratch, &["remind", "default", "--after", "5"]);
    let store = gaff::state::Store::new(scratch.join("state"));
    let mut texts: Vec<String> = store.oneshots("s").into_iter().map(|o| o.text).collect();
    texts.sort();
    assert_eq!(texts, ["default", "four", "three"]);
}

#[test]
fn a_one_shot_without_an_id_keeps_one_with_the_next_number() {
    let (_guard, scratch) = scratch();
    gaff(&scratch, &["remind", "named", "--after", "5", "--id", "r2"]);
    gaff(&scratch, &["remind", "first", "--after", "5"]);
    gaff(&scratch, &["remind", "second", "--after", "5"]);
    let store = gaff::state::Store::new(scratch.join("state"));
    let mut texts: Vec<String> = store.oneshots("s").into_iter().map(|o| o.text).collect();
    texts.sort();
    assert_eq!(texts, ["first", "named", "second"]);
}

#[test]
fn an_explicit_id_still_replaces_its_hold() {
    let (_guard, scratch) = scratch();
    gaff(&scratch, &["remind", "old", "--at", "stop", "--id", "x"]);
    gaff(&scratch, &["remind", "new", "--at", "stop", "--id", "x"]);
    let store = gaff::state::Store::new(scratch.join("state"));
    let texts: Vec<String> = store.holds("s").into_iter().map(|h| h.text).collect();
    assert_eq!(texts, ["new"]);
}
