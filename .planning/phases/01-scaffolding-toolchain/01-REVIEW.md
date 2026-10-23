---
phase: 01-scaffolding-toolchain
reviewed: 2026-10-23T03:27:32Z
depth: standard
files_reviewed: 2
files_reviewed_list:
  - .gitattributes
  - .github/workflows/ci.yml
findings:
  critical: 0
  warning: 3
  info: 3
  total: 6
status: issues_found
---

## Summary

Incremental adversarial re-review of the two files changed since `0fdd2ce`
(`.gitattributes`, `.github/workflows/ci.yml`), cross-checked against workspace
context: `Cargo.toml`, `rustfmt.toml` (`newline_style = "Unix"`), the root
`rust-toolchain.toml` (`channel = "1.85"`), and the git index eol state.

Both delta changes are genuine fixes, verified sound:

- **`.gitattributes` `* text=auto eol=lf`** — correctly forces LF on checkout on all
  three OS runners. This resolves the implied `windows-latest` failure mode: Git on
  GitHub's Windows runners restores text files as CRLF by default, and with
  `rustfmt.toml newline_style = "Unix"`, `cargo fmt --all -- --check` (ci.yml:16)
  would then flag every file. `git ls-files --eol` confirms the index holds no CRLF
  blobs and the tracked tree contains no binary assets, so `text=auto`'s content
  sniffing cannot normalize/corrupt anything today.
- **Static-link gate wording** — rustc now emits static-PIE binaries for musl targets,
  which `file` on ubuntu-latest reports as "static-pie linked"; the old
  `grep 'statically linked'` would have gone red without a code change. The widened
  alternation covers both old and new `file` wording. Verified the gate still FAILS
  when staticness is absent: `file` names dynamic executables
  "dynamically linked, interpreter …", which matches neither alternative
  ("dynamically" is not "statically"). No false-pass.

Checklist results: shell quoting is safe (all run steps are static strings, no
untrusted interpolation); the matrix + `fail-fast: false` job structure is correct;
events are `push`/`pull_request` only — no `pull_request_target`, no secrets, no
publish or cache-write surfaces; the `eol=lf`/rustfmt interplay is correct on all
three runners. Remaining findings are robustness/maintainability grade (3 Warnings)
plus 3 informational notes. No BLOCKER.

Findings recorded by the earlier full-scope report (e.g. the missing `--all-features`
on the clippy step) remain recorded in `01-REVIEW-DISPOSITION.md` and are not
duplicated here.

## Warnings

### WR-01: CI installs latest-stable while the repo pins 1.85 — CI and local builds validate different compilers

**File:** `.github/workflows/ci.yml:12` (with 16–17; repo context `rust-toolchain.toml:2`, `Cargo.toml:5`)
**Issue:** The musl job and the check matrix install the newest stable Rust via
`dtolnay/rust-toolchain@stable`, while the repository itself pins
`channel = "1.85"` in `rust-toolchain.toml` (and `rust-version = "1.85"` in
`Cargo.toml`). The dtolnay action installs the requested toolchain, makes it the
active one, and exports `RUSTUP_TOOLCHAIN` for subsequent steps; rustup resolves that
environment variable with higher precedence than the repo's `rust-toolchain.toml`
directory override — so CI does not run the pinned 1.85 toolchain, it runs whatever
`stable` is on the runner that day. Consequences: (a) CI and local builds validate
different compilers, so green CI is not evidence that the pinned 1.85 toolchain builds
clean; (b) `cargo clippy --all-targets -- -D warnings` (line 17) and
`cargo fmt --all -- --check` (line 16) are gates on a moving target — each new stable
release can add lints or formatting differences and flip CI red with zero code
changes, and past commits' CI results become non-reproducible. This very delta already
demonstrated that drift class: newer rustc's static-PIE musl output broke the old
`file` gate without any code change. (The earlier full-scope report recorded the
`@stable` shape as plan-locked; the divergence from the repo's own
`rust-toolchain.toml` pin remains a live robustness risk either way.)
**Fix suggestion:** Make CI and local development use one toolchain, whichever side
gives: either pin CI to the repo channel, e.g. keep the action but add
`with: toolchain: "1.85"` (single source of truth = `rust-toolchain.toml`, MSRV 1.85),
or drop the repo-level pin and deliberately adopt latest-stable everywhere. Record the
decision in one place.

### WR-02: Actions referenced by mutable refs, not commit SHAs

**File:** `.github/workflows/ci.yml:11,12,15`
**Issue:** All three actions are pinned to mutable refs: `actions/checkout@v4` and
`Swatinem/rust-cache@v2` are tags upstream may move (or a compromised account may
replace), and `dtolnay/rust-toolchain@stable` is a branch updated on every stable Rust
release — doubly mutable (the action code and its default toolchain both change). A
supply-chain compromise or an accidentally broken upstream release would execute code
in this repo's CI context. Mitigating factors here: the workflow exposes no secrets,
no publish surface, and no untrusted input reaches any run step, so the blast radius
is limited to CI misbehavior — hence WARNING, not BLOCKER.
**Fix suggestion:** Pin each action to its immutable commit SHA with a version
comment (e.g. `actions/checkout@<full-sha> # v4.x.y`), and rotate the SHAs
deliberately (dependabot or a scheduled bump). Additionally, pin the toolchain
channel as described in WR-01.

### WR-03: Redundant `rustup target add` duplicates the action's `targets` input

**File:** `.github/workflows/ci.yml:26` (interacting with line 25)
**Issue:** The dtolnay action's `with: targets: x86_64-unknown-linux-musl` (line 25)
already installs that target on the toolchain it just installed. Line 26 repeats the
install as a bare `rustup target add`, which resolves against the *active* toolchain
— on today's configuration an idempotent no-op that burns run time and misleads
maintainers into thinking the target is only installed there. It is also a latent
hazard: if toolchain activation ever changes (e.g. someone aligns CI with
WR-01), this step silently applies to a different toolchain than the one `cargo build`
will use.
**Fix suggestion:** Delete line 26; keep `targets: x86_64-unknown-linux-musl` on the
action step as the single install point.

## Info

### IN-01: Static-link gate verified correct — but coupled to `file` output wording

**File:** `.github/workflows/ci.yml:29`
**Issue:** Checked in both directions. The gate fails correctly when staticness is
absent (`file` reports dynamic binaries as "dynamically linked, interpreter …", which
matches neither alternative), and with the default `bash -e -o pipefail` shell the
pipeline also fails if `file` itself errors (e.g. binary renamed). The delta's added
`static-pie linked` alternative covers rustc's current static-PIE musl output while
the original `statically linked` covers older `file` versions. Residual, non-blocking
brittleness: the assertion depends on human-readable `file` wording, which can drift
across runner-image rolls — which is exactly the drift this delta had to absorb.
**Fix suggestion (optional hardening):** Assert the absence of a program interpreter
instead of the presence of wording, e.g. `readelf -l target/.../release/pullpipe |
grep -q INTERP && { echo 'binary is dynamic'; exit 1; }` (optionally complemented by
`ldd` reporting "not a dynamic executable"), and/or pin the job to a named Ubuntu
image version.

### IN-02: `eol=lf` interplay verified correct on all three runners — forward caveats for future files

**File:** `.gitattributes:1`
**Issue:** `* text=auto eol=lf` is the right fix and is REQUIRED for CI stability
given `rustfmt.toml newline_style = "Unix"`: without it, checkout on `windows-latest`
restores CRLF and `cargo fmt --all -- --check` (ci.yml:16) fails on every file.
Verified via `git ls-files --eol`: no blob in the index carries CRLF (`i/none`
appears only for two files that simply lack a final newline), and the tracked tree
contains no binary assets, so nothing in the current repo is corrupted by the
normalization. Two forward caveats: (a) any future asset Git misdetects as text
(NUL-free first kilobytes, low CR ratio, e.g. some images/fonts) would be
LF-normalized on checkout — add explicit `binary` attributes when assets appear;
(b) future Windows batch scripts (`.bat`/`.cmd`) would be forced to LF, which
cmd.exe parses defectively (label/goto edge cases) — give those an `eol=crlf`
exception.
**Fix suggestion:** None required now; add per-suffix attributes as the repo grows.

### IN-03: `musl-tools` install is anticipatory, not load-bearing (pure-Rust tree)

**File:** `.github/workflows/ci.yml:27`
**Issue:** The pinned dependency tree (`Cargo.toml`/`Cargo.lock`) is 100% pure Rust,
and rustc links musl targets self-contained (no external `musl-gcc` needed) on the
versions this pipeline runs. The `sudo apt-get update && apt-get install -y
musl-tools` step (~20–30 s per run) only becomes necessary if a C-backed crate
(ring/openssl/zstd) enters the dependency graph.
**Fix suggestion:** Either drop the step now and re-add it with the first C-backed
dependency, or keep it and add a one-line comment stating it is forward-reservation
for C crates — the current bare step makes it look load-bearing when it is not.