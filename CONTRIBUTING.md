# Contributing to PinyinTab

Thank you for improving PinyinTab. Small, reproducible changes with regression tests are preferred.

## Development setup

Rust 1.66 or newer, Bash, and Zsh are required for the full local test suite.

```bash
cargo test --locked
cargo build --release --locked
PINYINTAB_BINARY="$PWD/target/release/ptab" ./scripts/test-completion.sh
PINYINTAB_BINARY="$PWD/target/release/ptab" ./scripts/test-macos.zsh
./scripts/test-install.sh
python3 scripts/test-help.py bash
python3 scripts/test-help.py zsh
```

Help changes must preserve stdout/stderr and exit-status conventions, keep Bash
and Zsh text identical to the binary reference, and leave completion state unchanged.
Translations and advanced-protocol documentation live in `src/help/`.

Linux compatibility changes must also build the Release archive and run `scripts/test-release-archive.sh` in every distribution being claimed as supported. CI currently performs this check on Ubuntu 22.04, Ubuntu 24.04, and CentOS Stream 9.

Run formatting and lints before a pull request:

```bash
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
```

CI also generates an LCOV report and enforces at least 70% Rust line coverage.
To reproduce that check locally, install `cargo-llvm-cov` and run:

```bash
cargo llvm-cov --locked --all-targets \
  --lcov --output-path lcov.info \
  --fail-under-lines 70
```

## Completion changes

Every completion change should include a test containing:

- the real filename or directory;
- exactly what the user typed;
- the candidate list expected after Tab;
- the shell and command context;
- a negative assertion when the bug involved an unwanted candidate.

Do not silently rename real files, execute a candidate, or make completion depend on a network service.

## Pull requests

Keep a pull request focused. Explain compatibility effects, update user-facing documentation, and add an entry under `Unreleased` in `CHANGELOG.md` for visible behavior changes.

## Versioning and archives

Maintenance releases increment the patch version: `0.6.2`, `0.6.3`, and so on.
Minor versions are reserved for a larger feature or interface milestone.
Published tags and assets are not reused or overwritten.

Before tagging a release, add a section to [the release notes](docs/RELEASE_NOTES.md)
using the exact heading `## PinyinTab vX.Y.Z`. Write short Chinese bullets about
user-visible changes and any upgrade steps. Omit author mentions and PR lists.
The workflow publishes that section or links to the tagged changelog if it is missing.

Historical source imports retain their original version and program name.
Record the archive source, file hashes, import date and verification scope;
do not present an import date as the original publication date. Keep historical
imports on an archive branch and version tags rather than adding backfilled
entries to the current release list.

By contributing, you agree that your contribution is licensed under the project's MIT License.
