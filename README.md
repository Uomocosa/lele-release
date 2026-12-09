# lele-release

One command releases the whole fleet:

```text
just release patch      # 0.0.8 -> 0.0.9
just release minor      # 0.0.8 -> 0.1.0
just release major      # 0.0.8 -> 1.0.0
```

The fleet is a set of separate repositories that depend on each other. They are
cloned separately, so every dependency in a *commit* is an immutable git pin:

```toml
atomic-delegate-macros = { git = "https://github.com/Uomocosa/lele-rust-linter", tag = "v0.0.4" }
```

But while you work, the same manifest in your working tree holds a sibling path:

```toml
atomic-delegate-macros = { path = "../lele-rust-linter/crates/atomic-delegate-macros" }
```

A git content filter keeps both forms in sync automatically: commits carry pins,
the working tree carries paths. Editing a dependency is picked up by the next
`cargo build` in every dependent, with no commands.

## Install

```bash
cd lele-release
just install          # cargo install --locked --force --path .
just setup            # install the git filter for this machine
just hooks            # install the prek commit/push gates
just tools            # verify the installed version
```

`just setup` writes three things, all machine-local:

| File | Content |
|---|---|
| `~/.config/git/lele-pins.gitconfig` | the `filter.lele-pins.clean`/`smudge` commands, rendered from `pins.gitconfig.template` with the absolute binary path and `required = true` (git refuses to check out or add a file when the filter fails) |
| `~/.gitconfig` | one `includeIf "hasconfig:remote.*.url:https://github.com/Uomocosa/**"` pointing at the file above |
| `<fleet>/bin/` | one shim per fleet tool (`lele-lint`, `lele-bevy-lint`, `lele-function-taxonomy`), rendered from `shim.sh.template` |

It then prints which repos still miss the committed attribute line. Add it once
per repo (and commit it):

```gitattributes
Cargo.toml filter=lele-pins
```

`git config --unset` the filter (or delete the included file) to switch the
machine back to plain pin behaviour; nothing in the repos changes.

## How development works

```text
                     working tree                  commit / clone
Cargo.toml    path = "../lele-rust-linter/…"   tag = "v0.0.4"
                     ^          smudge                 ^
                     |  (checkout)                     |  clean (git add)
                     +---------------------------------+
```

- **smudge** runs on checkout: `git` pins become `path` pins when the sibling
  checkout exists. If it does not exist (plain clone, CI), the file is passed
  through unchanged, which is exactly the online form.
- **clean** runs on `git add`: a `path` that points into another fleet repo
  becomes a `git` pin at that repo's latest tag (a `rev` of `origin/main` only
  when the dependency has never been tagged). Because pins move only at a
  release, committing inside a dependency never dirties its dependents.
- Because git compares `clean(worktree)` with the index, `git status` stays
  clean even though the working tree differs from the commit.

Verify a repo:

```bash
git check-attr filter -- Cargo.toml     # Cargo.toml: filter: lele-pins
git config --get filter.lele-pins.clean # /home/…/lele-release pins clean %f
grep 'path = ' Cargo.toml               # working tree form
git cat-file -p HEAD:Cargo.toml | grep tag   # committed form
cargo tree -i lele-bevy-preview         # shows a path source
```

A machine without the filter simply checks out pins and behaves like CI. The
filter never fails a git operation: on any error it passes the content through.

## Fleet tools without installing

The same split as the pins, applied to the tools: committed justfiles call the
proper command (`lele-lint .`), and on your machine that name resolves to a shim
in `<fleet>/bin/` that builds the sibling checkout and runs it.

```text
                 committed justfile        your machine (shim first on PATH)
lint:            lele-lint .          ->   <fleet>/bin/lele-lint
                                             cd ../lele-rust-linter && cargo build -p lele-lint
                                             exec ../lele-rust-linter/target/debug/lele-lint .
```

- A change in `lele-rust-linter` reaches every repo's `just lint` and commit
  hooks on the next run, with no `just install`. Cargo rebuilds only when the
  tool's source changed.
- The build runs inside the tool's repo, so it uses that repo's toolchain and
  `target/`, and is shared by every caller.
- `LELE_USE_INSTALLED=1`, or a missing sibling checkout, runs the installed
  binary in `~/.cargo/bin` instead. Use it when the tool is mid-edit and does
  not compile.
- `lele-release` itself is not shimmed: git runs it as the pins filter on every
  `git add`, so it stays an installed, stable binary (`just install`). A run that
  released lele-release reinstalls it automatically (see below).

Activate once, in your shell profile, **before** `~/.cargo/bin`:

```bash
export PATH="/path/to/fleet/bin:$PATH"
```

`lele-release status` shows, per tool, whether the shim is active or shadowed;
`just tools` in a tool repo prints the resolved binary and its version.

## Commands

| Command | What it does |
|---|---|
| `lele-release status` | fleet table: version, tag, commits since tag, tree state, pins, filter state, what a release would do |
| `lele-release release <patch\|minor\|major>` | preflight → bump → pin → commit → tag → atomic push, in dependency order |
| `--only a,b` / `--exclude c` | restrict the release set (mutually exclusive); a full run is the default |
| `--dry-run` | print the plan and the affected set, write nothing |
| `--no-install` | skip the automatic `just install` reinstall of lele-release after releasing it |
| `lele-release setup` | install the git filter and the `<fleet>/bin` tool shims for this machine |
| `lele-release pins clean\|smudge` | internal, invoked by git; hidden from help |

Exit codes: `0` success or nothing to do, `1` failure (preflight, hook, push).

## Logging

Every run appends to `${XDG_STATE_HOME:-$HOME/.local/state}/lele-release/lele-release.log`.
Each line has a timestamp, level, pid, subcommand and structured fields. The file
records `info` and above: subcommand and args at start, exit code and duration at
the end, every git/just command (cwd, args, exit code, duration, stderr tail on
failure), preflight decisions, plan steps, pin smudge/clean changes and release
steps. `warn` and above also go to stderr.

`LELE_RELEASE_LOG` takes an EnvFilter expression (`debug`, `lele_release=trace`,
…); when set it raises both the file and stderr levels. Log setup failures are
ignored — the command still runs with no file. **Logs never go to stdout**:
`pins smudge`/`pins clean` use stdout for the file content, so a stray log line
there would corrupt a manifest.

```bash
LELE_RELEASE_LOG=debug lele-release status
LOG=${XDG_STATE_HOME:-$HOME/.local/state}/lele-release/lele-release.log
tail -n 50 "$LOG"
grep 'subcommand="release"' "$LOG" | tail -50
```

`status` and `release` are wrapped by an uncommitted `justfile` at the fleet
root:

```make
status:
    lele-release --root . status

release level *args:
    lele-release --root . release {{level}} {{args}}
```

## Release semantics

```text
changed(r) = commits since r's latest tag > 0          (no tag at all also counts)
stale(r)   = a tag/rev pin in r is behind its dependency's latest tag
affected   = changed ∪ stale ∪ every transitive dependent of those
```

- A dependency change forces its dependents to re-pin, and a re-pin is a
  manifest change, so dependents are released in the same run. After a full run
  `changed` and `stale` are both empty, and the next run prints
  `nothing to release`. No repo is ever left behind by accident.
- A stale repo is planned even with no commits since its own tag; its reason
  reads `pin behind: <dependency> vX -> vY` (plus ` +N` when more pins are
  behind), and `--dry-run` prints the re-link lines for it.
- `--only`/`--exclude` deliberately leave work pending; `status` shows it and
  the next full run picks it up.
- Order is dependency-first (Kahn). A cycle is a refusal, never a guess.

Preflight runs each selected repo's `just fmt`, `just lint` and `just test`, and
restores a `Cargo.lock` that a local build rewrote. The release commit and the
push then skip hooks (`--no-verify`): the gate already ran, and the hooks' cargo
invocations would rewrite the path-form lock mid-flight.

Per repo, in order:

```text
1. fetch · clean tree · on main · HEAD == origin/main · version == latest tag
2. re-link every fleet dependency pinned by tag/rev to its sibling path form
   (working tree only; Cargo.lock is re-smudged to the same local form)
3. bump the version in [package] or [workspace.package]
4. normalise Cargo.lock: every fleet dependency entry gets the git source of
   its dependency's new tag (offline; the SHA comes from the tag itself)
5. git add (every manifest + Cargo.lock) · commit "chore(release): X.Y.Z"
   — the clean filter writes the pins here
6. git tag -a vX.Y.Z
7. git push --atomic origin main vX.Y.Z          (pre-push hooks run here)
8. on rejection: reset --hard origin/main and delete the local tag
```

Step 2 also covers a working tree that already holds the committed pin form: a
fleet dependency left as `git` + `tag` is converted back to its sibling path
before the release, so the clean filter records the dependency's **current** tag
instead of the stale one. Each re-link prints

```text
relink  <repo>  <dependency>  tag vX.Y.Z -> path (will pin current)
```

and `--dry-run` prints the same lines without writing anything, so a release can
never ship a pin that is already behind its dependency.

There is no ledger and no `--resume`: a repo is "done" when its version equals
its tag and it has no commits since it. Re-running after an interruption skips
finished repos and continues with the rest. Because the push is atomic, a repo
is never left half-released.

The tool never force-pushes, never moves a tag, and never rebases.

After a run that released lele-release it reinstalls itself with `just install`
at the very end (not mid-run, because the remaining repos' git filters call the
installed binary). Other repos are never installed. `status` and `release` warn
when the running binary is older than the latest tag.

## Pin forms

| Situation | Committed form |
|---|---|
| dependency has a release tag | `tag = "vX.Y.Z"` |
| dependency has never been tagged | `rev = "<origin/main sha>"` |
| same repo (workspace member) | `path = "crates/…"` |
| local development | `path = "../sibling/…"` (smudged, never committed) |

`branch = "main"` is not used: it makes builds depend on when `cargo update` ran
instead of on what you released.

## Fleet map

```text
lele-rust-linter            atomic-delegate-macros, lele-lint, lele-bevy-lint, lele-snake-case
lele-rust-function-taxonomy atomic-delegate-macros
telegram-bot-helper         atomic-delegate-macros; telegram-bot-helper, telegram-bot-helper-macros, lele-bevy-preview
lele-release                atomic-delegate-macros
freenet-contract-harness    —
freenet-libp2p-bevy-plugin  atomic-delegate-macros, telegram-bot-helper, lele-bevy-preview, freenet-contract-harness
```

One version and one `vX.Y.Z` tag per repo, including repos with several crates
(the workspace version is the release version). A new repository starts at
`0.0.1`, and its **first release tags that version without bumping**
(`0.0.1 -> 0.0.1`, reason `first release`); later releases bump normally.

## Troubleshooting

| Symptom | Cause / fix |
|---|---|
| `Cargo.toml` shows `tag = …` in the working tree | filter not installed, or the sibling checkout is missing: `just setup` |
| `git status` clean but the file has paths | correct: the filter cleans on read |
| `Cargo.lock` dirty after a build | expected in path mode; preflight restores it and the release rewrites it in git form |
| `release` refuses: working tree not clean | commit or stash first; the tool only creates the release commit |
| `release` refuses: version does not match tag | the repo drifted: bump the manifest to the tag, or release it from a clean state |
| `release` refuses: not in sync | push or pull; the tool never releases an unpushed tree |
| `release` stopped midway | fix the failure and run the same command; finished repos are skipped |
| dependent needs a newer, unreleased dependency | commit both, then release in the same session: the release re-pins the dependent |
| `--only` left repos behind | intended; the next full release converges |
| `just lint` misses a rule you just added to the linter | the installed binary ran: put `<fleet>/bin` before `~/.cargo/bin` on PATH (`lele-release status`) |
| hooks fail because the linter is mid-edit | `LELE_USE_INSTALLED=1 git commit …`, or fix the linter first |
| filter silently missing after moving the workspace | the include file is gone; re-run `just setup` |
| push rejected by a hook | the release rolled back locally; fix the hook failure and re-run |

## Design notes

- **Not a monorepo, not a registry.** The repos must clone independently, so the
  committed form has to be a remote source. Local folders are a *working tree*
  concern, which is exactly what a git content filter expresses.
- **Not `path` in commits.** A clone outside the folder layout cannot resolve it.
- **Not a push hook that rewrites manifests.** A hook can accept or reject a
  push; it cannot change the commits being pushed without changing their SHAs.
- **Not `branch = "main"`.** Then the consumer's `Cargo.lock` is the only pin,
  and "latest" depends on when someone last ran `cargo update`.
- **Why pins point at tags:** readable in diffs, immutable by policy, and the
  dependency graph is visible on GitHub. The tool verifies each tag resolves.

## Hacking on the tool

```bash
just build      # cargo build --all-targets --all-features
just test       # cargo nextest run --all-targets --all-features
just clippy     # -D warnings (pedantic + nursery)
just lint       # lele-lint .
```

Layout follows the fleet conventions: one type per `src/` file, method bodies in
`mtds/<type>/<method>.rs`, `__basic__/` for behaviour-free types.

- `src/fleet.rs` — the repo graph and the public operations
- `src/repo.rs` — one git repo: tags, readiness, the release sequence
- `mtds/fleet/pins.rs` — read pins out of manifests
- `mtds/fleet/clean_manifest.rs` / `smudge_manifest.rs` — the filter transforms
- `mtds/fleet/plan.rs` — changed/affected/order
