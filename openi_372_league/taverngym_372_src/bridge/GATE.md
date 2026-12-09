# Fork quality gate (devbox)

One command: `powershell -ExecutionPolicy Bypass -File D:\user\projects\taverngym-fork\bridge\checks.ps1`
(`-NoFuzz` / `-NoGate` skip the slow parts). Every step must exit 0.

| Step | Command (directory) | Why |
|---|---|---|
| fmt | `cargo fmt --all --check` (repo root, and `bridge\`) | |
| clippy, lib form | `cargo clippy -p taverngym -- -D warnings` (`crates\taverngym`) | Catches lib lints the release all-targets run in the bridge workspace did not report (card BJ, integration 676eab1: `manual_is_multiple_of`, `collapsible_if`). Run it from the repo's own workspace, not `bridge\`. |
| clippy, all-targets form | `cargo clippy --release -p taverngym --all-targets -- -D warnings` (`crates\taverngym`) | Upstream CI form (docs/ARCHITECTURE.md), covers tests and examples. |
| clippy, bridge | `cargo clippy --release --all-targets -- -D warnings` (`bridge\`) | |
| test | `cargo test --release -p taverngym --no-fail-fast -- --test-threads=8` | |
| fuzz | `cargo run --release -p taverngym --example fuzz -- 2000` | 6 configs x 2000 games, 0 panics, 0 problems (structural + rule-level invariants, Hero Power use step check). |
| bridge gate | `bridge\gate.ps1` (default dataset `309_h9`; `--dataset 166_h9` for the first batch) | Brier vs card P real combats <= baseline + 0.005, both-runnable count, two runs byte-identical; details in `bridge\gate.py`. |

All commands run offline (`--offline`), toolchain `stable-x86_64-pc-windows-gnu` (rustc 1.99.1), `-j 8`.
