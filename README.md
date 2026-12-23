# gaff

A hook runner that adds project instructions to coding-agent sessions and refuses selected tool calls and stops.

gaff is one of the [eng.rip](https://eng.rip/) tools.

## Highlights

- [Guards](https://gaff.eng.rip/configuration/#guards) refuse tool calls that match a pattern.
- [Sections](https://gaff.eng.rip/configuration/#sections) deliver project text at session start, after the host shortens conversation history, and at configured intervals.
- [Holds and command checks](https://gaff.eng.rip/configuration/#refusing-a-stop) keep an agent working before it stops.
- [Git hooks](https://gaff.eng.rip/configuration/#git-hooks) block commits and pushes when checks fail.
- [CI workflows](https://gaff.eng.rip/configuration/#github-workflows) run checks from the same declaration.
- [Review checks](https://gaff.eng.rip/configuration/#reviews) require recorded sign-offs before a push.
- [Host adapters](https://gaff.eng.rip/configuration/#host-adapters-and-the-event-vocabulary) connect gaff to the program running an agent.

## Installation

gaff supports macOS and Linux. Install with one of:

```sh
brew install cjohnhanson/tap/gaff
cargo install --locked gaff
uv tool install gaffr
npm install -g gaffr
```

Each package installs the `gaff` command.
Prebuilt binaries and Debian packages are on the [releases page](https://github.com/cjohnhanson/gaff/releases).

| Package manager | Command |
| --- | --- |
| [Nix](https://nixos.org/) | `nix profile install github:cjohnhanson/gaff` |

### Building

The source build needs Rust 1.88 or newer and a C compiler.

```sh
git clone https://github.com/cjohnhanson/gaff
cd gaff
cargo build --release
./target/release/gaff --version
```

Copy `target/release/gaff` into a directory on `PATH`.

## Example

A section is a file of project instructions.
Create `.gaff/gaff.yml`, or add this entry to its existing `sections` list:

```yaml
sections:
  - name: conventions
    file: sections/conventions.md
```

Create `.gaff/sections/conventions.md`:

```markdown
Stage files by name. Run the tests before every commit.
```

Register the Claude Code hooks and check the configuration:

```console
$ gaff init
gaff hooks registered in .claude/settings.local.json

$ gaff check
config ok: 0 reminder(s), 1 section(s), 0 guard(s), cap 4096 bytes

```

Git does not ignore `.claude/settings.local.json` automatically.
Follow the [tutorial](https://gaff.eng.rip/getting-started/) to check the section in a session.

## Documentation

Start with the [tutorial](https://gaff.eng.rip/getting-started/) or look up fields in the [configuration reference](https://gaff.eng.rip/configuration/).
Read [how gaff works](https://gaff.eng.rip/how-it-works/) for counting and delivery.

Codex, Antigravity, and custom runners require a version later than 0.1.4.

List the bundled pages, then read one:

```console
$ gaff docs
...

$ gaff docs getting-started
...

```

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

[MIT](LICENSE).
