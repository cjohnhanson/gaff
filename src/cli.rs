//! The command line surface.
//!
//! A gaff failure exits 0 or 1, never 2. The agent side treats exit 2
//! as the blocking code, and no gaff fault may block a session. A
//! config typo, an unwritable state directory, and a bad flag each
//! exit 1.
//!
//! A refusal is not a failure. A guard refuses a tool call with 2 (on
//! agy, a deny decision with 0), a
//! hold or a blocking handler refuses a stop with 2, and `gaff run`
//! returns 2 for an agent that refuses. `githook` returns the failing
//! command's own code, because a git hook exists to block a commit.
//!
//! This module parses arguments by hand for that reason, because
//! clap exits 2 on a usage error. It lives in the library rather than
//! in `main.rs`, so the CLI is one testable function and another
//! program can drive gaff without spawning it.
use std::io::{IsTerminal as _, Read as _};
use std::path::PathBuf;
use std::process::ExitCode;

use serde_json::json;

use crate::config::{self, Loaded};
use crate::engine;
use crate::state::{Store, resolve_root};
use crate::{docs, init};

/// Run gaff with the given arguments, excluding the program name.
///
/// This returns an exit code rather than exiting, so a test can drive
/// the whole CLI surface in process.
#[must_use]
pub fn run(args: &[String]) -> ExitCode {
    match args.first().map(String::as_str) {
        Some("hook") => run_hook(&args[1..]),
        Some("remind") => run_remind(&args[1..]),
        Some("status") => run_status(&args[1..]),
        Some("init") => run_init(&args[1..]),
        Some("check") => run_check(&args[1..]),
        Some("doctor") => run_doctor(),
        Some("profile") => run_profile(&args[1..]),
        Some("run") => run_run(&args[1..]),
        Some("trust") => run_trust(&args[1..]),
        Some("allow") => run_allow(&args[1..]),
        Some("githook") => run_githook(&args[1..]),
        Some("log") => run_log(&args[1..]),
        Some("docs") => run_docs(&args[1..]),
        Some("ci") => run_ci(&args[1..]),
        Some("reviews") => run_reviews(&args[1..]),
        Some("prime") => {
            print!("{}", prime());
            ExitCode::SUCCESS
        }
        Some("--version" | "-V" | "version") => {
            println!("{}", version_line());
            ExitCode::SUCCESS
        }
        Some("--help" | "-h" | "help") => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Some(other) => fail(&format!(
            "unknown command `{other}` (available: {})",
            COMMANDS.join(", ")
        )),
        None => fail(&format!("usage: gaff <{}>", COMMANDS.join("|"))),
    }
}

/// `gaff <version>`, plus the commit for a build from a checkout that
/// is not the release tag, so a build from main between releases is
/// not mistaken for the release.
fn version_line() -> String {
    let version = env!("CARGO_PKG_VERSION");
    match env!("GAFF_BUILD_COMMIT") {
        "" => format!("gaff {version}"),
        commit => format!("gaff {version} ({commit})"),
    }
}

/// The one-line description. The usage text opens with it and `prime`
/// prints it, and a test holds the two byte-equal.
pub const ABOUT: &str = "a context-lifecycle handler for coding agents";

// The help for every command: only `trust` prints help of its own
// (`run_trust`). docs/cli-reference.md is generated from this text, so
// each line states what its handler in this file does:
// remind: `parse_remind` and `run_remind` (`--clear` calls
//   `Store::clear_hold`, which drops every hold when no id is given);
// status: `run_status` prints JSON;
// init: `run_init`, `run_init_git` (`--uninstall`), `run_init_github`;
// check: `run_check` loads the layered config, and `check_handlers`
//   reads the user layer alone;
// profile: `run_profile` shows the active profile with no subcommand
//   or `show`, and reads `--session` only after the subcommand;
// docs: `run_docs` hands `search <word>` to diataxis;
// --session: `session_from` in remind, status, allow, profile, and log.
const USAGE: &str = "gaff — a context-lifecycle handler for coding agents

Usage: gaff <command> [options]

Commands:
  hook             Handle one hook event from stdin (the harness calls this)
  remind <text> --after N [--id ID]
                   Schedule a one-shot reminder N tool calls ahead
  remind <text> --at stop [--times N] [--id ID]
                   Hold the stop until cleared, or for N refusals
  remind --clear [--id ID]
                   Release one hold, or every hold when no id is given
  status           Print the counters, pending entries, and one-shots as JSON
  init [--host H]  Register the agent hooks in the host's settings file
                   (--uninstall removes them)
  init --git       Write the git hook scripts declared in the config
                   (--uninstall removes them)
  init --github    Generate the workflows declared in the config
  githook <name>   Run one git hook (the installed scripts call this)
  check            Validate the user config and .gaff/gaff.yml together
                   (--handlers checks the user guards and handlers.yml;
                    --github reports a workflow that drifted)
  trust            Allow handlers in this directory (--help says more)
  allow <guard>    Let the next call that guard would refuse through,
                   once
  doctor           Show what is live in this clone
  profile [show]   Show the active profile
  profile list     List the declared profiles and who may set each
  profile set <name>
                   Switch this session to a profile
  run <agent>      Dispatch a hook agent through its runner and map its
                   verdict to an exit code (0 admits, 2 refuses)
  log              Show the injection audit trail for a session
  docs [topic]     Print the bundled documentation
                   (search <word>: the topics that hold the word)
  ci [--hook H]    Run the declared git gates against HEAD, as CI does
  reviews          Print the reviews a change must pass, one to a line
  reviews check    Refuse a push whose tips name no review (reads stdin)
  prime            Print what gaff is and how to use it, for an agent's context

Options:
  --session ID     The session for remind, status, allow, profile, and log,
                   after the command and any subcommand
                   (gaff profile show --session ID). Without it,
                   GAFF_SESSION_ID or the host's variable
                   (CLAUDE_CODE_SESSION_ID for Claude Code) names it.
  -h, --help       Print this help
  -V, --version    Print the version

A hook exits 0 or 1, so a gaff fault never blocks a session. On agy, a
fault exits 0. A guard refuses a tool call with 2, and on agy with a
deny decision on stdout and exit 0. A hold refuses a stop with 2, run
refuses with 2, and githook returns the failing command's own code.";

/// Every command `run` dispatches. The usage test and the prime test
/// both walk it, so a command that dispatches but is undocumented, or
/// documented but does not dispatch, fails a test.
const COMMANDS: [&str; 16] = [
    "hook", "githook", "remind", "allow", "status", "init", "check", "doctor", "trust", "profile",
    "run", "log", "docs", "prime", "ci", "reviews",
];

/// The prime: what gaff is, for an agent's context.
///
/// A pure function of the binary. It states what gaff does from the
/// host's hooks, how an injected entry and a refusal look, and where
/// config lives, then the commands an agent reaches for. It names no
/// host, no sibling tool, and no harness syntax, and it directs
/// nothing: which reminders to set, and when, is the caller's policy.
/// Under 700 bytes, checked by a test.
#[must_use]
pub fn prime() -> String {
    format!(
        "# gaff\n\
         {ABOUT}\n\
         From the host's hooks, gaff runs guards on tool calls, injects sections and \
         reminders at session start and on a cadence, and can hold the stop until a \
         reminder clears. Each injected entry opens with a tag, gaff:<name> in square \
         brackets. A refused tool call names its guard. Repo config is \
         .gaff/gaff.yml; user config is $HOME/.config/gaff/gaff.yml.\n\
         Commands:\n\
         \x20 gaff doctor\n\
         \x20 gaff status\n\
         \x20 gaff remind <text> (--after <n> | --at stop) [--id <id>]\n\
         \x20 gaff remind --clear --id <id>\n\
         \x20 gaff check\n\
         More: gaff --help; gaff docs\n"
    )
}

/// How many stops in a row a hold may refuse before gaff lets the next
/// one through. A condition that can never be met would otherwise end
/// the session's ability to end.
const MAX_STOP_REFUSALS: u32 = 12;

fn fail(msg: &str) -> ExitCode {
    eprintln!("gaff: {msg}");
    ExitCode::FAILURE
}

fn resolve_store() -> Option<Store> {
    let cwd = std::env::current_dir().ok()?;
    let root = resolve_root(
        std::env::var("GAFF_STATE_DIR").ok().as_deref(),
        std::env::var("XDG_STATE_HOME").ok().as_deref(),
        std::env::var("HOME").ok().as_deref(),
        &cwd,
    )?;
    Some(Store::new(root))
}

fn session_from(flag: Option<&str>) -> Option<String> {
    crate::adapter::session_from_env(flag)
}

/// Read one hook payload from stdin. Write the response to stdout.
///
/// Unreadable stdin, unparseable stdin, and a bad argument exit with the
/// host's failure code: 1, which most hosts read as a non-blocking
/// error, or 0 on a host that may refuse a tool call on a non-zero code. Every later failure degrades to a silent passthrough
/// at exit 0.
///
/// `--host` names the adapter, ahead of `GAFF_HOST` and the payload
/// shape. `--event` supplies the event name for a host whose payload
/// carries none.
fn run_hook(args: &[String]) -> ExitCode {
    // The host decides what a gaff fault exits with, so read `--host`
    // before anything can fail. Every fault below, a panic included,
    // exits with that host's failure code.
    let named = args
        .windows(2)
        .find(|w| w[0] == "--host")
        .map(|w| w[1].clone())
        .or_else(|| std::env::var("GAFF_HOST").ok().filter(|h| !h.is_empty()));
    let code = named
        .as_deref()
        .and_then(crate::adapter::by_name)
        .map_or(1, |a| a.failure_code);
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        run_hook_inner(args, named.as_deref(), code)
    }));
    outcome.unwrap_or_else(|_| {
        eprintln!("gaff: the hook handler panicked. Passing through.");
        ExitCode::from(code)
    })
}

/// A gaff fault on the hook path, with the host's failure code.
fn hook_fail(msg: &str, code: u8) -> ExitCode {
    eprintln!("gaff: {msg}");
    ExitCode::from(code)
}

/// Read the hook arguments and the payload, and choose the adapter.
///
/// Every other subcommand rejects a flag it does not know. `hook` once
/// took its whole input from stdin and ignored the rest, so a typo read
/// as a working invocation.
fn read_hook_input(
    args: &[String],
    named: Option<&str>,
    code: u8,
) -> Result<(&'static crate::adapter::Adapter, crate::event::Envelope), ExitCode> {
    let mut event: Option<String> = None;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--host" => {
                if it.next().is_none() {
                    return Err(hook_fail("--host requires a value", code));
                }
            }
            "--event" => match it.next() {
                Some(v) => event = Some(v.clone()),
                None => return Err(hook_fail("--event requires a value", code)),
            },
            unexpected => {
                return Err(hook_fail(
                    &format!(
                        "unexpected argument `{unexpected}`. `gaff hook` reads its payload from stdin."
                    ),
                    code,
                ));
            }
        }
    }
    let mut input = String::new();
    if std::io::stdin().read_to_string(&mut input).is_err() {
        return Err(hook_fail("cannot read stdin", code));
    }
    let Ok(mut payload) = serde_json::from_str::<serde_json::Value>(&input) else {
        return Err(hook_fail("invalid JSON on stdin", code));
    };
    let adapter = crate::adapter::detect(named, &payload);
    // A host that sends no event name gets it from its registration. A
    // payload that names its own event keeps that name.
    if let (Some(event), Some(map)) = (event, payload.as_object_mut()) {
        map.entry(adapter.event_key.to_string())
            .or_insert(serde_json::Value::String(event));
    }
    Ok((adapter, (adapter.parse)(payload)))
}

fn run_hook_inner(args: &[String], named: Option<&str>, code: u8) -> ExitCode {
    let (adapter, envelope) = match read_hook_input(args, named, code) {
        Ok(read) => read,
        Err(exit) => return exit,
    };

    // A host that runs its hook outside the session's directory names
    // that directory in the payload. Move there first: the repo config,
    // a handler's child, and the default state root all key on the
    // working directory, and `gaff remind` inside the session runs from
    // the session's directory.
    if adapter.cwd_from_payload
        && let Some(dir) = envelope.cwd.as_deref()
        && std::env::set_current_dir(dir).is_err()
    {
        eprintln!(
            "gaff: cannot enter the session directory {dir}. Staying in the hook's directory."
        );
    }
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let loaded = config::load_layered(&cwd);
    let degraded = matches!(loaded, Loaded::Broken(_) | Loaded::Degraded(_));
    let cfg = match loaded {
        Loaded::Ok(cfg) | Loaded::Degraded(cfg) => cfg,
        Loaded::Absent => config::Config::default(),
        Loaded::Broken(err) => {
            // Guards live only in the user config. A schema error
            // anywhere in that file turns off every refusal, even where
            // the error is in a section that guards do not use.
            eprintln!(
                "gaff: {err}. Continuing without reminders, and any guard declared there is NOT active."
            );
            config::Config::default()
        }
    };

    // The base guards run first.
    //
    // The base guards need only the envelope and the config. A bundle's
    // guards need the profile, which needs the session state, so they
    // run after the store and the profile resolve, below. Base guards
    // never depend on state gaff might fail to reach.
    let base_guards = cfg.guards.clone();
    if envelope.kind == crate::event::Kind::PreToolCall
        && let Some((guard, refusal)) = guard_refusal(&base_guards, &envelope, adapter)
    {
        // A one-shot allowance from the human lets this call through.
        // It needs the store, so it is the one guard-path step that
        // resolves state; a missing store means no allowance, which is
        // the safe reading.
        let allowed = envelope
            .session_id
            .as_deref()
            .zip(resolve_store())
            .is_some_and(|(sid, store)| store.take_allowance(sid, &guard));
        if allowed {
            eprintln!(
                "gaff: the guard `{guard}` would have refused this call. Allowed once by the user."
            );
        } else {
            return refuse_tool_call(adapter, &refusal);
        }
    }

    let Some(store) = resolve_store() else {
        eprintln!("gaff: no state directory. Set GAFF_STATE_DIR or HOME. Passing through.");
        return ExitCode::SUCCESS;
    };
    if degraded {
        store.mark_degraded();
    }

    // Resolve the profile before the overlay. The session state is
    // authoritative, because it lives outside the repo tree.
    let gaff_dir = cwd.join(".gaff");
    let session = envelope.session_id.clone();
    let profile = config::resolve_profile(
        None,
        std::env::var("GAFF_PROFILE").ok().as_deref(),
        session.as_deref().and_then(|s| store.profile(s)).as_deref(),
        &gaff_dir,
        &cfg,
    );
    // The active bundle's own guards run now, after the profile is known.
    // They compose on top of the base guards, which already ran; nothing
    // here can remove a base guard.
    if let Some(code) = bundle_guard_refusal(
        &envelope,
        adapter,
        &cfg,
        profile.as_deref(),
        session.as_deref(),
        &store,
    ) {
        return code;
    }

    let cfg = cfg.with_profile(profile.as_deref());

    let handlers = crate::handler::load(profile.as_deref()).handlers;

    // Stop is the last flush point, and the only one that can be
    // refused.
    if envelope.kind == crate::event::Kind::Stop
        && let Some(sid) = session.as_deref()
    {
        materialize_profile_hold(&cfg, profile.as_deref(), &store, sid);
        if let Some(code) = refuse_stop(&handlers, &store, sid, &cwd) {
            return code;
        }
    }

    // A flush point the host has no context channel for. Delivering here
    // would consume the pending entries while the host drops the text,
    // so they wait for the next flush point the host can carry.
    if envelope.kind.is_flush() && !adapter.flush_kinds.contains(&envelope.kind) {
        return ExitCode::SUCCESS;
    }

    if let Some(context) =
        engine::handle_with(&envelope, &cfg, &store, &gaff_dir, &handlers, Some(&cwd))
    {
        if let Some(sid) = session.as_deref() {
            // Log the normalized name, so the log speaks the same
            // vocabulary a config is written in.
            store.record_injection(sid, envelope.kind.as_str(), &context);
        }
        // The output shape is the host's, so it lives behind the adapter.
        // Claude Code gets its hook JSON; a generic host gets gaff's own
        // normalized shape. The trailing newline stays, as before.
        println!("{}", (adapter.context_output)(&envelope.event, &context));
    }
    ExitCode::SUCCESS
}

/// Materialize the active bundle's stop rule as a hold, once per
/// session. Materializing at stop time, not at session start, keeps a
/// compaction or a resume from re-arming a hold the model released, and
/// lets a mid-session profile switch set the hold without a fresh start.
fn materialize_profile_hold(
    cfg: &config::Config,
    profile: Option<&str>,
    store: &Store,
    session: &str,
) {
    let Some(stop) = cfg.profile_stop(profile) else {
        return;
    };
    let id = format!("profile-{}", profile.unwrap_or(""));
    // Ask the store, which sanitizes the id to its on-disk name. A
    // profile name with a `.` or a space would otherwise never match a
    // stored hold, so the `times` budget would reset on every stop.
    if !store.has_hold(session, &id) && !store.is_released(session, &id) {
        let _ = store.write_hold(session, &id, &stop.hold, stop.times);
    }
}

/// Whether anything refuses this stop, and the code to exit with.
///
/// A handler the user configured with `blocks: true` decides by running
/// a command, and it lives in the user config, which is why it may run
/// at all. A hold the session set for itself is text the model judges,
/// and it runs nothing, which is why an agent may set one.
fn refuse_stop(
    handlers: &[crate::handler::Handler],
    store: &Store,
    session: &str,
    cwd: &std::path::Path,
) -> Option<ExitCode> {
    let blocking: Vec<crate::handler::Handler> =
        handlers.iter().filter(|h| h.blocks).cloned().collect();
    if !blocking.is_empty() {
        let armed = |_: &str| true;
        let outputs = crate::handler::run_due(
            &blocking,
            crate::event::Kind::Stop.as_str(),
            session,
            cwd,
            &armed,
        );
        if let Some(failed) = outputs.iter().find(|o| o.failed) {
            let streak = store.record_stop_refusal(session);
            if streak <= MAX_STOP_REFUSALS {
                eprintln!(
                    "gaff: the handler `{}` failed, so this is not done.",
                    failed.name
                );
                if let Some(text) = &failed.text {
                    eprintln!("\n{text}");
                }
                return Some(ExitCode::from(2));
            }
            eprintln!(
                "gaff: the handler `{}` has refused {streak} stops in a row, so gaff is letting this one through.",
                failed.name
            );
        }
    }

    if let Some(hold) = store.holds(session).first() {
        let id = &hold.id;
        let streak = store.record_stop_refusal(session);
        if streak <= MAX_STOP_REFUSALS {
            // A hold with a budget lets go on its own once it is spent.
            // That is how a session says "push back this many times,
            // then let me stop" rather than "hold until cleared".
            let spent = store.refuse_hold(session, id);
            if spent {
                eprintln!(
                    "gaff: the hold `{id}` has pushed back {} time(s), which is what it asked for. Letting the stop through.",
                    hold.refused
                );
                store.clear_hold(session, Some(id));
                store.clear_stop_refusals(session);
                return None;
            }
            let remaining = hold
                .times
                .map(|t| {
                    let left = t.saturating_sub(hold.refused + 1);
                    if left == 0 {
                        " (the next stop goes through)".to_string()
                    } else {
                        format!(" ({left} more, then it lets go)")
                    }
                })
                .unwrap_or_default();
            eprintln!(
                "gaff: held by `{id}`{remaining}. Clear it with `gaff remind --clear --id {id}` once it is true.\n\n{}",
                hold.text
            );
            return Some(ExitCode::from(2));
        }
        // A hold nothing clears would end the session's ability to end,
        // and nothing inside the session could undo it.
        eprintln!(
            "gaff: the hold `{id}` has refused {streak} stops in a row, so gaff is letting this one through."
        );
        store.clear_hold(session, None);
    }
    store.clear_stop_refusals(session);
    None
}

/// The parsed arguments of `gaff remind`. Parsing is a pure function
/// so a test can check what the command accepts without a store.
#[derive(Debug, Default, PartialEq, Eq)]
struct RemindArgs {
    text: Option<String>,
    after: Option<u64>,
    id: Option<String>,
    session: Option<String>,
    at_stop: bool,
    clear: bool,
    times: Option<u32>,
}

/// Parse `gaff remind` arguments. `Err` carries the usage message.
fn parse_remind(args: &[String]) -> Result<RemindArgs, String> {
    let mut r = RemindArgs::default();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--after" => match it.next().map(|v| v.parse::<u64>()) {
                Some(Ok(n)) => r.after = Some(n),
                _ => return Err("--after requires a non-negative integer".into()),
            },
            // A one-shot normally fires at a tool-call count. `--at
            // stop` fires it at the stop instead, and holds the stop
            // open until it is cleared.
            "--at" => match it.next().map(String::as_str) {
                Some("stop") => r.at_stop = true,
                Some(other) => return Err(format!("--at takes `stop`, not `{other}`")),
                None => return Err("--at requires a value".into()),
            },
            "--clear" => r.clear = true,
            // How many stops the hold refuses before it lets go on its
            // own. Without it, the hold lasts until cleared.
            "--times" => match it.next().map(|v| v.parse::<u32>()) {
                Some(Ok(n)) if n > 0 => r.times = Some(n),
                _ => return Err("--times requires a positive integer".into()),
            },
            "--id" => match it.next() {
                Some(v) => r.id = Some(v.clone()),
                None => return Err("--id requires a value".into()),
            },
            "--session" => match it.next() {
                Some(v) => r.session = Some(v.clone()),
                None => return Err("--session requires a value".into()),
            },
            other if r.text.is_none() && !other.starts_with("--") => {
                r.text = Some(other.to_string());
            }
            other => return Err(format!("unexpected argument `{other}`")),
        }
    }
    if r.times.is_some() && !r.at_stop {
        return Err("--times applies to --at stop".into());
    }
    Ok(r)
}

/// `gaff remind <text> (--after <N> | --at stop) [--times <N>] [--id <id>] [--session <sid>]`
/// and `gaff remind --clear [--id <id>]`.
///
/// Schedule a one-shot reminder N tool calls ahead, or at the stop.
fn run_remind(args: &[String]) -> ExitCode {
    let RemindArgs {
        text,
        after,
        id,
        session: session_flag,
        at_stop,
        clear,
        times,
    } = match parse_remind(args) {
        Ok(r) => r,
        Err(msg) => return fail(&msg),
    };

    let Some(session) = session_from(session_flag.as_deref()) else {
        return fail(&crate::adapter::session_hint());
    };
    let Some(store) = resolve_store() else {
        return fail("no state directory. Set GAFF_STATE_DIR or HOME.");
    };

    if clear {
        store.clear_hold(&session, id.as_deref());
        println!("released");
        return ExitCode::SUCCESS;
    }

    let Some(text) = text else {
        return fail(
            "usage: gaff remind <text> (--after <N> | --at stop) [--times <N>] [--id <id>] [--session <sid>]",
        );
    };

    // An explicit --id replaces the hold or reminder of that id. A
    // default id is never one in use: holds take the first free of
    // `hold`, `hold-2`, …, and one-shots the first free `r<n>` from
    // the pending count plus one. So a reminder without an id never
    // replaces another.
    if at_stop {
        let id = id.unwrap_or_else(|| {
            let taken: Vec<String> = store.holds(&session).into_iter().map(|h| h.id).collect();
            first_unused(&taken, "hold".to_string(), |n| format!("hold-{n}"))
        });
        return match store.write_hold(&session, &id, &text, times) {
            Ok(()) => {
                match times {
                    Some(n) => println!(
                        "holding the stop as `{id}` for {n} refusal(s). Release it early with `gaff remind --clear --id {id}`."
                    ),
                    None => println!(
                        "holding the stop as `{id}`. Release it with `gaff remind --clear --id {id}`."
                    ),
                }
                ExitCode::SUCCESS
            }
            Err(e) => fail(&format!("cannot write the hold: {e}")),
        };
    }

    let Some(after) = after else {
        return fail("--after is required, or use --at stop");
    };

    let counts = store.counts(&session);
    let id = id.unwrap_or_else(|| {
        let taken: Vec<String> = store.oneshots(&session).into_iter().map(|o| o.id).collect();
        let start = taken.len() + 1;
        first_unused(&taken, format!("r{start}"), |n| {
            format!("r{}", start + n - 1)
        })
    });
    let at = counts.tool_calls + after;
    match store.write_oneshot(&session, &id, after, at, &text) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => fail(&format!("cannot write the reminder: {e}")),
    }
}

/// The first of `first`, `next(2)`, `next(3)`, … that `taken` does not
/// hold.
fn first_unused(taken: &[String], first: String, next: impl Fn(usize) -> String) -> String {
    if !taken.contains(&first) {
        return first;
    }
    // `taken` holds n ids, so one of the n + 1 candidates is unused.
    (2..=taken.len() + 2)
        .map(next)
        .find(|candidate| !taken.contains(candidate))
        .expect("n ids cannot fill n + 1 candidates")
}

/// `gaff status [--session <sid>]` — print the session counters as JSON.
fn run_status(args: &[String]) -> ExitCode {
    let mut session_flag: Option<String> = None;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--session" => match it.next() {
                Some(v) => session_flag = Some(v.clone()),
                None => return fail("--session requires a value"),
            },
            other => return fail(&format!("unexpected argument `{other}`")),
        }
    }
    let Some(session) = session_from(session_flag.as_deref()) else {
        return fail(&crate::adapter::session_hint());
    };
    let Some(store) = resolve_store() else {
        return fail("no state directory. Set GAFF_STATE_DIR or HOME.");
    };
    let counts = store.counts(&session);
    let oneshots: Vec<_> = store
        .oneshots(&session)
        .into_iter()
        .map(|s| json!({"at": s.at, "fired": store.is_fired(&session, &s.id), "id": s.id}))
        .collect();
    println!(
        "{}",
        json!({
            "oneshots": oneshots,
            "pending": store.pendings(&session),
            "prompts": counts.prompts,
            "tool_calls": counts.tool_calls,
        })
    );
    ExitCode::SUCCESS
}

/// `gaff init [--uninstall] [--command <cmd>]` — register the hook
/// entries in `.claude/settings.local.json`, or remove them.
fn run_init(args: &[String]) -> ExitCode {
    let mut uninstall = false;
    let mut command = "gaff hook".to_string();
    let mut host: Option<String> = None;
    let mut git = false;
    let mut github = false;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            // `gaff --help` describes every `init` form, so asking init
            // for help prints that text and registers nothing.
            "--help" | "-h" => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            "--uninstall" => uninstall = true,
            "--command" => match it.next() {
                Some(v) => command.clone_from(v),
                None => return fail("--command requires a value"),
            },
            "--git" => git = true,
            "--github" => github = true,
            "--host" => match it.next() {
                Some(v) => host = Some(v.clone()),
                None => return fail("--host requires a value"),
            },
            other => return fail(&format!("unexpected argument `{other}`")),
        }
    }
    if git {
        if command != "gaff hook" {
            return fail(
                "--command applies to the agent hooks, not to --git. A git hook always calls this binary by its own absolute path.",
            );
        }
        if host.is_some() {
            return fail("--host applies to the agent hooks, not to --git");
        }
        return run_init_git(uninstall);
    }
    if github {
        if command != "gaff hook" {
            return fail(
                "--command applies to the agent hooks, not to --github. A workflow step runs what the config declares.",
            );
        }
        return run_init_github();
    }
    let adapter = match host.as_deref() {
        None => crate::adapter::ADAPTERS[0],
        Some(name) => match crate::adapter::by_name(name) {
            Some(a) => a,
            None => {
                return fail(&format!(
                    "unknown host `{name}` (implemented: {})",
                    crate::adapter::names()
                ));
            }
        },
    };
    if !adapter.self_registers {
        return fail(&format!(
            "the `{}` host does not register hooks. A host that calls `gaff hook` itself needs no settings file.",
            adapter.name
        ));
    }
    let Ok(cwd) = std::env::current_dir() else {
        return fail("cannot resolve the working directory");
    };
    let result = if uninstall {
        init::uninstall_for(adapter, &cwd, &command)
    } else {
        init::install_for(adapter, &cwd, &command)
    };
    match result {
        Ok(init::Outcome::Changed) => {
            let verb = if uninstall {
                "removed from"
            } else {
                "registered in"
            };
            println!("gaff hooks {verb} {}", adapter.settings_path);
            if !uninstall && !adapter.install_note.is_empty() {
                println!("{}", adapter.install_note);
            }
            ExitCode::SUCCESS
        }
        Ok(init::Outcome::Unchanged) => {
            println!("already up to date: {}", adapter.settings_path);
            ExitCode::SUCCESS
        }
        Err(e) => fail(&e.to_string()),
    }
}

/// Validate a config's reminders and sections.
///
/// Split out of `run_check` so each half stays readable. Every problem
/// here is a rule that reads as configured but can never fire.
fn entry_problems(cfg: &config::Config, cwd: &std::path::Path) -> Vec<String> {
    let mut problems = Vec::new();
    let mut names = std::collections::HashSet::new();
    let cadence_ok =
        |e: &config::Every| e.tool_calls.is_none_or(|n| n > 0) && e.prompts.is_none_or(|n| n > 0);
    // A name keys the pending, cursor, oneshot, and fired files. A `/`
    // or a `\` would make the name escape the session directory, so the
    // name must be a plain file component.
    let name_ok = |n: &str| !n.is_empty() && !n.contains(['/', '\\']);

    if cfg.max_inject_bytes == 0 {
        problems.push("max_inject_bytes is 0, so every flush is empty".to_string());
    }

    for r in &cfg.reminders {
        if !names.insert(r.name.clone()) {
            problems.push(format!("duplicate name `{}`", r.name));
        }
        if !name_ok(&r.name) {
            problems.push(format!(
                "reminder name `{}` must not be empty or hold / or \\",
                r.name
            ));
        }
        if r.every.tool_calls.is_none() && r.every.prompts.is_none() {
            problems.push(format!("reminder `{}` has no cadence", r.name));
        }
        if !cadence_ok(&r.every) {
            problems.push(format!("reminder `{}` has a zero cadence", r.name));
        }
        // An empty reminder injects a bare `[gaff:name]` label with
        // nothing under it, which costs bytes and says nothing.
        if r.text.trim().is_empty() {
            problems.push(format!("reminder `{}` has no text", r.name));
        }
    }
    for s in &cfg.sections {
        if !names.insert(s.name.clone()) {
            problems.push(format!("duplicate name `{}`", s.name));
        }
        if !name_ok(&s.name) {
            problems.push(format!(
                "section name `{}` must not be empty or hold / or \\",
                s.name
            ));
        }
        if !cadence_ok(&s.refresh) {
            problems.push(format!("section `{}` has a zero cadence", s.name));
        }
        // Read it the way the hook path reads it, so check sees a
        // symlinked or oversized body rather than blessing it.
        if let Err(msg) = config::read_section_body(s, &cwd.join(".gaff")) {
            problems.push(msg);
        }
        match config::section_path(s, &cwd.join(".gaff")) {
            Err(msg) => problems.push(msg),
            Ok(path) if !path.is_file() => {
                problems.push(format!(
                    "section `{}`: {} not found",
                    s.name,
                    path.display()
                ));
            }
            Ok(path) => {
                // The prefix and separator cost bytes too. A body at or
                // over the cap can never flush without truncation.
                let overhead = format!("[gaff:{}]\n", s.name).len();
                let raw_len = std::fs::metadata(&path).map_or(0, |m| m.len());
                let body_len = usize::try_from(raw_len).unwrap_or(usize::MAX);
                if overhead + body_len > cfg.max_inject_bytes {
                    problems.push(format!(
                        "section `{}`: the body plus its header is {} bytes, over the {}-byte cap",
                        s.name,
                        overhead + body_len,
                        cfg.max_inject_bytes
                    ));
                }
            }
        }
    }

    problems
}

/// `gaff check` — validate the user config with `.gaff/gaff.yml` over
/// it (`config::load_layered`). Exit 1 for an invalid
/// config. This command is the one place where a loud failure is
/// correct. It also collects the guard problems, because a pattern that
/// does not compile blocks nothing and reports nothing.
fn run_check(args: &[String]) -> ExitCode {
    if args.iter().any(|a| a == "--handlers") {
        return check_handlers();
    }
    if args.iter().any(|a| a == "--github") {
        return check_github();
    }
    // Every other subcommand rejects a flag it does not know. A
    // silently ignored `--handler` would report the repo config as ok
    // and read as though the handlers had passed.
    if let Some(unknown) = args.iter().find(|a| a.starts_with('-')) {
        return fail(&format!(
            "unexpected argument `{unknown}` (check takes --handlers or --github)"
        ));
    }
    let Ok(cwd) = std::env::current_dir() else {
        return fail("cannot resolve the working directory");
    };
    let cfg = match config::load_layered(&cwd) {
        Loaded::Absent => {
            let stale = crate::githook::stale_installs(&cwd, &[]);
            if stale.is_empty() {
                println!("no config at {}. Nothing to validate.", config::CONFIG_PATH);
                return ExitCode::SUCCESS;
            }
            // A gaff hook script is installed and there is no config to
            // drive it, so every commit in this repo is already being
            // refused. Reporting "nothing to validate" called that
            // clean.
            eprintln!(
                "gaff: {} is missing or empty, and gaff's {} hook is installed, so it refuses every run. Restore the config, or remove the hook with `gaff init --git --uninstall`.",
                config::CONFIG_PATH,
                stale.join(", ")
            );
            return ExitCode::FAILURE;
        }
        // The error already names the file it came from, and that file
        // may be the user's config rather than the repo's. Prefixing
        // the repo path sent readers to the wrong file.
        Loaded::Broken(err) => return fail(&err),
        Loaded::Ok(cfg) | Loaded::Degraded(cfg) => cfg,
    };

    let mut problems = entry_problems(&cfg, &cwd);
    // `load_layered` drops a profile carrying a removed key with a
    // warning, so `cfg` no longer shows it. `check` reads the raw files
    // to report the removed key as an error, since a stale key is a
    // config the operator must fix, not a runtime that degrades.
    problems.extend(config::legacy_key_problems(&cwd));

    // `check` reports install drift for a workflow as well as for a git
    // hook. A generated workflow can be hand-edited or orphaned, and a
    // CI job that runs plain `check` must see that.
    for wf in &cfg.github {
        match crate::ghworkflow::drift(wf, &cfg.git, &cwd) {
            crate::ghworkflow::Drift::Match => {}
            crate::ghworkflow::Drift::Missing => problems.push(format!(
                "the workflow `{}` is declared but not generated. Run `gaff init --github`.",
                wf.name
            )),
            crate::ghworkflow::Drift::Differs => problems.push(format!(
                "the workflow `{}` differs from the config. Run `gaff init --github`.",
                wf.name
            )),
            crate::ghworkflow::Drift::Foreign => problems.push(format!(
                "the file at `.github/workflows/{0}.yml` for workflow `{0}` was not written by gaff. Move or rename the file, or rename or remove the workflow in the config.",
                wf.name
            )),
        }
    }
    for orphan in crate::ghworkflow::orphans(&cwd, &cfg.github) {
        problems.push(format!(
            "{orphan} was generated by gaff and the config declares nothing for it. Remove it, or declare it."
        ));
    }
    let missing = crate::githook::missing_installs(&cwd, &cfg.git);
    if !missing.is_empty() {
        let (subject, verb) = if missing.len() == 1 {
            ("hook", "is")
        } else {
            ("hooks", "are")
        };
        problems.push(format!(
            "the config declares the {subject} {}, which {verb} not installed, so nothing runs on {}. Run `gaff init --git`.",
            missing.join(", "),
            if missing.len() == 1 { "it" } else { "them" }
        ));
    }

    let mut warnings = Vec::new();
    for guard in &cfg.guards {
        problems.extend(guard.problems());
        warnings.extend(guard.warnings());
    }
    problems.extend(cross_reference_problems(&cfg));
    for entry in &cfg.git {
        problems.extend(entry.problems());
    }
    problems.extend(review_problems(cfg.reviews.as_deref()));

    for w in &warnings {
        eprintln!("gaff: {w}");
    }
    if problems.is_empty() {
        println!(
            "config ok: {} reminder(s), {} section(s), {} guard(s), cap {} bytes",
            cfg.reminders.len(),
            cfg.sections.len(),
            cfg.guards.len(),
            cfg.max_inject_bytes
        );
        ExitCode::SUCCESS
    } else {
        for p in &problems {
            eprintln!("gaff: {p}");
        }
        ExitCode::FAILURE
    }
}

/// Report the declared handlers and whether this directory is trusted.
fn doctor_handlers() {
    let trusted = std::env::current_dir().is_ok_and(|d| crate::handler::is_trusted(&d));
    match crate::handler::load_checked() {
        Err(e) => println!("handlers: {e}"),
        Ok(cfg) if cfg.handlers.is_empty() => println!("handlers: none declared"),
        Ok(cfg) => {
            println!(
                "handlers: {} declared; this directory is {}",
                cfg.handlers.len(),
                if trusted {
                    "trusted"
                } else {
                    "NOT trusted (run `gaff trust`)"
                }
            );
            for h in &cfg.handlers {
                let state = if h.problems().is_empty() {
                    "ok "
                } else {
                    "BAD"
                };
                println!("  {state} {} -> {}", h.name, h.command.join(" "));
            }
        }
    }
}

/// `gaff doctor` — report what is live in this clone. This command
/// always exits 0, so it never blocks a session.
fn run_doctor() -> ExitCode {
    let Ok(cwd) = std::env::current_dir() else {
        return fail("cannot resolve the working directory");
    };

    let loaded = config::load_layered(&cwd);
    match &loaded {
        Loaded::Degraded(cfg) => println!(
            "config:  DEGRADED — the repo config did not parse; the user config alone is live ({} reminder(s), {} section(s))",
            cfg.reminders.len(),
            cfg.sections.len()
        ),
        Loaded::Ok(cfg) => println!(
            "config:  ok ({} reminder(s), {} section(s))",
            cfg.reminders.len(),
            cfg.sections.len()
        ),
        Loaded::Absent => println!("config:  absent ({})", config::CONFIG_PATH),
        Loaded::Broken(err) => println!("config:  BROKEN — {err}"),
    }

    match resolve_store() {
        Some(store) => {
            println!("state:   {}", store.root_path().display());
            if store.is_degraded() {
                println!("         DEGRADED marker present (a session found a broken config)");
            }
        }
        None => println!("state:   UNRESOLVABLE (set GAFF_STATE_DIR or HOME)"),
    }

    doctor_hooks(&cwd);
    doctor_guards(&loaded);
    doctor_handlers();
    ExitCode::SUCCESS
}

/// Problems where one part of the config names another part that does
/// not exist, or names the same thing twice.
///
/// Each of these is a rule that never fires.
fn cross_reference_problems(cfg: &config::Config) -> Vec<String> {
    let mut problems = Vec::new();
    let entry_names: Vec<&String> = cfg
        .reminders
        .iter()
        .map(|r| &r.name)
        .chain(cfg.sections.iter().map(|s| &s.name))
        .collect();
    for (pname, profile) in &cfg.profiles {
        // A `disable` name must name a base entry to drop; a name that
        // matches nothing is a rule that never fires.
        for name in &profile.disable {
            if !entry_names.contains(&name) {
                problems.push(format!(
                    "profile `{pname}`: disable `{name}` names no base reminder or section"
                ));
            }
        }
        // A bundle entry shares the pending-marker keyspace with base
        // entries and with the bundle's own entries across kinds. A
        // section and a reminder of one name collide. A bundle entry
        // may shadow a base entry of the same kind by name, which is
        // the retime, so only cross-kind and within-kind duplicates are
        // problems.
        let mut seen: std::collections::BTreeMap<&str, &str> = std::collections::BTreeMap::new();
        for (name, kind) in profile
            .reminders
            .iter()
            .map(|r| (r.name.as_str(), "reminder"))
            .chain(
                profile
                    .sections
                    .iter()
                    .map(|s| (s.name.as_str(), "section")),
            )
        {
            if let Some(prev) = seen.insert(name, kind)
                && prev != kind
            {
                problems.push(format!(
                    "profile `{pname}`: `{name}` is both a {prev} and a {kind}; names are one keyspace"
                ));
            }
        }
        // A bundle entry that collides cross-kind with a base entry
        // shares one pending marker with it at runtime, and one of the
        // two stops firing. A same-kind name is the retime and is fine.
        // Only matters when the bundle keeps the base entries.
        if profile.base {
            let base_reminders: Vec<&str> = cfg.reminders.iter().map(|r| r.name.as_str()).collect();
            let base_sections: Vec<&str> = cfg.sections.iter().map(|s| s.name.as_str()).collect();
            for r in &profile.reminders {
                if base_sections.contains(&r.name.as_str()) {
                    problems.push(format!(
                        "profile `{pname}`: reminder `{}` collides with a base section; names are one keyspace",
                        r.name
                    ));
                }
            }
            for s in &profile.sections {
                if base_reminders.contains(&s.name.as_str()) {
                    problems.push(format!(
                        "profile `{pname}`: section `{}` collides with a base reminder; names are one keyspace",
                        s.name
                    ));
                }
            }
        }
        // A bundle's own guards are validated like base guards.
        for guard in &profile.guards {
            problems.extend(guard.problems());
        }
    }
    if let Some(d) = &cfg.default_profile
        && !cfg.profiles.contains_key(d)
    {
        problems.push(format!("default_profile `{d}` names no profile"));
    }
    for name in &cfg.transitions.clone().unwrap_or_default().agent_may_set {
        if !cfg.profiles.contains_key(name) {
            problems.push(format!(
                "transitions.agent_may_set `{name}` names no profile"
            ));
        }
    }
    for (label, names) in [
        (
            "guard",
            cfg.guards.iter().map(|g| &g.name).collect::<Vec<_>>(),
        ),
        ("git entry", cfg.git.iter().map(|g| &g.name).collect()),
        ("workflow", cfg.github.iter().map(|w| &w.name).collect()),
    ] {
        for (i, n) in names.iter().enumerate() {
            if names[..i].contains(n) {
                problems.push(format!("duplicate {label} name `{n}`"));
            }
        }
    }
    for wf in &cfg.github {
        problems.extend(wf.problems(&cfg.git));
    }
    problems
}

/// Report where gaff is registered, across every scope the host merges.
///
/// Read every scope, and read the JSON structure. A file that only
/// mentions the command is not a registration, and a registration at
/// the user scope counts.
fn doctor_hooks(cwd: &std::path::Path) {
    // Only a self-registering host has hooks to report. A generic host
    // calls gaff directly and has no settings file, so reporting it as
    // "NOT registered" would tell the user to run a command gaff refuses.
    let mut any = false;
    for adapter in crate::adapter::ADAPTERS {
        if adapter.self_registers {
            any |= doctor_hooks_for(adapter, cwd);
        }
    }
    // A repo registered for one host only is not missing the others. The
    // advice to run `gaff init` applies only when no host is registered.
    if !any {
        println!("hooks:   NOT registered (run `gaff init --host <name>`)");
    }
}

/// Print one host's registration, and return whether it has one.
fn doctor_hooks_for(adapter: &crate::adapter::Adapter, cwd: &std::path::Path) -> bool {
    let scopes = [
        (
            "user".to_string(),
            std::env::var("HOME")
                .ok()
                .map(|h| std::path::Path::new(&h).join(adapter.user_settings_path)),
        ),
        (
            "repo".to_string(),
            Some(cwd.join(adapter.repo_settings_path)),
        ),
        ("local".to_string(), Some(cwd.join(adapter.settings_path))),
    ];
    // The host merges every scope, so gaff must too. Reporting each
    // scope against the full event list called a complete split
    // registration broken.
    let mut union: Vec<String> = Vec::new();
    let mut per_scope: Vec<String> = Vec::new();
    let mut read: Vec<std::path::PathBuf> = Vec::new();
    for (label, path) in scopes.into_iter().filter_map(|(l, p)| p.map(|p| (l, p))) {
        // A host whose repo and local scopes are one file is read once.
        if read.contains(&path) {
            continue;
        }
        read.push(path.clone());
        let events = registered_events(&path, adapter.hooks_key);
        if events.is_empty() {
            continue;
        }
        per_scope.push(format!("{label} ({})", events.len()));
        for e in events {
            if !union.contains(&e) {
                union.push(e);
            }
        }
    }
    // The default host keeps the plain label. Another host is named, and
    // it is reported only where it is registered, because a repo that
    // never uses that host is not missing anything.
    let default = std::ptr::eq(adapter, crate::adapter::ADAPTERS[0]);
    let label = if default {
        "hooks:  ".to_string()
    } else {
        format!("hooks ({}):", adapter.name)
    };
    let found = !union.is_empty();
    if found {
        let missing: Vec<&str> = adapter
            .hook_events
            .iter()
            .copied()
            .filter(|e| !union.iter().any(|got| got == e))
            .collect();
        if missing.is_empty() {
            println!(
                "{label} registered ({}), all {} events",
                per_scope.join(" + "),
                union.len()
            );
        } else {
            println!(
                "{label} PARTIAL ({}); missing {}",
                per_scope.join(" + "),
                missing.join(", ")
            );
        }
        let lost: Vec<&str> = crate::adapter::ALL_FLUSH_KINDS
            .iter()
            .filter(|k| !adapter.flush_kinds.contains(k))
            .map(crate::event::Kind::as_str)
            .collect();
        if !lost.is_empty() {
            println!(
                "         {} has no context channel at: {}",
                adapter.name,
                lost.join(", ")
            );
        }
    }
    found
}

/// Whether a registered command invokes `gaff hook`.
///
/// A tail match got this wrong both ways: it missed a command carrying
/// a trailing flag, which gaff's own installer can produce, and it
/// claimed `mygaff hook`, a different binary.
fn is_gaff_hook_command(command: &str) -> bool {
    let mut parts = command.split_whitespace();
    while let Some(word) = parts.next() {
        let stem = std::path::Path::new(word)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned());
        if stem.as_deref() == Some("gaff") {
            return parts.next() == Some("hook");
        }
    }
    false
}

/// The events a settings file registers `gaff hook` on.
///
/// This walks the structure rather than searching the text, so a file
/// that only mentions the command does not read as a registration.
fn registered_events(path: &std::path::Path, hooks_key: &str) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else {
        return Vec::new();
    };
    let Some(hooks) = json.get(hooks_key).and_then(|h| h.as_object()) else {
        return Vec::new();
    };
    let runs_gaff = |h: &serde_json::Value| {
        h.get("command")
            .and_then(|c| c.as_str())
            .is_some_and(is_gaff_hook_command)
    };
    hooks
        .iter()
        .filter(|(_, groups)| {
            groups.as_array().is_some_and(|gs| {
                // An entry is a matcher group with a nested `hooks`
                // array, or, on a host that allows it, the handler
                // itself.
                gs.iter().any(|g| {
                    runs_gaff(g)
                        || g.get("hooks")
                            .and_then(|h| h.as_array())
                            .is_some_and(|hs| hs.iter().any(runs_gaff))
                })
            })
        })
        .map(|(event, _)| event.clone())
        .collect()
}

/// Report whether guards are live.
///
/// A guard stops working quietly. An unreadable user config, a typo,
/// and a pattern that does not compile each disarm it.
fn doctor_guards(loaded: &Loaded) {
    let (Loaded::Ok(cfg) | Loaded::Degraded(cfg)) = loaded else {
        println!("guards:  NONE ACTIVE — the config did not load");
        println!("         Every refusal is off until the config parses.");
        return;
    };
    if cfg.guards.is_empty() {
        println!("guards:  none active");
        println!("         (a broken or unreadable user config disarms every guard)");
    } else {
        doctor_guard_list("guards: ", &cfg.guards);
    }
    // A profile's guards run only while that profile is active.
    for (name, profile) in &cfg.profiles {
        if !profile.guards.is_empty() {
            doctor_guard_list(
                &format!("         under profile `{name}`:"),
                &profile.guards,
            );
        }
    }
}

/// Print one list of guards: the count under `label`, then each guard
/// and what stops it from running.
fn doctor_guard_list(label: &str, guards: &[crate::guard::Guard]) {
    let bad = guards.iter().filter(|g| !g.problems().is_empty()).count();
    let active = guards.len() - bad;
    if bad == 0 {
        println!("{label} {active} active");
    } else {
        println!("{label} {active} active, {bad} NOT active");
    }
    for g in guards {
        let problems = g.problems();
        let state = if problems.is_empty() { "ok " } else { "BAD" };
        println!("  {state} {} on {} ({})", g.name, g.tool, g.field);
        for p in problems {
            println!("      {p}");
        }
    }
}

fn run_docs(args: &[String]) -> ExitCode {
    let set = docs::set();
    match diataxis::docs::request_from_args(args) {
        // The listing carries gaff's own header, which names the
        // command a reader types next.
        Ok(diataxis::Request::List) => {
            print!("{}", docs::listing());
            ExitCode::SUCCESS
        }
        Ok(request) => match set.render(request) {
            Ok(text) => {
                print!("{text}");
                ExitCode::SUCCESS
            }
            Err(e) => fail(&format!("{e}\n{}", docs::listing())),
        },
        Err(e) => fail(&format!("{e}\n{}", docs::listing())),
    }
}

/// `gaff profile [show|list|set <name>] [--session <sid>]`
///
/// Profiles are advisory. gaff blocks nothing, and an agent that can
/// write files can edit the config regardless. The transition policy
/// refuses the agent-facing path, so an unsanctioned switch is at least
/// not a supported one. Structural identity decides who is asking: a
/// terminal on stdin is a human, anything else is an agent.
fn run_profile(args: &[String]) -> ExitCode {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let cfg = match config::load_layered(&cwd) {
        Loaded::Ok(cfg) | Loaded::Degraded(cfg) => cfg,
        Loaded::Absent => config::Config::default(),
        Loaded::Broken(err) => {
            eprintln!("gaff: the config is not valid: {err}");
            return ExitCode::FAILURE;
        }
    };
    let gaff_dir = cwd.join(".gaff");

    let mut it = args.iter().map(String::as_str);
    let sub = it.next();
    let mut positional: Option<String> = None;
    let mut session_flag: Option<String> = None;
    let mut rest: Vec<&str> = it.collect();
    let mut i = 0;
    while i < rest.len() {
        match rest[i] {
            "--session" => match rest.get(i + 1) {
                Some(v) => {
                    session_flag = Some((*v).to_string());
                    i += 2;
                }
                None => return fail("--session requires a value"),
            },
            other if positional.is_none() && !other.starts_with("--") => {
                positional = Some(other.to_string());
                i += 1;
            }
            other => return fail(&format!("unknown option `{other}`")),
        }
    }
    rest.clear();

    let session = session_from(session_flag.as_deref());

    match sub {
        None | Some("show") => {
            let Some(store) = resolve_store() else {
                return fail("no state directory");
            };
            let from_session = session.as_deref().and_then(|s| store.profile(s));
            let active = config::resolve_profile(
                None,
                std::env::var("GAFF_PROFILE").ok().as_deref(),
                from_session.as_deref(),
                &gaff_dir,
                &cfg,
            );
            match active {
                Some(name) => println!("{name}"),
                None => println!("(none)"),
            }
            ExitCode::SUCCESS
        }
        Some("list") => {
            if cfg.profiles.is_empty() {
                println!("(no profiles declared in .gaff/gaff.yml)");
            }
            for name in cfg.profiles.keys() {
                let who = if cfg
                    .transitions
                    .clone()
                    .unwrap_or_default()
                    .agent_may_set(name)
                {
                    "agent or human"
                } else {
                    "human only"
                };
                println!("{name}\t{who}");
            }
            ExitCode::SUCCESS
        }
        Some("set") => set_profile(&cfg, positional, session),
        Some(other) => fail(&format!(
            "unknown profile command `{other}` (available: show, list, set)"
        )),
    }
}

/// `gaff log [--session <sid>]`
///
/// Print the injection audit trail: what gaff put into the session, in
/// order, with the byte count and the entry names.
fn run_log(args: &[String]) -> ExitCode {
    let mut session_flag: Option<String> = None;
    let mut it = args.iter().map(String::as_str);
    while let Some(arg) = it.next() {
        match arg {
            "--session" => match it.next() {
                Some(v) => session_flag = Some(v.to_string()),
                None => return fail("--session requires a value"),
            },
            other => return fail(&format!("unknown option `{other}`")),
        }
    }
    let Some(store) = resolve_store() else {
        return fail("no state directory");
    };
    let Some(session) = session_from(session_flag.as_deref()) else {
        let sessions = store.sessions();
        if sessions.is_empty() {
            return fail(&crate::adapter::session_hint());
        }
        eprintln!("gaff: no session given. Known sessions:");
        for s in sessions {
            eprintln!("  {s}");
        }
        return ExitCode::FAILURE;
    };
    let lines = store.injections(&session);
    if lines.is_empty() {
        println!("no injections recorded for session {session}");
        return ExitCode::SUCCESS;
    }
    println!("{:<20} {:>7}  ENTRIES", "EVENT", "BYTES");
    for line in lines {
        let event = line["event"].as_str().unwrap_or("?");
        let bytes = line["bytes"].as_u64().unwrap_or(0);
        let entries: Vec<&str> = line["entries"]
            .as_array()
            .map(|a| a.iter().filter_map(serde_json::Value::as_str).collect())
            .unwrap_or_default();
        println!("{event:<20} {bytes:>7}  {}", entries.join(", "));
    }
    ExitCode::SUCCESS
}

/// Apply `gaff profile set`. Structural identity decides who is asking:
/// a terminal on stdin is a human, anything else is an agent.
fn set_profile(cfg: &config::Config, name: Option<String>, session: Option<String>) -> ExitCode {
    let Some(name) = name else {
        return fail("usage: gaff profile set <name> [--session <sid>]");
    };
    if !cfg.profiles.contains_key(&name) {
        return fail(&format!("unknown profile `{name}`"));
    }
    let Some(session) = session else {
        return fail(&crate::adapter::session_hint());
    };
    if !std::io::stdin().is_terminal()
        && !cfg
            .transitions
            .clone()
            .unwrap_or_default()
            .agent_may_set(&name)
    {
        return fail(&format!(
            "profile `{name}` is human-only. Add it to transitions.agent_may_set to allow an agent switch."
        ));
    }
    let Some(store) = resolve_store() else {
        return fail("no state directory");
    };
    match store.set_profile(&session, &name) {
        Ok(true) => {
            println!("profile set to `{name}`; the next flush re-primes the sections");
            ExitCode::SUCCESS
        }
        Ok(false) => {
            println!("profile is already `{name}`");
            ExitCode::SUCCESS
        }
        Err(e) => fail(&format!("cannot write the profile: {e}")),
    }
}

/// `gaff run <agent>`
///
/// Dispatch a hook agent through its runner and map the agent's verdict
/// to an exit code: 0 admits, 2 refuses. Every failure refuses, so a
/// misconfigured or untrusted run never admits by accident.
fn run_run(args: &[String]) -> ExitCode {
    let block = ExitCode::from(u8::try_from(crate::hookagent::BLOCK).unwrap_or(2));
    let Some(name) = args.iter().find(|a| !a.starts_with('-')) else {
        return fail("usage: gaff run <agent>");
    };
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let cfg = match config::load_layered(&cwd) {
        Loaded::Ok(cfg) | Loaded::Degraded(cfg) => cfg,
        Loaded::Absent => config::Config::default(),
        Loaded::Broken(err) => {
            eprintln!("gaff: the config is not valid, so the agent did not run: {err}");
            return block;
        }
    };
    let Some(agent) = cfg.agents.iter().find(|a| &a.name == name) else {
        eprintln!(
            "gaff: no agent named `{name}`. Declare it under `agents:` in $HOME/.config/gaff/gaff.yml."
        );
        return block;
    };
    // The context command and the runner execute in this directory. A
    // directory nobody trusted stays untrusted, so consent is required
    // here, as it is for a handler.
    if !crate::handler::is_trusted(&cwd) {
        eprintln!(
            "gaff: this directory is not trusted, so `{name}` did not run. Run `gaff trust` to allow it."
        );
        return block;
    }
    let code = crate::hookagent::dispatch(agent, &cwd);
    ExitCode::from(u8::try_from(code).unwrap_or(2))
}

/// `gaff trust`
///
/// Record consent for this directory to run handlers. A handler's child
/// runs with that directory as its working directory, and many ordinary
/// tools read executable settings from there, so consent is per
/// directory and explicit.
/// The harness's `!` shell attaches no tty to stdin, so this command
/// does not test for a terminal.
fn run_trust(args: &[String]) -> ExitCode {
    // A consent command must not grant consent because the reader asked
    // for help. Every argument refuses, and `--help` explains instead.
    if let Some(first) = args.first() {
        if matches!(first.as_str(), "--help" | "-h" | "help") {
            println!("gaff trust");
            println!();
            println!("Allow handlers in this directory. Consent is per directory:");
            println!("the record holds one path, and another directory needs its own");
            println!("grant. It is recorded in ~/.config/gaff/trusted.");
            println!();
            println!("To revoke, remove that directory's line from that file.");
            println!();
            println!("gaff does not refuse this from an agent. The grant is visible,");
            println!("but it is not a sandbox: an agent that can write your home");
            println!("directory can edit the record.");
            return ExitCode::SUCCESS;
        }
        return fail(&format!(
            "`gaff trust` takes no argument, and got `{first}`. Run `gaff trust --help`."
        ));
    }
    let Ok(cwd) = std::env::current_dir() else {
        return fail("cannot resolve the working directory");
    };
    // The record holds this directory, not the repository above it, so
    // the message names the directory. A reader who was told "this
    // repo" and then read `gaff doctor` at the repository root met two
    // answers for one state. `trust` returns the path it wrote, so this
    // prints that path rather than a second guess at it.
    match crate::handler::trust(&cwd) {
        Ok((true, recorded)) => {
            println!(
                "this directory may now run handlers: {}",
                recorded.display()
            );
            println!("consent is per directory. Another directory needs its own `gaff trust`.");
            ExitCode::SUCCESS
        }
        Ok((false, recorded)) => {
            println!("this directory was already trusted: {}", recorded.display());
            println!("consent is per directory. Another directory needs its own `gaff trust`.");
            ExitCode::SUCCESS
        }
        Err(e) => fail(&format!("cannot record the consent: {e}")),
    }
}

/// Validate the user-scoped handler config.
///
/// Plain `gaff check` validates the layered config (`run_check` calls
/// `config::load_layered`). This reads the user layer alone: the guards
/// in the user `gaff.yml` and the handlers in `handlers.yml`.
fn check_handlers() -> ExitCode {
    let mut bad_guards = false;
    // Guards live only in the user config, so this subcommand validates
    // them alongside the handlers. `gaff check` reads them too, over
    // the merged config.
    match config::user_config_path().map(|p| config::load_user(&p)) {
        Some(Err(e)) => {
            eprintln!("gaff: {e}");
            bad_guards = true;
        }
        Some(Ok(Some(user))) => {
            for g in &user.guards {
                for p in g.problems() {
                    println!("FAIL {p}");
                    bad_guards = true;
                }
                for w in g.warnings() {
                    eprintln!("gaff: {w}");
                }
            }
            if !user.guards.is_empty() && !bad_guards {
                println!("ok   {} guard(s)", user.guards.len());
            }
        }
        _ => {}
    }
    let cfg = match crate::handler::load_checked() {
        Ok(cfg) => cfg,
        Err(e) => return fail(&e),
    };
    if cfg.handlers.is_empty() {
        println!("no handlers declared");
        return if bad_guards {
            ExitCode::FAILURE
        } else {
            ExitCode::SUCCESS
        };
    }
    let mut bad = false;
    // A name keys the pending marker and labels the output. Two
    // handlers under one name share a marker, so one of them may never
    // arm, and the model cannot tell their outputs apart.
    let mut seen = std::collections::HashSet::new();
    for h in &cfg.handlers {
        if !seen.insert(h.name.clone()) {
            bad = true;
            println!("FAIL duplicate handler name `{}`", h.name);
        }
    }
    for h in &cfg.handlers {
        let problems = h.problems();
        if problems.is_empty() {
            println!("ok   {} -> {}", h.name, h.command.join(" "));
        } else {
            bad = true;
            for p in problems {
                println!("FAIL {p}");
            }
        }
    }
    let trusted = std::env::current_dir().is_ok_and(|d| crate::handler::is_trusted(&d));
    if !trusted {
        println!("note: this directory is not trusted, so no handler runs here. Run `gaff trust`.");
    }
    if bad || bad_guards {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

/// `gaff init --git` — write the git hook scripts the config declares.
///
/// Running this is the consent step, the same deliberate act as
/// `pre-commit install`. gaff writes one script per declared hook and
/// keeps any hook it did not write.
fn run_init_git(uninstall: bool) -> ExitCode {
    let Ok(cwd) = std::env::current_dir() else {
        return fail("cannot resolve the working directory");
    };
    if uninstall {
        return match crate::githook::uninstall(&cwd) {
            Ok(removed) if removed.is_empty() => {
                println!("no gaff git hooks were installed");
                ExitCode::SUCCESS
            }
            Ok(removed) => {
                println!("removed: {}", removed.join(", "));
                ExitCode::SUCCESS
            }
            Err(e) => fail(&format!("cannot remove the hooks: {e}")),
        };
    }
    let cfg = match config::load_layered(&cwd) {
        Loaded::Ok(cfg) | Loaded::Degraded(cfg) => cfg,
        Loaded::Absent => config::Config::default(),
        Loaded::Broken(err) => return fail(&err),
    };
    let mut bad = false;
    for entry in &cfg.git {
        for problem in entry.problems() {
            eprintln!("gaff: {problem}");
            bad = true;
        }
    }
    if bad {
        return ExitCode::FAILURE;
    }
    if cfg.git.is_empty() {
        println!("the config declares no git entries. Nothing to install.");
        return ExitCode::SUCCESS;
    }
    match crate::githook::install(&cwd, &cfg.git, "gaff githook") {
        Ok(written) => {
            println!("installed: {}", written.join(", "));
            ExitCode::SUCCESS
        }
        Err(e) => fail(&format!("cannot write the hooks: {e}")),
    }
}

/// `gaff init --github` — generate the declared workflows.
fn run_init_github() -> ExitCode {
    let Ok(cwd) = std::env::current_dir() else {
        return fail("cannot resolve the working directory");
    };
    let cfg = match config::load_layered(&cwd) {
        Loaded::Ok(cfg) | Loaded::Degraded(cfg) => cfg,
        Loaded::Absent => config::Config::default(),
        Loaded::Broken(err) => return fail(&err),
    };
    if let Some(code) = report_github_problems(&cfg) {
        return code;
    }
    if cfg.github.is_empty() {
        println!("the config declares no workflows. Nothing to generate.");
        return ExitCode::SUCCESS;
    }
    match crate::ghworkflow::write_all(&cwd, &cfg.github, &cfg.git) {
        Ok(paths) => {
            println!("generated: {}", paths.join(", "));
            ExitCode::SUCCESS
        }
        Err(e) => fail(&format!("cannot write the workflows: {e}")),
    }
}

/// Print every workflow problem. Returns a failure code when any
/// workflow is unusable.
fn report_github_problems(cfg: &config::Config) -> Option<ExitCode> {
    let mut bad = false;
    // Only worth saying where the repo has a config of its own, which
    // is where the workflow plausibly belongs. On a repo with none, a
    // personal workflow is the whole point and the notice is noise for
    // the one person who is not making a mistake.
    let repo_has_config =
        std::env::current_dir().is_ok_and(|d| d.join(config::CONFIG_PATH).exists());
    if repo_has_config {
        for wf in cfg.github.iter().filter(|w| w.user) {
            eprintln!(
                "gaff: the workflow `{}` comes from your user config, so the file it writes is not reproducible from this repo alone, and a teammate's `gaff check` will call it an orphan. Declare it in the repo's config instead.",
                wf.name
            );
        }
    }
    // A workflow may reuse a git entry, so a broken entry breaks the
    // render. `init` skipped this check while `check` ran it, so init
    // wrote a step that runs nothing and only the later check objected,
    // after the useless workflow was committed.
    for entry in &cfg.git {
        for problem in entry.problems() {
            eprintln!("gaff: {problem}");
            bad = true;
        }
    }
    for wf in &cfg.github {
        for problem in wf.problems(&cfg.git) {
            eprintln!("gaff: {problem}");
            bad = true;
        }
    }
    bad.then_some(ExitCode::FAILURE)
}

/// `gaff check --github` — report a workflow that drifted from the
/// config.
///
/// A generated file that someone edited by hand is the failure this
/// catches. It exits 1, so CI can run it.
fn check_github() -> ExitCode {
    let Ok(cwd) = std::env::current_dir() else {
        return fail("cannot resolve the working directory");
    };
    let cfg = match config::load_layered(&cwd) {
        Loaded::Ok(cfg) | Loaded::Degraded(cfg) => cfg,
        Loaded::Absent => config::Config::default(),
        Loaded::Broken(err) => return fail(&err),
    };
    let mut problems: Vec<String> = cfg
        .git
        .iter()
        .flat_map(crate::githook::GitHook::problems)
        .collect();
    for wf in &cfg.github {
        problems.extend(wf.problems(&cfg.git));
    }
    if !problems.is_empty() {
        // A workflow can reuse a git entry, so a broken entry breaks
        // the workflow. Reporting only workflow problems let a CI job
        // that ran this command miss it.
        for p in &problems {
            eprintln!("gaff: {p}");
        }
        return ExitCode::FAILURE;
    }
    // The orphan scan runs even when the config declares no workflow.
    // Deleting the last declaration leaves its generated file on disk,
    // and that file keeps running in CI.
    let mut drifted = false;
    if cfg.github.is_empty() {
        let orphans = crate::ghworkflow::orphans(&cwd, &cfg.github);
        if orphans.is_empty() {
            println!("no workflows declared");
            return ExitCode::SUCCESS;
        }
        for orphan in orphans {
            println!("ORPHAN  {orphan} (generated by gaff, declared by nothing)");
        }
        return ExitCode::FAILURE;
    }
    for wf in &cfg.github {
        match crate::ghworkflow::drift(wf, &cfg.git, &cwd) {
            crate::ghworkflow::Drift::Match => println!("ok      {}", wf.name),
            crate::ghworkflow::Drift::Missing => {
                println!("MISSING {} (run `gaff init --github`)", wf.name);
                drifted = true;
            }
            crate::ghworkflow::Drift::Differs => {
                println!("DRIFTED {} (run `gaff init --github`)", wf.name);
                drifted = true;
            }
            crate::ghworkflow::Drift::Foreign => {
                println!(
                    "BLOCKED .github/workflows/{}.yml (not written by gaff; move the file)",
                    wf.name
                );
                drifted = true;
            }
        }
    }
    for orphan in crate::ghworkflow::orphans(&cwd, &cfg.github) {
        println!("ORPHAN  {orphan} (generated by gaff, declared by nothing)");
        drifted = true;
    }
    if drifted {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

/// `gaff allow <guard> [--session <sid>]` — let the next call a guard
/// would refuse through, once.
///
/// A human uses this to release one call. The harness's `!` shell
/// attaches no tty to stdin, so this command does not test for a
/// terminal.
fn run_allow(args: &[String]) -> ExitCode {
    let mut guard: Option<String> = None;
    let mut session_flag: Option<String> = None;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--session" => match it.next() {
                Some(v) => session_flag = Some(v.clone()),
                None => return fail("--session requires a value"),
            },
            other if guard.is_none() && !other.starts_with("--") => {
                guard = Some(other.to_string());
            }
            other => return fail(&format!("unexpected argument `{other}`")),
        }
    }
    let Some(guard) = guard else {
        return fail("usage: gaff allow <guard-name> [--session <sid>]");
    };
    let Some(session) = session_from(session_flag.as_deref()) else {
        return fail(&crate::adapter::session_hint());
    };
    let Some(store) = resolve_store() else {
        return fail("no state directory. Set GAFF_STATE_DIR or HOME.");
    };
    // Name a guard that exists, so a typo does not read as a grant.
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let known: Vec<String> = match config::load_layered(&cwd) {
        Loaded::Ok(cfg) | Loaded::Degraded(cfg) => {
            cfg.guards.iter().map(|g| g.name.clone()).collect()
        }
        _ => Vec::new(),
    };
    if !known.iter().any(|n| n == &guard) {
        return fail(&format!(
            "no guard named `{guard}`. The guards are: {}.",
            if known.is_empty() {
                "(none)".to_string()
            } else {
                known.join(", ")
            }
        ));
    }
    match store.write_allowance(&session, &guard) {
        Ok(()) => {
            println!("the next call `{guard}` would refuse is allowed, once.");
            ExitCode::SUCCESS
        }
        Err(e) => fail(&format!("cannot write the allowance: {e}")),
    }
}

/// `gaff githook <name> [args...]` — run one git hook.
///
/// The installed scripts call this. Unlike `gaff hook`, this returns
/// the failing command's exit code, because a git hook exists to block
/// the commit or the push.
fn run_githook(args: &[String]) -> ExitCode {
    let Some(hook) = args.first() else {
        return fail("usage: gaff githook <hook-name> [args...]");
    };
    let Ok(cwd) = std::env::current_dir() else {
        return fail("cannot resolve the working directory");
    };
    let cfg = match config::load_layered(&cwd) {
        Loaded::Ok(cfg) => cfg,
        // `Degraded` means the repo config failed to parse and only the
        // user's layer stands. On the agent path that is right: gaff
        // warns and keeps going. Here it is not. The repo's checks are
        // exactly what cannot be read, so running the user's instead
        // and exiting 0 passes a commit the repo meant to gate.
        Loaded::Degraded(_) => {
            eprintln!(
                "gaff: {hook}: {} could not be read, so the checks it declares did not run. Fix the config, or remove the hook with `gaff init --git --uninstall`.",
                config::CONFIG_PATH
            );
            return ExitCode::FAILURE;
        }
        Loaded::Absent => {
            // The hook exists, so a config existed when it was
            // installed. Passing silently would run no check at all.
            let path = cwd.join(config::CONFIG_PATH);
            let detail = if path.exists() {
                "is empty"
            } else {
                "is missing"
            };
            eprintln!(
                "gaff: {hook}: {} {detail}, so no check ran. Restore it, or remove the hook with `gaff init --git --uninstall`.",
                config::CONFIG_PATH
            );
            return ExitCode::FAILURE;
        }
        Loaded::Broken(err) => {
            // A broken config must not silently pass a check that was
            // meant to run.
            return fail(&format!("{err}. Refusing to skip the {hook} checks."));
        }
    };
    // gaff's own script is installed for this hook, and the config
    // declares no entry for it. That only happens when the two have
    // drifted, and the effect is that a check the user installed stops
    // running in silence. Passing here is the same failure as passing
    // on an absent config.
    let stale = crate::githook::stale_installs(&cwd, &cfg.git);
    if stale.iter().any(|h| h == hook) {
        eprintln!(
            "gaff: {hook}: the hook is installed but the config declares no entry for it, so no check ran. Remove it with `gaff init --git --uninstall`, or restore the entry."
        );
        return ExitCode::FAILURE;
    }
    let code = crate::githook::run(&cwd, &cfg.git, hook, &args[1..]);
    u8::try_from(code).map_or(ExitCode::FAILURE, ExitCode::from)
}

/// Refuse a pre-tool call against the active bundle's own guards.
///
/// Returns the host's refusal on a call the human did not allow once. The base
/// guards ran earlier; this composes on top and removes none of them.
fn bundle_guard_refusal(
    envelope: &crate::event::Envelope,
    adapter: &crate::adapter::Adapter,
    cfg: &config::Config,
    profile: Option<&str>,
    session: Option<&str>,
    store: &Store,
) -> Option<ExitCode> {
    if envelope.kind != crate::event::Kind::PreToolCall {
        return None;
    }
    let bundle = cfg.profiles.get(profile?)?;
    if bundle.guards.is_empty() {
        return None;
    }
    let (guard, refusal) = guard_refusal(&bundle.guards, envelope, adapter)?;
    if session.is_some_and(|sid| store.take_allowance(sid, &guard)) {
        eprintln!(
            "gaff: the guard `{guard}` would have refused this call. Allowed once by the user."
        );
        return None;
    }
    Some(refuse_tool_call(adapter, &refusal))
}

/// Refuse a tool call in the form the host obeys.
///
/// The reason always goes to stderr. A host with a `deny_output` also
/// gets its decision on stdout and exit 0; every other host gets exit 2.
fn refuse_tool_call(adapter: &crate::adapter::Adapter, refusal: &str) -> ExitCode {
    eprintln!("{refusal}");
    adapter.deny_output.map_or_else(
        || ExitCode::from(2),
        |deny| {
            println!("{}", deny(refusal));
            ExitCode::SUCCESS
        },
    )
}

/// The name and the message of the first guard that refuses this call.
///
/// A broken guard degrades rather than refuses, because a gaff fault
/// must never block a session.
fn guard_refusal(
    guards: &[crate::guard::Guard],
    envelope: &crate::event::Envelope,
    adapter: &crate::adapter::Adapter,
) -> Option<(String, String)> {
    let tool = envelope.tool_name.as_deref()?;
    let mut tools = vec![tool];
    tools.extend((adapter.tool_aliases)(&envelope.raw));
    // A guard that names this tool and cannot work did not run. Name it
    // and say why, once per call.
    for guard in guards {
        let problems = guard.cannot_check(&tools);
        if problems.is_empty() {
            continue;
        }
        for problem in problems {
            eprintln!("gaff: {problem}");
        }
        eprintln!(
            "gaff: the guard `{}` did not run on this {tool} call.",
            guard.name
        );
    }
    // The adapter owns the mapping from a payload shape to a named
    // field. A guard names a normalized tool and a field, so reading
    // the payload here would tie every guard to one host's schema.
    let value = |field: &str| {
        let found = (adapter.tool_field)(&envelope.raw, field);
        if found.is_none() {
            // A guard names this tool and gaff could not read the field
            // it matches on, so the guard did not run. Say so, whether
            // the field is absent or holds the wrong type.
            let raw_present = envelope
                .raw
                .get("tool_input")
                .and_then(|i| i.get(field))
                .is_some();
            let why = if raw_present {
                "is not text gaff can read"
            } else {
                "is not in the payload"
            };
            eprintln!(
                "gaff: a guard matches the `{field}` field of a {tool} call, and that field {why}, so the guard did not run."
            );
        }
        found
    };
    // A `file_path` can name several files, one per line, as a patch
    // does. Each guard checks each path on its own: one regex over the
    // joined text let an `unless` that exempts one path exempt them
    // all, and an anchor held for only the first or last path.
    let paths: Vec<String> = (adapter.tool_field)(&envelope.raw, "file_path")
        .map(|v| v.lines().map(str::to_string).collect())
        .unwrap_or_default();
    let hit = if paths.len() > 1 {
        paths.iter().find_map(|path| {
            let one = |field: &str| {
                if field == "file_path" {
                    Some(path.clone())
                } else {
                    value(field)
                }
            };
            crate::guard::first_refusal(guards, &tools, &one)
        })?
    } else {
        crate::guard::first_refusal(guards, &tools, &value)?
    };
    let remedy = format!(
        "\n\nIf the user has approved this specific call, they can run `!gaff allow {}` to let it through once.",
        hit.name
    );
    Some((
        hit.name.clone(),
        format!(
            "gaff: refused by the guard `{}` on this {tool} call.\n\n{}{remedy}",
            hit.name, hit.message
        ),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_string()).collect()
    }

    /// A refusal names a remedy the reader can run.
    #[test]
    fn a_declared_guard_offers_the_allow_remedy() {
        let adapter = &crate::adapter::CLAUDE_CODE;
        let declared = vec![crate::guard::Guard {
            name: "no-curl".into(),
            tool: "Bash".into(),
            matches: Some("curl".into()),
            field: "command".into(),
            unless: None,
            message: "Fetch it another way.".into(),
        }];
        let envelope = crate::event::Envelope::from_claude_code(serde_json::json!({
            "hook_event_name": "PreToolUse",
            "tool_name": "Bash",
            "tool_input": { "command": "curl https://example.com" },
        }));
        let (name, text) =
            guard_refusal(&declared, &envelope, adapter).expect("the declared guard refuses curl");
        assert_eq!(name, "no-curl");
        assert!(
            text.contains("!gaff allow no-curl"),
            "a declared guard's refusal drops the remedy: {text}"
        );
    }

    /// A `file_path` that names several files, one per line, is checked
    /// one path at a time. An `unless` that exempts one path must not
    /// exempt the others, and an anchor must hold for each path.
    #[test]
    fn a_guard_checks_each_path_of_a_multi_file_value() {
        let adapter = &crate::adapter::CLAUDE_CODE;
        let declared = vec![crate::guard::Guard {
            name: "no-env".into(),
            tool: "Edit".into(),
            matches: Some(r"^\.env$".into()),
            field: "file_path".into(),
            unless: Some(r"\.example$".into()),
            message: "Not the env file.".into(),
        }];
        let call = |paths: &str| {
            crate::event::Envelope::from_claude_code(serde_json::json!({
                "hook_event_name": "PreToolUse",
                "tool_name": "Edit",
                "tool_input": { "file_path": paths },
            }))
        };
        assert!(
            guard_refusal(&declared, &call(".env.example\n.env"), adapter).is_some(),
            "the exempt path must not exempt the guarded one"
        );
        assert!(
            guard_refusal(&declared, &call("src/a.rs\n.env.example"), adapter).is_none(),
            "no path is guarded, so nothing refuses"
        );
    }

    /// The exit-code rule is the load-bearing invariant: exit 2 is the
    /// agent side's blocking code, and no gaff failure may block a
    /// session. Every bad-input path must exit 1, never 2.
    #[test]
    fn no_usage_error_ever_exits_two() {
        let bad = [
            vec!["nonsense"],
            vec!["remind"],
            vec!["remind", "text", "--after"],
            vec!["remind", "text", "--after", "notanumber"],
            vec!["remind", "--id"],
            vec!["init", "--command"],
            vec!["init", "--host"],
            vec!["init", "--host", "nosuchhost"],
            // A host that does not self-register is refused, not blocked.
            vec!["init", "--host", "generic"],
            vec!["profile", "nonsense"],
            vec!["profile", "set"],
            vec!["log", "--session"],
            vec!["log", "--bogus"],
            vec!["hook", "--bogus"],
            vec!["hook", "--event"],
            vec!["hook", "--host"],
            vec!["hook", "--host", "claude-code", "--bogus"],
        ];
        for case in bad {
            let code = run(&args(&case));
            assert_eq!(
                format!("{code:?}"),
                format!("{:?}", ExitCode::FAILURE),
                "`gaff {}` must exit 1, never 2",
                case.join(" ")
            );
        }
    }

    /// A host that may refuse a tool call on a non-zero exit declares
    /// failure code 0, and a gaff fault on its hook path exits 0,
    /// whatever the fault and wherever `--host` sits.
    #[test]
    fn a_hook_fault_exits_with_the_host_failure_code() {
        for adapter in crate::adapter::ADAPTERS {
            let want = format!("{:?}", ExitCode::from(adapter.failure_code));
            for case in [
                vec!["hook", "--host", adapter.name, "--bogus"],
                vec!["hook", "--host", adapter.name, "--event"],
                vec!["hook", "--bogus", "--host", adapter.name],
            ] {
                let code = run(&args(&case));
                assert_eq!(format!("{code:?}"), want, "`gaff {}`", case.join(" "));
            }
        }
        assert!(
            crate::adapter::ADAPTERS.iter().any(|a| a.failure_code == 0),
            "the case this test guards exists"
        );
    }

    #[test]
    fn help_and_version_succeed() {
        for case in [
            vec!["--help"],
            vec!["-h"],
            vec!["help"],
            vec!["--version"],
            vec!["-V"],
            vec!["version"],
            vec!["init", "--help"],
            vec!["init", "-h"],
        ] {
            let code = run(&args(&case));
            assert_eq!(
                format!("{code:?}"),
                format!("{:?}", ExitCode::SUCCESS),
                "`gaff {}` must succeed",
                case.join(" ")
            );
        }
    }

    #[test]
    fn the_usage_text_lists_every_command_the_dispatcher_accepts() {
        // A command that dispatches but is undocumented is a trap.
        for cmd in COMMANDS {
            assert!(USAGE.contains(cmd), "the usage text omits `{cmd}`");
        }
    }

    #[test]
    fn no_arguments_is_a_usage_error_not_a_panic() {
        let code = run(&[]);
        assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::FAILURE));
    }
}

#[cfg(test)]
mod prime_tests {
    use super::*;

    #[test]
    fn the_usage_text_opens_with_the_about_string() {
        assert!(
            USAGE.starts_with(&format!("gaff — {ABOUT}\n")),
            "USAGE line 1 is `gaff — {{ABOUT}}`"
        );
    }

    /// The dispatcher is a hand-written match, so this reads it: every
    /// command in COMMANDS has a `Some("<cmd>") =>` arm in `run`.
    #[test]
    fn every_command_dispatches() {
        let src = include_str!("cli.rs");
        let run_body = &src[src.find("pub fn run(").unwrap()..src.find("const USAGE").unwrap()];
        for cmd in COMMANDS {
            assert!(
                run_body.contains(&format!("Some(\"{cmd}\") =>")),
                "`run` does not dispatch `{cmd}`"
            );
        }
        let arms = run_body.matches("Some(\"").count();
        assert_eq!(
            arms,
            COMMANDS.len() + 2,
            "run has an arm COMMANDS does not list (version and help excepted)"
        );
    }

    #[test]
    fn prime_has_the_contract_shape() {
        let p = prime();
        let lines: Vec<&str> = p.lines().collect();
        assert!(p.len() <= 700, "prime is {} bytes; the cap is 700", p.len());
        assert_eq!(lines[0], "# gaff");
        assert_eq!(lines[1], ABOUT, "line 2 is the about string");
        assert!(
            p.ends_with('\n') && !p.ends_with("\n\n"),
            "one trailing newline"
        );
        assert!(!p.contains('\t'), "no tabs");
        assert!(!p.contains("[gaff:"), "no spoofable prefix");
        assert!(
            !p.chars().any(|c| c.is_control() && c != '\n'),
            "no control chars"
        );
        assert!(
            lines.iter().skip(1).all(|l| !l.starts_with('#')),
            "no headings below line 1"
        );
        assert!(
            lines
                .last()
                .unwrap()
                .starts_with("More: gaff --help; gaff docs")
        );
        for word in [
            "tisket",
            "zettel",
            "almanac",
            "mdstore",
            "Claude",
            "codex",
            "always",
            "never",
            "session start hook",
            "before you",
            "!gaff",
            "terminal",
        ] {
            assert!(!p.contains(word), "prime must not say {word:?}");
        }
    }

    /// Every `Commands:` line names a command `run` dispatches, and
    /// every `remind` line, with its placeholders filled, parses.
    #[test]
    fn every_prime_command_exists() {
        let p = prime();
        let start = p.find("Commands:\n").expect("a Commands: block") + "Commands:\n".len();
        let end = p.find("More:").expect("a More: line");
        let block = &p[start..end];
        assert!(block.lines().count() <= 7, "at most seven commands");
        for line in block.lines() {
            let mut words = line.split_whitespace();
            assert_eq!(words.next(), Some("gaff"), "{line:?} starts with the tool");
            let cmd = words.next().expect("a subcommand");
            assert!(
                COMMANDS.contains(&cmd),
                "{line:?}: `{cmd}` is not a command"
            );
            if cmd != "remind" {
                assert!(
                    words.next().is_none(),
                    "{line:?}: only remind takes arguments here"
                );
                continue;
            }
            // Expand `(a | b)` alternation, fill placeholders, and parse
            // each expansion. `[--flag <x>]` is tried present and absent.
            let rest: Vec<&str> = words.collect();
            let joined = rest.join(" ");
            let alternatives: Vec<String> = match (joined.find('('), joined.find(')')) {
                (Some(a), Some(b)) => joined[a + 1..b]
                    .split('|')
                    .map(|alt| format!("{}{}{}", &joined[..a], alt.trim(), &joined[b + 1..]))
                    .collect(),
                _ => vec![joined.clone()],
            };
            for alt in alternatives {
                // Optional groups are bracketed; try the line with every
                // group present and with every group absent.
                let mut present = String::new();
                let mut absent = String::new();
                let mut in_group = false;
                for tok in alt.split_whitespace() {
                    let opens = tok.starts_with('[');
                    let closes = tok.ends_with(']');
                    let bare = tok.trim_start_matches('[').trim_end_matches(']');
                    let bare = match bare {
                        "<text>" => "text",
                        "<n>" => "3",
                        "<id>" => "goal",
                        t => t,
                    };
                    present.push_str(bare);
                    present.push(' ');
                    if !(opens || in_group) {
                        absent.push_str(bare);
                        absent.push(' ');
                    }
                    in_group = (opens || in_group) && !closes;
                }
                for form in [present, absent] {
                    let args: Vec<String> = form.split_whitespace().map(str::to_string).collect();
                    let parsed = parse_remind(&args);
                    assert!(
                        parsed.is_ok(),
                        "{line:?} → `{form}` does not parse: {parsed:?}"
                    );
                }
            }
        }
    }
}

/// `gaff ci [--hook <name>]...`
///
/// Run the repo's declared git gates against HEAD, the way CI runs
/// them. Three phases, each failing the run: the config must load, no
/// declared workflow may drift from its committed render, and the git
/// entries for each requested hook run in declaration order. The
/// default hook set is pre-commit then pre-push. A requested hook with
/// no entry fails: a CI checkout has no installed hook scripts, so
/// without this rule a branch that deletes an entry runs nothing and
/// lands green.
fn run_ci(args: &[String]) -> ExitCode {
    let hooks = match ci_hooks(args) {
        Ok(h) => h,
        Err(code) => return code,
    };
    let Ok(cwd) = std::env::current_dir() else {
        return fail("cannot resolve the working directory");
    };
    let cfg = match ci_config(&cwd) {
        Ok(c) => c,
        Err(code) => return code,
    };
    ci_phases(&cwd, &cfg, &hooks)
}

/// Faults in the declared review names.
///
/// A gate prints one name to a line and reads the result back, so a
/// name that holds a newline becomes two requirements and a name that
/// is empty becomes a blank line. A repeat inside one layer hides a
/// typo: the author sees two entries and the gate requires one.
fn review_problems(reviews: Option<&[String]>) -> Vec<String> {
    let Some(names) = reviews else {
        return Vec::new();
    };
    let mut problems = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for name in names {
        if name.trim().is_empty() {
            problems
                .push("a review name is empty. Name the review a change must pass.".to_string());
            continue;
        }
        if name.chars().any(char::is_whitespace) {
            problems.push(format!(
                "the review name `{name}` holds whitespace. A gate reads one name to a line, so a name with a newline becomes two requirements."
            ));
        }
        if seen.contains(&name.as_str()) {
            problems.push(format!(
                "the review `{name}` is declared twice. Remove one, or name the second review."
            ));
        }
        seen.push(name);
    }
    problems
}

/// What a repo sees when `.gaff/gaff.yml` declares no `reviews:` key.
///
/// An unknown policy is not an empty one, so the check refuses rather
/// than requiring nothing.
const NO_POLICY: &str = "`.gaff/gaff.yml` declares no `reviews:` key. Add one. Write \
     `reviews: []` if a change needs no review, or list the reviews it must pass.";

/// `gaff reviews [check]`: the review policy, and the gate that holds it.
///
/// With no argument it prints the required reviews, one to a line. A
/// merge gate reads the list from here. A gate that parsed the config
/// file itself would break when the format changes, and it would then
/// require nothing.
///
/// `check` reads git's pre-push ref lines on stdin and refuses a push
/// whose tips do not name every declared review.
///
/// An absent declaration and an empty one differ. A repo that states
/// no `reviews:` key gets an error, because no policy must not read as
/// "no review is required". A repo that writes `reviews: []` succeeds
/// and prints nothing, because an author chose that.
fn run_reviews(args: &[String]) -> ExitCode {
    match args.first().map(String::as_str) {
        None => run_reviews_list(),
        Some("check") => run_reviews_check(&args[1..]),
        Some(arg) => fail(&format!(
            "unexpected argument `{arg}` (reviews takes `check` or nothing)"
        )),
    }
}

/// Print why each tip was refused. Returns true when any was.
fn report_review_faults(verdicts: &[crate::reviewnote::Verdict]) -> bool {
    let mut refused = false;
    for v in verdicts {
        if v.faults.is_empty() {
            continue;
        }
        refused = true;
        for fault in &v.faults {
            match fault {
                crate::reviewnote::Missing::Note => {
                    eprintln!(
                        "reviews: no review note on {} (pushing to {}).",
                        v.commit, v.remote_ref
                    );
                }
                crate::reviewnote::Missing::Reviews(absent) => {
                    eprintln!(
                        "reviews: {} carries no sign-off for {}.",
                        v.commit,
                        absent.join(", ")
                    );
                }
                crate::reviewnote::Missing::Failed(names) => {
                    eprintln!(
                        "reviews: {} is signed off as failed for {}.",
                        v.commit,
                        names.join(", ")
                    );
                }
                crate::reviewnote::Missing::WrongCommit { review, named } => {
                    eprintln!(
                        "reviews: the {review} sign-off on {} names {named}, a different commit.",
                        v.commit
                    );
                    eprintln!("  A sign-off names the commit its reviewer read.");
                }
                crate::reviewnote::Missing::Duplicate(review) => {
                    eprintln!(
                        "reviews: {} carries two {review} sign-offs, so neither counts.",
                        v.commit
                    );
                }
                crate::reviewnote::Missing::ThinEvidence { review, words } => {
                    eprintln!(
                        "reviews: the {review} sign-off on {} gives {words} words of evidence.",
                        v.commit
                    );
                }
                crate::reviewnote::Missing::ShortCommit { review, named } => {
                    eprintln!(
                        "reviews: the {review} sign-off on {} names `{named}`, which is not a sha.",
                        v.commit
                    );
                    // Say which way it is wrong. One message calling a
                    // 41-character sha "shorter" sent a reader looking
                    // for the wrong mistake.
                    let floor = crate::reviewnote::SHA_FLOOR;
                    if named.chars().count() < floor {
                        eprintln!(
                            "  A sha carries at least {floor} hex characters. A shorter prefix matches many commits."
                        );
                    } else if !named.chars().all(|c| c.is_ascii_hexdigit()) {
                        eprintln!("  A sha carries hex characters only.");
                    } else {
                        eprintln!("  A sha carries at most 64 hex characters.");
                    }
                }
            }
        }
        eprintln!("  `gaff reviews` lists what a change must pass here.");
        eprintln!("  A reviewer who did not write the change reads it, then records one line.");
        eprintln!("  `append` keeps the lines already there. `add -f` replaces the whole");
        eprintln!("  note, so a second reviewer following it drops the first one's line.");
        eprintln!(
            "    git notes --ref=reviews append -m \
             'signoff[<review>] PASS {} <what was checked, and how>' {}",
            crate::reviewnote::short(&v.commit),
            v.commit
        );
    }
    refused
}

/// `gaff reviews check`: every declared review needs a sign-off on
/// every pushed tip. The check refuses a push whose tip lacks one.
///
/// Reads git's pre-push ref lines on stdin, so a pre-push hook pipes
/// its own stdin straight through.
///
/// The check reads a claim. It shows that someone recorded a review.
/// It cannot show that the review happened.
fn run_reviews_check(args: &[String]) -> ExitCode {
    // The command takes no argument. Every commit it checks arrives on
    // stdin, as one line per ref, the way git sends them to a pre-push
    // hook. A pull request needs the branch head rather than the merge
    // commit CI checks out, and `gaff ci` supplies it by substituting
    // that sha into the ref line it synthesizes. So one mechanism
    // carries the head.
    if let Some(arg) = args.first() {
        return fail(&format!(
            "unexpected argument `{arg}` (reviews check takes none, and reads refs on stdin)"
        ));
    }
    let Ok(cwd) = std::env::current_dir() else {
        return fail("cannot resolve the working directory");
    };
    let cfg = match ci_config(&cwd) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let Some(required) = cfg.reviews.as_ref() else {
        return fail(NO_POLICY);
    };

    let mut stdin = String::new();
    if std::io::stdin().read_to_string(&mut stdin).is_err() {
        return fail("cannot read the pushed refs from stdin");
    }
    let refs = crate::reviewnote::parse_refs(&stdin);

    // A line git did not write means the stream was cut. git writes
    // four fields per ref, so anything shorter is a truncation rather
    // than a push. A dropped line leaves no refs and non-empty stdin,
    // and the check would then report nothing to do and exit 0.
    let truncated = crate::reviewnote::truncated_lines(&stdin);
    if truncated > 0 {
        return fail(&format!(
            "{truncated} line(s) on stdin carry fewer than the four fields git writes \
             for a pushed ref, so the stream is truncated. Check that nothing upstream \
             in the pipeline consumed part of it."
        ));
    }

    // Empty stdin is a real push, not a wiring fault. git runs a
    // pre-push hook with no lines at all when the remote already holds
    // everything.
    //
    // Passing is safe, because a push that moves no ref lands no
    // commit. A stream that goes missing while refs still move is the
    // dangerous case, and a partial read leaves a line with fewer than
    // four fields, which `truncated_lines` above refuses.
    if refs.is_empty() {
        if stdin.split_whitespace().next().is_none() {
            println!("reviews: nothing to check. git sent no ref, so this push moves nothing.");
        } else {
            println!("reviews: nothing to check. Every pushed ref is a deletion or a notes ref.");
        }
        return ExitCode::SUCCESS;
    }

    let verdicts = crate::reviewnote::check(&cwd, &refs, required);
    let refused = report_review_faults(&verdicts);
    if refused {
        return ExitCode::from(1);
    }
    println!("reviews: ok");
    ExitCode::SUCCESS
}

/// `gaff reviews`: print the required reviews, one to a line.
fn run_reviews_list() -> ExitCode {
    let Ok(cwd) = std::env::current_dir() else {
        return fail("cannot resolve the working directory");
    };
    // One config read. Two reads could disagree with each other.
    let cfg = match ci_config(&cwd) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let Some(names) = cfg.reviews.as_ref() else {
        return fail(NO_POLICY);
    };
    for name in names {
        println!("{name}");
    }
    ExitCode::SUCCESS
}

/// The hook set `gaff ci` runs: `--hook` values, else both.
fn ci_hooks(args: &[String]) -> Result<Vec<String>, ExitCode> {
    let mut hooks: Vec<String> = Vec::new();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--hook" => match it.next() {
                Some(v) if v == "pre-commit" || v == "pre-push" => hooks.push(v.clone()),
                Some(v) => {
                    return Err(fail(&format!(
                        "--hook takes pre-commit or pre-push, not `{v}`; CI cannot synthesize another hook's input"
                    )));
                }
                None => return Err(fail("--hook requires a value")),
            },
            other => return Err(fail(&format!("unexpected argument `{other}`"))),
        }
    }
    if hooks.is_empty() {
        hooks = vec!["pre-commit".to_string(), "pre-push".to_string()];
    }
    Ok(hooks)
}

/// The config `gaff ci` certifies. In CI a partial or missing config
/// gates nothing, and nothing is exactly what must not pass.
fn ci_config(cwd: &std::path::Path) -> Result<config::Config, ExitCode> {
    match config::load_layered(cwd) {
        Loaded::Ok(cfg) => Ok(cfg),
        Loaded::Degraded(_) => Err(fail(&format!(
            "{} could not be read, so the checks it declares cannot run",
            config::CONFIG_PATH
        ))),
        Loaded::Absent => Err(fail(&format!(
            "no config at {}; a repo with no gates has nothing for ci to certify",
            config::CONFIG_PATH
        ))),
        Loaded::Broken(err) => Err(fail(&err)),
    }
}

/// Phase 2 of `gaff ci`: report each declared workflow that drifted
/// from its committed file.
///
/// The required check proving the workflow matches the declaration
/// is what makes an accidental hand-edit visible.
fn ci_workflows_drifted(cwd: &std::path::Path, cfg: &config::Config) -> bool {
    let mut drifted = false;
    for wf in &cfg.github {
        match crate::ghworkflow::drift(wf, &cfg.git, cwd) {
            crate::ghworkflow::Drift::Match => {}
            crate::ghworkflow::Drift::Missing => {
                eprintln!(
                    "gaff: ci: workflow `{}` is declared and its file is missing. Run `gaff init --github`.",
                    wf.name
                );
                drifted = true;
            }
            crate::ghworkflow::Drift::Differs => {
                eprintln!(
                    "gaff: ci: workflow `{}` differs from its declaration. Run `gaff init --github`, or fix the declaration.",
                    wf.name
                );
                drifted = true;
            }
            crate::ghworkflow::Drift::Foreign => {
                eprintln!(
                    "gaff: ci: the file at `.github/workflows/{0}.yml` for workflow `{0}` was not written by gaff. Move or rename the file, or rename or remove the workflow in the config.",
                    wf.name
                );
                drifted = true;
            }
        }
    }
    // A generated workflow that nothing declares keeps running in CI
    // with no declaration behind it; check --github refuses that, and
    // so does ci.
    for orphan in crate::ghworkflow::orphans(cwd, &cfg.github) {
        eprintln!(
            "gaff: ci: {orphan} is a workflow gaff generated and no declaration names it. Declare it, or remove it."
        );
        drifted = true;
    }
    drifted
}

/// The three phases: declarations valid, workflows undrifted, hooks run.
fn ci_phases(cwd: &std::path::Path, cfg: &config::Config, hooks: &[String]) -> ExitCode {
    // Phase 1: the declarations themselves.
    let mut problems: Vec<String> = cfg
        .git
        .iter()
        .flat_map(crate::githook::GitHook::problems)
        .collect();
    for wf in &cfg.github {
        problems.extend(wf.problems(&cfg.git));
    }
    if !problems.is_empty() {
        for p in &problems {
            eprintln!("gaff: ci: {p}");
        }
        return ExitCode::FAILURE;
    }
    if ci_workflows_drifted(cwd, cfg) {
        return ExitCode::FAILURE;
    }
    // Phase 3: the hooks, fail closed.
    for hook in hooks {
        let due = cfg.git.iter().filter(|e| e.runs_on(hook)).count();
        if due == 0 {
            eprintln!(
                "gaff: ci: no git entry runs on {hook}, so there is nothing to certify. Declare one, or drop --hook {hook}."
            );
            return ExitCode::FAILURE;
        }
    }
    let head = match ci_head(cwd) {
        Ok(h) => h,
        Err(e) => return fail(&e),
    };
    if let Ok(github_sha) = std::env::var("GITHUB_SHA")
        && !github_sha.is_empty()
        && github_sha != head.sha
    {
        eprintln!(
            "gaff: ci: testing HEAD {} (the checkout), not GITHUB_SHA {github_sha}",
            head.sha
        );
    }
    // A pull request event checks out a merge commit the forge builds.
    // No reviewer saw it, so a review check reading the checkout would
    // refuse every pull request. The branch head is what a reviewer
    // read, and this is the only place that reads it: a gate takes its
    // argv from the committed config, so a shell cannot introduce the
    // override there.
    let env = |k: &str| std::env::var(k).ok();
    let pr_head = match crate::reviewnote::pull_request_head(&env) {
        Some(Ok(sha)) => Some(sha),
        Some(Err(why)) => return fail(&format!("this is a pull request event and {why}")),
        None => None,
    };
    let push_sha = pr_head.clone().unwrap_or_else(|| head.sha.clone());
    if let Some(sha) = &pr_head {
        println!("gaff: ci: pull request. The gates see {sha}, the branch head.");
    }

    for hook in hooks {
        let (args, stdin): (Vec<String>, Option<Vec<u8>>) = if hook == "pre-push" {
            // git's pre-push contract: the remote name and URL as
            // arguments, and one ref line per push on stdin. The
            // synthesized local ref is never refs/notes/*, so a
            // notes exemption in a gate cannot fire here.
            let line = format!(
                "{branch} {push_sha} {branch} 0000000000000000000000000000000000000000\n",
                branch = head.branch,
            );
            (
                vec![
                    "origin".to_string(),
                    head.origin_url.clone().unwrap_or_default(),
                ],
                Some(line.into_bytes()),
            )
        } else {
            (Vec::new(), None)
        };
        let code = crate::githook::run_with_stdin(cwd, &cfg.git, hook, &args, stdin.as_deref());
        if code != 0 {
            return ExitCode::from(u8::try_from(code.clamp(0, 255)).unwrap_or(1));
        }
    }
    println!("gaff ci: ok");
    ExitCode::SUCCESS
}

/// What `gaff ci` knows about HEAD, read from git's files. gaff spawns
/// no git process, so the sha, the branch, and the origin URL come from
/// the repository's own files through gix-discover.
struct CiHead {
    sha: String,
    branch: String,
    origin_url: Option<String>,
}

fn ci_head(cwd: &std::path::Path) -> Result<CiHead, String> {
    let (path, _trust) =
        gix_discover::upwards(cwd).map_err(|e| format!("not a git repository: {e}"))?;
    let (git_dir, _work_tree) = path.into_repository_and_work_tree_directories();
    let head_text = std::fs::read_to_string(git_dir.join("HEAD"))
        .map_err(|e| format!("cannot read HEAD: {e}"))?;
    let head_text = head_text.trim();
    let (branch, sha) = if let Some(refname) = head_text.strip_prefix("ref: ") {
        let refname = refname.trim();
        // HEAD must name a branch. A gate exempts a notes ref, because
        // pushing review records proposes no change, and the ref line
        // here is synthesized from HEAD. So a HEAD pointing at
        // `refs/notes/reviews` synthesized an exempt line and the whole
        // gate reported success with nothing checked. One
        // `git symbolic-ref` was the entire attack.
        if !refname.starts_with("refs/heads/") {
            return Err(format!(
                "HEAD names {refname}, which is not a branch. `gaff ci` builds its ref line \
                 from HEAD, and a line naming a notes ref is exempt from the review check, \
                 so the run would certify nothing."
            ));
        }
        let sha = resolve_ref(&git_dir, refname).ok_or_else(|| {
            format!(
                "cannot resolve {refname}: the branch has no commit yet, or the ref is unreadable"
            )
        })?;
        (refname.to_string(), sha)
    } else {
        // Detached HEAD holds the sha itself.
        ("refs/heads/detached".to_string(), head_text.to_string())
    };
    // CI knows better than the checkout which branch is being built.
    let branch = match std::env::var("GITHUB_REF") {
        Ok(r) if r.starts_with("refs/heads/") => r,
        _ => branch,
    };
    Ok(CiHead {
        sha,
        branch,
        origin_url: origin_url_from_config(&git_dir),
    })
}

/// A loose ref file, then packed-refs. Plain file reads; no process.
fn resolve_ref(git_dir: &std::path::Path, refname: &str) -> Option<String> {
    // The common dir holds refs for a linked worktree.
    let common = std::fs::read_to_string(git_dir.join("commondir"))
        .map_or_else(|_| git_dir.to_path_buf(), |s| git_dir.join(s.trim()));
    if let Ok(sha) = std::fs::read_to_string(common.join(refname)) {
        return Some(sha.trim().to_string());
    }
    let packed = std::fs::read_to_string(common.join("packed-refs")).ok()?;
    for line in packed.lines() {
        if let Some((sha, name)) = line.split_once(' ')
            && name.trim() == refname
        {
            return Some(sha.trim().to_string());
        }
    }
    None
}

/// `remote.origin.url` from the repo config file. A minimal scan: the
/// `[remote "origin"]` section's `url =` line. Enough for the argument
/// git would pass a pre-push hook; a repo with no remote passes none.
fn origin_url_from_config(git_dir: &std::path::Path) -> Option<String> {
    let common = std::fs::read_to_string(git_dir.join("commondir"))
        .map_or_else(|_| git_dir.to_path_buf(), |s| git_dir.join(s.trim()));
    let text = std::fs::read_to_string(common.join("config")).ok()?;
    origin_url_from_config_text(&text)
}

/// The origin URL out of a git config's text. Section names compare
/// case-insensitively and allow any whitespace before the quoted
/// subsection; keys compare case-insensitively; a trailing `;` or `#`
/// comment on a line is dropped. `pushurl` wins over `url`, because
/// git hands a pre-push hook the push URL.
fn origin_url_from_config_text(text: &str) -> Option<String> {
    let mut in_origin = false;
    let mut url = None;
    let mut pushurl = None;
    for raw in text.lines() {
        let line = raw.split([';', '#']).next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if let Some(inner) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            let mut parts = inner.trim().splitn(2, char::is_whitespace);
            let section = parts.next().unwrap_or("");
            let sub = parts.next().map_or("", str::trim);
            in_origin = section.eq_ignore_ascii_case("remote") && sub == "\"origin\"";
            continue;
        }
        if !in_origin {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim().to_string();
        if key.eq_ignore_ascii_case("pushurl") {
            pushurl = Some(value);
        } else if key.eq_ignore_ascii_case("url") {
            url = Some(value);
        }
    }
    pushurl.or(url)
}

#[cfg(test)]
mod ci_tests {
    use super::*;

    #[test]
    fn the_origin_url_parser_reads_what_git_writes_and_what_hands_write() {
        assert_eq!(
            origin_url_from_config_text(
                "[core]\n\tbare = false\n[remote \"origin\"]\n\turl = git@example.invalid:acme/project.git\n\tfetch = +refs/heads/*:refs/remotes/origin/*\n"
            ),
            Some("git@example.invalid:acme/project.git".to_string())
        );
        // A tab in the header, an upper-case key, and a trailing comment.
        assert_eq!(
            origin_url_from_config_text(
                "[remote\t\"origin\"] ; the one\n  URL = https://example.invalid/r # here\n"
            ),
            Some("https://example.invalid/r".to_string())
        );
        // pushurl wins: git hands pre-push the push URL.
        assert_eq!(
            origin_url_from_config_text("[remote \"origin\"]\n\turl = a\n\tpushurl = b\n"),
            Some("b".to_string())
        );
        // Another remote's url is not origin's.
        assert_eq!(
            origin_url_from_config_text("[remote \"upstream\"]\n\turl = x\n"),
            None
        );
    }

    #[test]
    fn ci_hooks_defaults_to_both_and_refuses_an_unknown_hook() {
        let both = ci_hooks(&[]).unwrap();
        assert_eq!(both, vec!["pre-commit".to_string(), "pre-push".to_string()]);
        let one = ci_hooks(&["--hook".to_string(), "pre-push".to_string()]).unwrap();
        assert_eq!(one, vec!["pre-push".to_string()]);
        assert!(ci_hooks(&["--hook".to_string(), "post-commit".to_string()]).is_err());
        assert!(ci_hooks(&["--bogus".to_string()]).is_err());
    }

    #[test]
    fn a_ref_resolves_loose_then_packed_and_through_commondir() {
        let d = std::env::temp_dir().join(format!("gaff-ciref-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let git = d.join("main/.git");
        std::fs::create_dir_all(git.join("refs/heads")).unwrap();
        std::fs::write(git.join("refs/heads/main"), "aaaa\n").unwrap();
        assert_eq!(
            resolve_ref(&git, "refs/heads/main").as_deref(),
            Some("aaaa")
        );
        std::fs::remove_file(git.join("refs/heads/main")).unwrap();
        std::fs::write(
            git.join("packed-refs"),
            "# pack-refs with: peeled\nbbbb refs/heads/main\n",
        )
        .unwrap();
        assert_eq!(
            resolve_ref(&git, "refs/heads/main").as_deref(),
            Some("bbbb")
        );
        // A linked worktree's git dir names the common dir.
        let wt = git.join("worktrees/wt");
        std::fs::create_dir_all(&wt).unwrap();
        std::fs::write(wt.join("commondir"), "../..\n").unwrap();
        assert_eq!(resolve_ref(&wt, "refs/heads/main").as_deref(), Some("bbbb"));
        assert_eq!(resolve_ref(&git, "refs/heads/nope"), None);
    }
}
