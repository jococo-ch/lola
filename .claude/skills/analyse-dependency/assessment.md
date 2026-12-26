# Assessing one dependency update

Read by `SKILL.md` for every update, whatever its source. Mark every claim
**read** (taken from a changelog, an advisory, the code or a log),
**measured** (from a command run here) or **inferred**. Where a question
cannot be answered from what is reachable, say so; a guess is not an
assessment.

## What we expose

lola is a CLI run locally by the treasurer once a month. It reads the
Banana accounting export (`konten_<yyyymm>_….xls`, Excel 2003 XML parsed
with `quick-xml` in `src/close/close_xml.rs`) and a budget configuration in
TOML (`toml`, `serde`), builds the year-to-date figures with `polars`, writes
the report xlsx with `rust_xlsxwriter`, and starts `soffice` to export it to
PDF (`src/pdf.rs`). It opens no network connection and runs no server. A
CVE matters if it is reachable from parsing those inputs (XML, TOML), from
writing the xlsx, from the CLI arguments (`clap`) or from starting
`soffice`. Code that is linked but never called (e.g. parts of `polars` we
do not enable) is "not affected" only with the evidence that no enabled
feature or call of ours reaches it.

The worst outcome of a bump is not a crash but a wrong number in the
report for the management and the board that nobody notices.

## What to establish

1. **Where it lands.** Shipped binary, build only (proc macros, build
   scripts) or test only (`[dev-dependencies]`: `pretty_assertions`,
   `rstest`, `calamine`, `zip`). For a crate `cargo tree -e normal -i
   <name>`. For an action: `verify.yml`, which only checks.
2. **Changelog.** Read the release notes between the two versions: the PR
   body first, then the release pages or `CHANGELOG.md` it links. Every
   release in between, not only the newest.
3. **Fixed CVEs.** List every advisory the new version fixes, from the
   changelog and from `api.osv.dev` for both versions.
4. **Per CVE, are we affected.** Name the vulnerable function, feature or
   configuration, and search our code for its use, including the Cargo
   features `Cargo.toml` enables and those the tree enables for us
   (`cargo tree -e features -i <name>`). Weigh it against "What we expose".
   Affected, not affected, or cannot tell, with the evidence.
5. **Fixed bugs that concern us.** For each fix, search `src/`,
   `Cargo.toml`, `README.md` and `git log` for the dependency's name and the
   symptom. Two outcomes matter: a workaround here the fix makes obsolete,
   and a bug we are exposed to without having noticed. A workaround that can
   go is a proposal, not a commit.
6. **New features.** Does one replace something we built ourselves (e.g.
   the XML journal parser in `close_xml.rs`, the formula writing in
   `report.rs`/`xlsx.rs`), or make possible something that was not easy
   before? Name the code it concerns.
7. **Incompatibilities.** Read the `Cargo.lock` diff for anything moving
   beside the bump. Check the couplings `SKILL.md` names, above all the
   crate's `rust-version` against `rust-toolchain.toml`. For
   `polars`, `quick-xml`, `rust_xlsxwriter` and `chrono` look for changes in
   behaviour, not only in API: rounding and float formatting, null handling,
   date parsing, XML escaping and whitespace, cell types and number formats
   written to xlsx, formulas and their cached results. They decide the
   figures and the file format. Below 1.0 a minor is a major.
8. **Regression risk.** The kind of update (patch, minor, major), how much
   of our code relies on the dependency, and whether a test exercises that
   path. The tests compare figures, read the written xlsx back with
   `calamine` (`assert_formula` in `report.rs`), and build the report from
   the files in `samples/` (`report_from_files` in `close.rs`); the PDF
   export is covered only where `soffice` is installed.
   Name where a comparison run on real data would be the only evidence, and
   propose it (`SKILL.md` → Stop and ask before).
9. **Supply chain**, as far as it can be judged: age of the release
   (`.github/dependabot.yml` sets no `cooldown`, so a release can be hours
   old), yanked versions, owners or publisher that changed
   (`crates.io/api/v1/crates/<name>/owners` and the version's
   `published_by`), new transitive crates in the lock diff, a new `build.rs`
   or proc macro. For an action, whether the tag in the trailing comment
   points at the pinned SHA
   (`curl -sS https://api.github.com/repos/<owner>/<repo>/commits/<tag>`),
   and whether it gets more than `contents: read`. Say plainly where the
   signal is weak.
10. **What CI needs.** An adaptation of `src/` to a changed API, or a
    toolchain bump (not made here). Read the PR's CI run before deciding.
11. **Recommendation.** Merge, merge after the commit made here, hold, or
    close, with the reason.

For a security alert without a PR, points 2 and 6 fall away. Ask instead
whether `cargo update -p <name>` within the current requirement already
brings the fix, or whether a direct dependency has to move first
(`cargo tree -i <name>` shows which).

## The batch: rollout

After the last update of a request, one recommendation for the whole set,
merged or not: what reaches the treasurer, how, how soon, and how sure that
is.

1. **What reaches the binary**, measured where free: a crate
   `cargo tree -e normal -i <name>` reaches. Dev-dependencies and actions
   ship nothing.
2. **How it ships.** lola has no release pipeline: no tags, no release
   workflow, no published binary. A merge to `main` changes the source only;
   the treasurer gets it when the binary they run is rebuilt from `main`
   (e.g. `cargo install --path .`). Which build the treasurer runs is not
   visible here. Steps are named, never run.
3. **How soon.** Rebuild now only for a fixed advisory that point 4 found
   affecting us, or a fixed bug in the figures; otherwise before the next
   monthly closing, or whenever the binary is rebuilt anyway.
4. **Confidence**, high, medium or low, resting on the read, measured and
   inferred marks of the statements it uses, and what would raise it (a
   comparison run of old and new binary on a copy of last month's export,
   if the developer agrees).

## Laying out the reports

Several reports in one answer must not run into each other. In the chat:

1. Before each report, one rendered heading line outside any fence:
   `### <n>/<total> · <dependency> <old> → <new>`, and for the batch
   `### Rollout`.
2. Then the report as raw markdown in its own fenced block with **four**
   backticks and the info string `markdown`, so nothing in it closes the
   fence and the developer can copy it verbatim into the PR. The chat renders
   bare markdown, and rendered text loses its formatting when copied.
3. After each block, a line with only `---` (a rendered rule), except after
   the last.
4. No other text between the heading and its block. Remarks that do not
   belong in the PR go after the rule, never inside a block.

For several updates in one PR or alert group, one block per dependency.
The templates below are shown with four-backtick fences, exactly as they are
to be emitted.

## Report template

````markdown
## Assessment: <dependency> <old> → <new>

### Recommendation

<merge / merge after fix commit / hold / close>: <one sentence>

### Lands in

<shipped binary / build / test / CI workflow>

### Changelog

<link>; <what changed, in two or three lines>

### CVEs fixed

<id: affected / not affected / cannot tell, and why> or none

### Bugs fixed that concern us

<bug: workaround to remove / exposure> or none

### Features of use

<feature: what it replaces or enables> or none

### Incompatibilities

<what> or none found

### Regression risk

<low / medium / high>: <why>

### Supply chain

<signals, and how weak they are>

### CI

<state of the PR's run, and of just verify here; commit made on the branch, if any>

### Not verified

<what this assessment could not check>
````

## Rollout template

````markdown
## Rollout: <the updates of this batch>

### Recommendation

<rebuild now / before the next closing / nothing to roll out>: <one sentence>

### What ships

| Update | In the binary | Evidence |
|---|---|---|
| <dependency> <old> → <new> | <yes / no> | <measured / read / inferred: how> |

### Why

<the urgency, and what else on main the next rebuild would carry>

### Confidence

<high / medium / low>: <what it rests on, and what would raise it>
````
