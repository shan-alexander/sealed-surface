# Contributing

This crate signs a **leak-surface contract**, not a pretty-printer.

1. Do not add crates.io dependencies without an explicit `ROADMAP.md` / ADR note.
2. Do not emit SVG documents, HTML tables, or tooltip JSON of cell values in `Sealed` mode.
3. `CellValue::Redacted` must not carry a hidden scalar.
4. Contract tests in `tests/seal_contract.rs` are load-bearing. If a grep for `"49.00"` starts passing in sealed `audit_text()`, you opened a leak. `tests/lens_isolation.rs` covers what a grep cannot see: data the lens hides must not change any byte of a `Frame`, so measure and scale only from the viewed data.
5. Library code: no `unwrap` / `expect`. Tests may.
6. `cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test`

Timeseries, scatter, and treemap live on **this** painter. Do not wrap Plotly / ECharts / lightweight-charts.
