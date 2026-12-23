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

fn claude_tool(tool: &str, input: &serde_json::Value) -> serde_json::Value {
    serde_json::json!({
        "hook_event_name": "PreToolUse",
        "session_id": "s-tools",
        "tool_name": tool,
        "tool_input": input,
    })
}

/// Claude Code sends a notebook's path as `notebook_path`. A guard
/// names it `file_path`, as for every other file tool.
#[test]
fn a_path_guard_reads_the_path_of_a_notebook_edit() {
    let dir = fixture_with(
        "notebook",
        &format!(
            "guards:\n  - name: no-notes\n    tool: Edit|Write|NotebookEdit\n    field: file_path\n    matches: '/private/'\n    message: {MESSAGE}\n"
        ),
    );
    let edit = |path: &str| {
        claude_tool(
            "NotebookEdit",
            &serde_json::json!({"notebook_path": path, "new_source": "x"}),
        )
    };
    let refused = hook(&dir, "claude-code", None, &edit("/private/a.ipynb"));
    assert_eq!(refused.code, 2, "stderr: {}", refused.stderr);
    let passed = hook(&dir, "claude-code", None, &edit("/work/a.ipynb"));
    assert_eq!(passed.code, 0, "stderr: {}", passed.stderr);
    assert!(
        passed.stderr.is_empty(),
        "the guard ran, so nothing is reported: {}",
        passed.stderr
    );
    // The mapping belongs to `NotebookEdit`. Another tool's path is its
    // `file_path`.
    let write = claude_tool(
        "Write",
        &serde_json::json!({"file_path": "/work/a", "notebook_path": "/private/a"}),
    );
    let passed = hook(&dir, "claude-code", None, &write);
    assert_eq!(passed.code, 0, "stderr: {}", passed.stderr);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The notebook's path answers for `file_path` only. A guard on another
/// field does not read it.
#[test]
fn a_command_guard_does_not_read_the_path_of_a_notebook_edit() {
    let dir = fixture_with(
        "notebook-command",
        &format!(
            "guards:\n  - name: no-ssh\n    tool: '.*'\n    matches: ssh\n    message: {MESSAGE}\n"
        ),
    );
    let edit = claude_tool(
        "NotebookEdit",
        &serde_json::json!({"notebook_path": "/work/ssh.ipynb", "new_source": "x"}),
    );
    let out = hook(&dir, "claude-code", None, &edit);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Claude Code renamed `KillShell` and `KillBash` to `TaskStop` and
/// accepts all three in a hook matcher.
#[test]
fn a_guard_on_any_name_of_task_stop_checks_a_call_under_every_name() {
    let names = ["TaskStop", "KillShell", "KillBash"];
    for guarded in names {
        let dir = fixture_with(
            &format!("task-stop-{guarded}"),
            &format!("guards:\n  - name: no-stop\n    tool: {guarded}\n    message: {MESSAGE}\n"),
        );
        for sent in names {
            let call = claude_tool(sent, &serde_json::json!({"task_id": "t1"}));
            let out = hook(&dir, "claude-code", None, &call);
            assert_eq!(
                out.code, 2,
                "guard on {guarded}, call to {sent}: {}",
                out.stderr
            );
        }
        let other = claude_tool("TaskCreate", &serde_json::json!({"subject": "x"}));
        let out = hook(&dir, "claude-code", None, &other);
        assert_eq!(out.code, 0, "guard on {guarded}: {}", out.stderr);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Claude Code renamed the `Task` tool to `Agent` and keeps `Task` as an
/// alias, so a guard on either name checks a call under either name.
#[test]
fn a_guard_on_task_or_agent_checks_a_call_under_either_name() {
    for guarded in ["Task", "Agent"] {
        let dir = fixture_with(
            &format!("subagent-{guarded}"),
            &format!(
                "guards:\n  - name: no-deploy\n    tool: {guarded}\n    field: prompt\n    matches: deploy\n    message: {MESSAGE}\n"
            ),
        );
        for sent in ["Task", "Agent"] {
            let call = |prompt: &str| claude_tool(sent, &serde_json::json!({"prompt": prompt}));
            let refused = hook(&dir, "claude-code", None, &call("deploy it"));
            assert_eq!(
                refused.code, 2,
                "guard on {guarded}, call to {sent}: {}",
                refused.stderr
            );
            let passed = hook(&dir, "claude-code", None, &call("read it"));
            assert_eq!(passed.code, 0, "stderr: {}", passed.stderr);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Claude Code applies its own `Bash` rules and `Bash` hook matchers to
/// a command that Monitor runs, and not to a Monitor `WebSocket`.
#[test]
fn a_bash_guard_checks_a_monitor_command_and_not_a_monitor_socket() {
    for guarded in ["Bash", "Monitor", "Bash|Monitor"] {
        let dir = fixture_with(
            &format!("monitor-{}", guarded.replace('|', "-")),
            &format!(
                "guards:\n  - name: test-guard\n    tool: {guarded}\n    matches: 'rm -rf'\n    message: {MESSAGE}\n"
            ),
        );
        let refused = hook(
            &dir,
            "claude-code",
            None,
            &claude_tool("Monitor", &serde_json::json!({"command": "rm -rf x"})),
        );
        assert_eq!(refused.code, 2, "guard on {guarded}: {}", refused.stderr);
        assert!(
            refused
                .stderr
                .contains("refused by the guard `test-guard` on this Monitor call."),
            "the refusal names the tool the agent called: {}",
            refused.stderr
        );
        let passed = hook(
            &dir,
            "claude-code",
            None,
            &claude_tool("Monitor", &serde_json::json!({"command": "tail -f log"})),
        );
        assert_eq!(passed.code, 0, "guard on {guarded}: {}", passed.stderr);
        let _ = std::fs::remove_dir_all(&dir);
    }

    let dir = fixture_with(
        "monitor-socket",
        &format!("guards:\n  - name: no-shell\n    tool: Bash\n    message: {MESSAGE}\n"),
    );
    let socket = hook(
        &dir,
        "claude-code",
        None,
        &claude_tool(
            "Monitor",
            &serde_json::json!({"ws": {"url": "wss://example.com/feed"}}),
        ),
    );
    assert_eq!(socket.code, 0, "a socket runs no shell: {}", socket.stderr);
    assert!(socket.stderr.is_empty(), "stderr: {}", socket.stderr);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A guard whose pattern does not compile blocks nothing. The hook says
/// which guard did not run and why, on the calls that guard names.
#[test]
fn a_guard_with_a_bad_pattern_is_named_on_stderr_and_blocks_nothing() {
    for (label, yaml) in [
        ("matches", "tool: Bash\n    matches: '(rm'"),
        ("unless", "tool: Bash\n    matches: rm\n    unless: '(x'"),
        ("tool", "tool: '(Bash'\n    matches: rm"),
    ] {
        let dir = fixture_with(
            &format!("bad-{label}"),
            &format!("guards:\n  - name: broken\n    {yaml}\n    message: {MESSAGE}\n"),
        );
        let out = hook(&dir, "claude-code", None, &claude_code(&dir, "(rm x"));
        assert_eq!(out.code, 0, "{label}: a broken guard blocks nothing");
        for part in ["`broken`", "did not run", &format!("the {label} pattern")] {
            assert!(
                out.stderr.contains(part),
                "{label}: stderr names `{part}`: {}",
                out.stderr
            );
        }
        if label != "tool" {
            let other = claude_tool("Read", &serde_json::json!({"file_path": "/a"}));
            let out = hook(&dir, "claude-code", None, &other);
            assert!(
                out.stderr.is_empty(),
                "{label}: the guard does not name Read: {}",
                out.stderr
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// A broken guard does not stop the guards beside it.
#[test]
fn a_good_guard_beside_a_broken_one_still_refuses() {
    let dir = fixture_with(
        "bad-beside-good",
        &format!(
            "guards:\n  - name: broken\n    tool: Bash\n    matches: '(rm'\n    message: no\n  - name: test-guard\n    tool: Bash\n    matches: 'rm -rf'\n    message: {MESSAGE}\n"
        ),
    );
    let out = hook(&dir, "claude-code", None, &claude_code(&dir, "rm -rf x"));
    assert_eq!(out.code, 2, "stderr: {}", out.stderr);
    assert!(out.stderr.contains(MESSAGE), "stderr: {}", out.stderr);
    let _ = std::fs::remove_dir_all(&dir);
}

/// What `gaff doctor` prints under this user config.
fn doctor(name: &str, config: &str) -> String {
    let dir = fixture_with(name, config);
    let out = Command::new(env!("CARGO_BIN_EXE_gaff"))
        .arg("doctor")
        .current_dir(&dir)
        .env("HOME", &dir)
        .env("GAFF_STATE_DIR", dir.join("state"))
        .output()
        .expect("gaff doctor runs");
    let _ = std::fs::remove_dir_all(&dir);
    String::from_utf8_lossy(&out.stdout).into_owned()
}

const GOOD: &str = "- {name: good, tool: Bash, matches: x, message: no}";
const BROKEN: &str = "- {name: broken, tool: Bash, matches: '(x', message: no}";

#[test]
fn doctor_counts_only_the_guards_that_run_as_active() {
    let text = doctor("doctor", &format!("guards:\n  {GOOD}\n  {BROKEN}\n"));
    assert!(
        text.contains("guards:  1 active, 1 NOT active\n"),
        "doctor: {text}"
    );
    let text = doctor("doctor-good", &format!("guards:\n  {GOOD}\n"));
    assert!(text.contains("guards:  1 active\n"), "doctor: {text}");
}

/// A profile's guards run only under that profile, so doctor lists them
/// apart from the base guards and names a broken one.
#[test]
fn doctor_lists_the_guards_of_each_profile() {
    let profiles =
        format!("profiles:\n  strict:\n    guards:\n      {GOOD}\n      {BROKEN}\n  plain: {{}}\n");
    for (name, base, head) in [
        ("doctor-profile", "guards: []\n", "guards:  none active\n"),
        (
            "doctor-profile-base",
            "guards:\n  - {name: base, tool: Read, message: no}\n",
            "guards:  1 active\n",
        ),
    ] {
        let text = doctor(name, &format!("{base}{profiles}"));
        assert!(text.contains(head), "doctor: {text}");
        for line in [
            "         under profile `strict`: 1 active, 1 NOT active\n",
            "  ok  good on Bash (command)\n",
            "  BAD broken on Bash (command)\n",
            "guard `broken`: the matches pattern is invalid",
        ] {
            assert!(text.contains(line), "doctor lacks `{line}`: {text}");
        }
        assert!(
            !text.contains("`plain`"),
            "a profile without guards adds no line: {text}"
        );
    }
}
