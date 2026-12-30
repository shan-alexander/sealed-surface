# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed
- `Surface::metrics` measures columns through the lens without copying the grid
  first. Same result, no per-cell allocation.

### Fixed
- Timeseries and scatter axes keep their scale for very small spans and very
  large flat values. A series spanning less than `1e-9`, such as `1e-10` to
  `5e-10`, was treated as flat and drawn as a straight line on a `0` to `1.2`
  axis; the flat test is now relative to the values' size (never looser than
  before), and the nice-tick step is no longer floored at `1e-9`. A flat series
  below `1e-9` was also put on a `0` to `1.2` axis. A flat series at about
  `2e15` or more had its axis extended by `1`, which is below the tick step or
  does nothing at that size, so it showed one repeated tick; the axis now
  extends by the value's own size. Ordinary axes are unchanged.
- Treemap hits point at the right row when a leaf has no visible area
  (zero, negative, non-finite, or too small to paint). `Hit::row_index` and
  `Hit::row` used to skip such leaves while `Frame::viewed` kept them, so every
  later leaf reported an earlier leaf's row.
- Chart / treemap numbers smaller than `0.005` in magnitude no longer collapse to
  `0`. `fmt_num` (axis ticks, sample and leaf tooltips, treemap leaf labels,
  copyable series / treemap TSV, `Frame::viewed`) keeps enough fraction digits
  for a nonzero value to stay nonzero, and uses scientific notation below
  `1e-6`. Values that already survived 2-decimal rounding are formatted exactly
  as before. Trailing-zero trimming now only touches the appended number.
- Axis tick labels take their precision from the tick step, so a narrow axis reads
  `1.102, 1.104, 1.106` instead of repeating `1.1`. The tick at zero is always
  `0`; rounding error could paint it as `-5.551115123125783e-17`.
- Timeseries and scatter widen the Y label gutter when a label needs it. Labels
  longer than about eight characters, such as `1500000000`, used to run into the
  plot. The gutter stops at half the frame. Charts with shorter labels are drawn
  as before.
- Copyable TSV quotes fields containing tabs, line breaks or double quotes, so each
  value stays in its own cell.
- Timeseries and scatter draw NaN and infinite samples as gaps instead of as
  readings at the top of the plot.

### Changed
- Table column measurement no longer formats every cell, so renders without host
  column widths are faster on large grids. Widths are unchanged.

### Added
- Embedded 5×7 font now covers all 128 Latin Extended-A characters (`U+0100..=U+017F`: Polish, Czech, Slovak, Hungarian, Turkish, Romanian, Baltic, Croatian, Esperanto, and more) in a dense static lookup table instead of painting missing-glyph boxes.
- `cargo bench --bench table`.

## [0.4.0] - 2026-09-08

Scatter and squarified treemap on the **same painter**. Still not DRM / not OCR-proof.

### Added
- **Scatter:** `Surface::render_scatter` / `SeriesLayout::render_scatter`. Same `Series` samples as timeseries; unconnected markers, axes, crosshair, PNG tooltips. Hits stay `{series, point}` (`HitKind::Sample`).
- **Treemap:** `TreeNode` / `TreeLayout` / `TreeId`. Squarified layout (Bruls / van Wijk). Leaf area is mass; labels are glyphs. `HitKind::Node`. Trial lens keeps two leaves (DFS) and reflows.
- Examples: `scatter`, `treemap`. Gallery cards `sc-*` / `tm-*`.

### Changed
- `SeriesLayout::render_scatter` no longer returns `UnsupportedLayout`.

[0.4.0]: https://github.com/shan-alexander/sealed-surface/releases/tag/v0.4.0

## [0.3.1] - 2026-09-08

### Changed
- **Default type scale is compact** (5×7, row 18). 2× is `TypeScale::Large`; 3× is `TypeScale::XLarge`.
- `TypeScale::Comfortable` is removed (it was a bad name — 2× is not easier to read).
- `TypeScale::large()` is **2×** (in 0.3.0 it was 3×; that is now `xlarge()`). Breaking if you used the 0.3.0 git tag.
- Gallery hover is live: `GET /i/{id}/tip.png?x=&y=` returns tooltip PNG (204 if no hit). PNGs display at native size (no CSS stretch).

[0.3.1]: https://github.com/shan-alexander/sealed-surface/releases/tag/v0.3.1

## [0.3.0] - 2026-09-07

Configurable look. Default is **comfortable** (2× glyphs, higher contrast, AA
charts). `TypeScale::compact()` restores 0.2.0 table metrics.

### Added
- `Appearance` / `TypeScale` / `ChartStyle` / `MarkerStyle`. `Surface::set_appearance`.
- `Theme::dark` (default, stronger contrast), `Theme::light`, `Theme::high_contrast`.
- Integer glyph scale (1× / 2× / 3× of the crate-owned 5×7 atlas).
- Xiaolin Wu AA strokes, 2px default, area fill, 1–2–5 nice ticks, plot well, 4-color series palette.
- `examples/gallery.rs` — std HTTP gallery on `127.0.0.1:3939`.

### Changed
- Default `Surface` appearance is no longer 0.2 compact pixels. Use `Appearance::compact()` for the old metrics.

[0.3.0]: https://github.com/shan-alexander/sealed-surface/releases/tag/v0.3.0

## [0.2.0] - 2026-09-07

Timeseries on the same painter. Scroll/resize helpers for hosts. Still not DRM / not OCR-proof.

### Added
- **Timeseries:** `Series`, `SeriesLayout::try_new` / `render`, `Surface::render_series`. Glyph axis ticks, polylines, LWC-style crosshair, PNG tooltips. Hits are `{series, point}` ids (`HitKind::Sample` / `TickX` / `TickY`). Scatter stays `UnsupportedLayout`.
- `LicenseLens::apply_series`: point index is a “row”; unlicensed samples are dropped (no hidden y).