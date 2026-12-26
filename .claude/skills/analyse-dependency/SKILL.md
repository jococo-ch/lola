---
name: analyse-dependency
description: Assesses and lands dependency updates in the lola repo - open Dependabot pull requests and Dependabot security alerts - across the Cargo crates of the CLI and the GitHub Actions of verify.yml. Reads changelogs, checks fixed CVEs and bugs against our code, commits what a Dependabot branch needs to pass CI, and reports one assessment per update for the pull request and one rollout recommendation per batch.
disable-model-invocation: true
argument-hint: [nothing for open Dependabot PRs, a PR number, or alerts followed by pasted alerts]
allowed-tools: Read Grep Glob WebFetch Bash(git:*) Bash(gh:*) Bash(just:*) Bash(cargo:*) Bash(curl:*) Bash(mktemp:*)
---

Task: $ARGUMENTS

This skill belongs to the lola repo. It started as a copy of the lola-sumup
repo's skill of the same name but is maintained separately; do not sync it
back from there. It is an index and a procedure. lola has no `CLAUDE.md`;
the working rules this skill relies on are stated here, under "Rules of this
repo". What to assess per update is in [assessment.md](assessment.md).

## Two entry points

| `$ARGUMENTS` | Source | Commits |
|---|---|---|
| empty, or a PR number | open Dependabot pull requests | on the PR's `dependabot/*` branch, if CI needs it |
| `alerts` and pasted alerts | Dependabot security alerts on GitHub | none; the fix is a proposal |

One update per assessment. A grouped PR (`all-actions`) is assessed per
dependency it moves, with one CI section for the PR.

## Where each ecosystem is pinned

| Ecosystem | Manifest | Lock or pin | Held by | Updated by |
|---|---|---|---|---|
| Cargo | `Cargo.toml` | `Cargo.lock` | nothing: CI builds without `--locked` | Dependabot, weekly |
| Rust toolchain | `rust-toolchain.toml` | the exact `channel` | rustup, locally and in `verify.yml` | by hand (`chore(deps): Bump rust-toolchain to ...`) |
| GitHub Actions | `.github/workflows/verify.yml` | the commit SHA after `@`, with the version as comment | review only | Dependabot, weekly, group `all-actions` |
| just in CI | `verify.yml`, step "install just" | not pinned: Homebrew's current `just` | nothing | itself |

Couplings:

- A crate whose `rust-version` exceeds the `channel` in
  `rust-toolchain.toml` fails CI. Raising the toolchain is a change of its
  own (stop and ask).
- `calamine` and `zip` (dev-dependencies) read back the xlsx that
  `rust_xlsxwriter` writes, in the tests of `src/xlsx.rs`. A writer bump is
  checked by them; a reader bump changes what the tests can see.
- `Swatinem/rust-cache`'s `prefix-key` in `verify.yml` is a cache key, not
  a version; a major bump of the action may need it changed to drop stale
  caches.

## Rules of this repo

- **`workdir/` and every `*.xls`, `*.xlsx` and `*.pdf` outside `samples/`
  hold the association's real accounts.** They are gitignored on purpose.
  Never commit them, never quote from them in a commit message, PR or any
  external service. Tests use synthetic data from `src/test_fixtures.rs` and
  the files in `samples/`.
- **Secrets live only in GitHub** (`SECRETS.adoc`; at present there are
  none). Never put a token into a file, a command line or a log.
- **A test's input is never adjusted to make a bump pass.** A red test is a
  finding.
- **Conventional Commits.** The PR title is checked (`.github/semantic.yml`,
  `titleOnly`); PRs land squashed, their commits on `main` end in `(#n)`.
  Dependabot titles its PRs `build(deps): ...`.
- **Never push, merge or open a PR** unless the developer asks for it in
  this session.

## Dependabot pull requests

1. Fetch the branches and `main` over HTTPS; `origin` is an SSH remote the
   sandbox cannot reach:
   `git fetch https://github.com/jococo-ch/lola.git '+refs/heads/dependabot/*:refs/remotes/origin/dependabot/*' '+refs/heads/main:refs/remotes/origin/main'`
2. List them: `gh pr list --repo jococo-ch/lola --state open`, keeping the
   heads that start with `dependabot/`.
3. Per PR, read:
   - the body, which carries release notes, changelog and commits:
     `gh pr view <n> --repo jococo-ch/lola --json title,body`;
   - CI, the `verify.yml` run:
     `gh run list --repo jococo-ch/lola --branch <head>`, and for a failure
     `gh run view <id> --repo jococo-ch/lola --log-failed`. Read why a run
     failed before calling it the code's fault: the Homebrew install of
     `just` changes under us too. The
     SonarCloud quality gate in the README is not a workflow here; it does
     not show in the run list;
   - the diff: `git diff origin/main...origin/<head>`.
4. Check out the head and merge `origin/main` as it stands:
   `git checkout -b <head> origin/<head> && git merge origin/main`.
   Dependabot branched off an older `main`, and every local check runs on
   this merge. A conflict is a finding; abort the merge and report.
5. Assess it along [assessment.md](assessment.md).
6. If the branch needs a commit to pass CI, make it (next section).
7. Report per [assessment.md](assessment.md)'s template.
8. After the last PR, the rollout recommendation for the whole batch, per
   [assessment.md](assessment.md)'s "The batch: rollout".

`gh` answering `401 Bad credentials` means the sandbox has no usable GitHub
token. Public reads (PRs, runs, releases) work unauthenticated through
`curl -s https://api.github.com/repos/jococo-ch/lola/...`, at a low rate
limit, if the repository is public; the security alerts do not. If neither
works, do not work around it: ask the developer to run `git fetch origin` on
the host (in direct mode the `.git` is shared, so the refs appear here) and
to paste the PR body and the CI result, or to run on the host
`sbx secret set github --sandbox <$SANDBOX_NAME> -t "$(gh auth token)"`.
Note in "Not verified" what could not be read.

## Committing on a Dependabot branch

- Only on the local branch of the PR's own head from step 4. Never on
  `main` or any other branch.
- Only the merge of `origin/main` and what CI needs for this bump: adapting
  `src/` to an API the bump changed. An adaptation keeps every existing test
  and its input unchanged; a test that has to change to pass is a finding,
  stop and report.
- Read `git diff` before committing. A `Cargo.lock` change for crates the
  bump did not move is a finding; stop and report.
- Message: `fix(deps): <what> for <dependency> <version>`, ending with the
  attribution line the session prescribes.
- Never push; the developer does. Say in the report that Dependabot no
  longer rebases a branch someone else has committed to.

## Checks

Free, always, on the merged branch: `just verify` (fmt, clippy, test, as
`verify.yml` runs it) and `cargo build --locked`, which shows whether
`Cargo.lock` is consistent with `Cargo.toml`. Then `cargo tree -d` for
duplicate versions. The first build compiles polars and takes minutes; use
long timeouts.

If `rustc` reports `can't find crate for ...`, `target/` holds stale
artefacts; re-run, then `just clean`.

The PDF export calls `soffice`; where it is not installed, the code warns
and keeps the xlsx. A test result that depends on it is not verified here.

## Network and downloads

- Read-only, and only facts about third-party code: changelogs, advisories,
  release metadata, published crates. Never send repository content, and
  never data from `workdir/`.
- Reachable: `github.com`, `api.github.com`, `index.crates.io`,
  `static.crates.io`, `api.osv.dev` (its records carry the RustSec ids), and
  `crates.io/api/v1/...` with a generic `User-Agent` header (without one it
  answers 403). `docs.rs` and `rustsec.org` may need approval; the RustSec
  advisories are readable on `github.com/rustsec/advisory-db` instead. A
  blocked host: report host, port and the 403 body's message; do not work
  around it.
- A downloaded crate goes into its own new directory from `mktemp -d`,
  outside the repository. Inspect it (`tar tzf`, reading sources); never run
  or build it. A crate in `Cargo.lock` is already under
  `~/.cargo/registry/src/` after a build.

## Stop and ask before

- Any change beyond the PR's own: a toolchain bump, a new feature flag, a refactoring the bump invites,
  a workflow change.
- Running the binary on real data from `workdir/` to compare outputs of old
  and new version. If agreed: on copies in a fresh `mktemp -d` directory,
  never inside the checkout, reporting totals and results, never rows.
- A commit that is not on a `dependabot/*` branch.
- Changing a PR's title.

## Never

- Push, merge, or open a PR.
- Put a secret, key or token into any file or command line.
- Change a test's input, a tolerance or an expected formula to make a bump
  pass. A red test is a finding.
- Replace an action's commit SHA with a tag.

## Advisories

There is no advisory check in CI (no `cargo audit`, no `cargo deny`), and
neither tool is installed here. The sources are:

- Dependabot security alerts:
  `gh api repos/jococo-ch/lola/dependabot/alerts` (needs the token), or
  pasted by the developer; their fixes arrive as security update PRs.
- `api.osv.dev` per crate and version, for the whole `Cargo.lock`:
  `POST https://api.osv.dev/v1/querybatch` with the lock's name/version
  pairs; ecosystem `GitHub Actions` for the actions. An empty answer means
  "none recorded", not "none exist".
