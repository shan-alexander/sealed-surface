# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed
- `LicenseLens::apply` with `allowed_columns` decides which columns are allowed
  once per grid instead of searching the list for every cell. Same output.
- `Surface::metrics` measures columns through the lens without copying the grid
  first. Same result, no per-cell allocation.
- Faster PNG encoding and pixmap initialization: chunked Adler-32, compile-time
  DEFLATE code tables, 8-byte match scanning, periodic hash-skipping, and
  allocation-free chunk CRCs. Output PNG bytes are bit-for-bit identical.

### Fixed
- Table grid lines no longer overflow when host column widths add up to more
  than `u32::MAX`. Rendering panicked in debug builds, and release builds
  wrapped the sum, so horizontal grid lines stopped early or disappeared.
  The sum now saturates, as it already does for `Frame::content_width`.
- Chart / treemap numbers of magnitude `1e16` and above are written in
  scientific notation, such as `4e29`. Two-decimal formatting writes the exact
  decimal expansion, so `4e29` was labelled `399999999999999965732603428864`,
  and labels at `1e120` ran past a hundred digits and crowded the plot. This
  covers axis tick labels, sample and leaf tooltips, treemap leaf labels,
  copyable series / treemap TSV and `Frame::viewed`. Tick labels on one axis
  share one style. Values below `1e16` are formatted as before. Collapsed ticks
  (all equal, so the step is zero) on a scientific axis no longer panic with
  "Formatting argument out of range"; the tick is written on its own.
- Timeseries and scatter axes keep their scale for very small spans and very
  large flat values. A series spanning less than `1e-9`, such as `1e-10` to
  `5e-10`, was treated as flat and drawn as a straight line on a `0` to `1.2`
  axis; the flat test is now relative to the values' size (never looser than
  before), and the nice-tick step is no longer floored at `1e-9`. A flat series
  below `1e-9` was also put on a `0` to `1.2` axis. A flat series at about
  `2e15` or more had its axis extended by `1`, which is below the tick step or
  does nothing at that size, so it showed one repeated tick; the axis now
  extends by the value's own size. Ordinary axes are unchanged.
- Timeseries and scatter axes work up to `f64::MAX`. A range wider than
  `f64::MAX`, such as `-1e308` to `1e308`, overflowed to infinity, so every
  sample but the top one was drawn at the bottom (or all at the top with nice
  ticks) and ticks came out infinite. Ticks between `0` and `f64::MAX` also
  overflowed. A flat series at `f64::MAX` or `1e308` could not extend its axis
  upwards and kept a collapsed axis; it now extends downwards and sits on the
  top edge (the bottom edge for `-f64::MAX`). Ordinary axes and the committed
  example renders are unchanged.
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
- **Host helpers:** `Viewport::scroll_by`, `Pointer::new`, `TableMetrics::resize_column` / `with_resized_column`.
- Examples: `scroll_resize`, `timeseries` write PNGs to `examples/renders/`.
- Contract tests: sealed series greps omit `12.37` / `49.37` / `88.12`; copyable TSV contains them.

### Changed
- `SeriesLayout::render` now takes `(&Surface, &FrameRequest)` and paints a timeseries (breaking vs 0.1.0 stub).

[0.2.0]: https://github.com/shan-alexander/sealed-surface/releases/tag/v0.2.0

## [0.1.0] - 2026-09-06

Table-first sealed surface. Glyph-rasterized grids as PNG so cell values are
not DOM text, clipboard TSV, or tooltip JSON. Not DRM; not OCR-proof. Charts
are reserved (`SeriesLayout` → `UnsupportedLayout`).

### Added
- `Surface::render` / `Surface::metrics`: lens → visible window → pixmap → DEFLATE PNG.
- `SurfaceMode::{Sealed, Copyable}` on one painter. Sealed `HostProjection` is empty of cell Unicode; copyable TSV is the **visible window** only.
- `LicenseLens` / `AccessTier`: unlicensed cells become `CellValue::Redacted` **before** paint (no hidden scalar). `apply` clones only licensed cells.
- Virtualized table: sticky header, `Viewport.origin_*` scroll, `MAX_PIXMAP_AXIS` cap, remaining-content clamp.
- `TableMetrics` + `Viewport::window` / `scrolled` / `clamp_to` for host scrollbars.
- `FrameRequest` chain helpers (`pointer`, `caption`, `column_widths`).
- Hit map of **visible** cells only; hits are `{row, col}` ids, never values.
- Tooltip PNG (same font). In-crate zlib/DEFLATE (LZ77 + fixed Huffman); zero crates.io dependencies.
- Contract tests (`tests/seal_contract.rs`) and virtualization tests (`tests/virtualize.rs`).
- Examples: `paint_grid`, `host_contract`.

### Threat model (signed)
- A. DOM scrape — sealed host dump contains no fixture values.
- B. Copy / Excel extensions — no TSV unless `Copyable`.
- C. Tooltip / hit JSON — PNG + opaque hits.

Not signed: OCR, screenshots, WASM memory dumps, a determined camera.

[Unreleased]: https://github.com/shan-alexander/sealed-surface/compare/v0.4.0...HEAD
[0.1.0]: https://github.com/shan-alexander/sealed-surface/releases/tag/v0.1.0
