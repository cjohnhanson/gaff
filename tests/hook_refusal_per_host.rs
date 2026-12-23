//! A guard refusal reaches each host in the form that host obeys.
//!
//! Claude Code and Codex read exit 2 with the reason on stderr. agy
//! ignores a hook that exits non-zero in its documented behavior, and
//! blocks a call only on exit 0 with `{"decision": "deny"}` on stdout.

use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

const MESSAGE: &str = "refused by the test guard";

struct Hook {
    code: i32,
    stdout: String,
    stderr: String,
}

fn fixture(name: &str) -> std::path::PathBuf {
    fixture_with(
        name,
        &format!(
            "guards:\n  - name: test-guard\n    tool: Bash\n    matches: 'rm -rf'\n    message: {MESSAGE}\n"
        ),
    )
}

fn fixture_with(name: &str, config: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "hook-refusal-per-host-{}-{name}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join(".config/gaff")).expect("the fixture directory is made");
    std::fs::write(dir.join(".config/gaff/gaff.yml"), config).expect("the user config is written");
    dir
}

fn hook(dir: &Path, host: &str, event: Option<&str>, payload: &serde_json::Value) -> Hook {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_gaff"));
    cmd.args(["hook", "--host", host]);
    if let Some(event) = event {
        cmd.args(["--event", event]);
    }
    let mut child = cmd
        .current_dir(dir)
        .env("HOME", dir)
        .env("XDG_CONFIG_HOME", dir.join(".config"))
        .env("GAFF_STATE_DIR", dir.join("state"))
        .env_remove("GAFF_HOST")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("gaff hook starts");
    child
        .stdin
        .take()
        .expect("stdin is piped")
        .write_all(payload.to_string().as_bytes())
        .expect("the payload is written");
    let out = child.wait_with_output().expect("gaff hook exits");
    Hook {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

fn claude_code(dir: &Path, command: &str) -> serde_json::Value {
    serde_json::json!({
        "hook_event_name": "PreToolUse",
        "session_id": "s-claude",
        "cwd": dir,
        "tool_name": "Bash",
        "tool_input": {"command": command},
    })
}

fn codex(dir: &Path, command: &str) -> serde_json::Value {
    serde_json::json!({
        "hook_event_name": "PreToolUse",
        "session_id": "s-codex",
        "turn_id": "t1",
        "cwd": dir,
        "tool_name": "Bash",
        "tool_input": {"command": command},
        "tool_use_id": "u1",
    })
}

fn agy(dir: &Path, command: &str) -> serde_json::Value {
    serde_json::json!({
        "conversationId": "69348f19-f6b5-44b1-8eab-8c19e937f6d0",
        "stepIdx": 2,
        "toolCall": {
            "id": "toolu_01",
            "name": "run_command",
            "args": {"CommandLine": command, "WaitMsBeforeAsync": 5000},
        },
        "workspacePaths": [dir],
    })
}

#[test]
fn claude_code_and_codex_hear_a_refusal_as_exit_2_with_the_reason_on_stderr() {
    let dir = fixture("exit2");
    for (host, payload) in [
        ("claude-code", claude_code(&dir, "rm -rf x")),
        ("codex", codex(&dir, "rm -rf x")),
    ] {
        let out = hook(&dir, host, None, &payload);
        assert_eq!(
            out.code, 2,
            "{host}: a refusal exits 2; stderr: {}",
            out.stderr
        );
        assert!(
            out.stderr.contains(MESSAGE),
            "{host}: the reason is on stderr: {}",
            out.stderr
        );
        assert!(
            out.stdout.is_empty(),
            "{host}: nothing on stdout: {}",
            out.stdout
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn agy_hears_a_refusal_as_a_deny_decision_on_stdout_with_exit_0() {
    let dir = fixture("agy-deny");
    let out = hook(&dir, "agy", Some("PreToolUse"), &agy(&dir, "rm -rf x"));
    assert_eq!(
        out.code, 0,
        "agy ignores a non-zero exit; stderr: {}",
        out.stderr
    );
    let decision: serde_json::Value =
        serde_json::from_str(out.stdout.trim()).expect("stdout is one JSON decision");
    assert_eq!(decision["decision"], "deny", "stdout: {}", out.stdout);
    assert!(
        decision["reason"]
            .as_str()
            .is_some_and(|r| r.contains(MESSAGE)),
        "the reason reaches the agent: {}",
        out.stdout
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A profile's guard runs on its own path, after the base guards, and
/// reaches agy in the same form.
#[test]
fn agy_hears_a_profile_guard_refusal_as_a_deny_decision() {
    let dir = fixture_with(
        "agy-profile",
        &format!(
            "profiles:\n  strict:\n    guards:\n      - name: profile-guard\n        tool: Bash\n        matches: 'rm -rf'\n        message: {MESSAGE}\ndefault_profile: strict\n"
        ),
    );
    let out = hook(&dir, "agy", Some("PreToolUse"), &agy(&dir, "rm -rf x"));
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    assert!(
        out.stderr.contains("profile-guard"),
        "the profile's guard refused it: {}",
        out.stderr
    );
    let decision: serde_json::Value =
        serde_json::from_str(out.stdout.trim()).expect("stdout is one JSON decision");
    assert_eq!(decision["decision"], "deny", "stdout: {}", out.stdout);
    let _ = std::fs::remove_dir_all(&dir);
}

/// agy 1.5.21 blocks a call on `{}`, though its docs read `{}` as
/// allow, so a call gaff lets through prints nothing at all.
#[test]
fn agy_hears_nothing_on_a_call_no_guard_refuses() {
    let dir = fixture("agy-allow");
    let out = hook(&dir, "agy", Some("PreToolUse"), &agy(&dir, "ls"));
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    assert!(
        out.stdout.trim().is_empty(),
        "stdout stays empty: {}",
        out.stdout
    );
    let _ = std::fs::remove_dir_all(&dir);
}
