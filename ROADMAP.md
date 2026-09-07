# sealed-surface — publish roadmap

**Status:** unpublished workspace member (`0.1.0` in `Cargo.toml` is the *target* 0.1, not a crates.io release).  
**Decision:** we **will** publish this crate. We will **not** publish the v0 scaffold as the flagship.  
**Companion ADR:** [`docs/feats_and_lessons/adr_sealed_surface.md`](../docs/feats_and_lessons/adr_sealed_surface.md) (normative threat model + host contract). This file is the engineering plan.

This crate is a **public library**. Kinna types stay out of the API. Kinna is a consumer (`kinna-admin`, later `kinna-cux`), not the product.

---

## 1. Why this crate, and why crates.io is empty

The product is **not** “draw glyphs to a PNG.” That is a weekend of `fontdue` + `tiny-skia`. The product is a **typed leak surface** for analytical values:

| Layer | Obligation |
|---|---|
| A. DOM scrape | `HostProjection` in `Sealed` contains no cell values |
| B. Copy / Excel extensions | no TSV / no HTML table unless `Copyable` |
| C. Tooltip / hit JSON | tooltip is PNG; hits are `{row, col}` only |
| D. JS / WASM heap | v0/v0.1: values never leave the painter as Unicode |
| E. OCR / camera | **not signed** — honest floor |
| F. Licensed API | intended egress (not this crate) |

crates.io (2026-09) has **no** crate that combines: license lens that *drops scalars before paint*, host-projection contract tests, PNG tooltips, opaque hits, `Sealed`/`Copyable` on one painter, and a ban on SVG-as-document. Adjacent crates (glyph rasterizers, `tabled`, `plotters`, JS `table2canvas`) do one piece and leave the scrape intact.

Name `sealed-surface` is free. Keep it.

**Do not market DRM.** Kindle Cloud Reader (randomized SVG glyph IDs in the DOM) is the anti-template: paths were SSIM-matched and pages OCR’d. We tessellate offscreen and blit a bitmap. Never attach an SVG document.

---

## 2. Design principles (how we spec and implement)

Mapped from Kinna’s DoD rule and Rust architecture patterns. These are constraints on *this* crate, not slogans.

### 2.1 Data-oriented (Acton / Kelley / Flooh)

The program is a **transform**: `Grid` → lens → visible window → pixmap bytes → PNG bytes. Design the bytes the CPU sees.

| Rule | Applied here |
|---|---|
| **Where there is one, there are many** | Never layout or paint “a cell.” Layout the **visible window**. 10⁴–10⁶ row grids are the real problem. |
| **Do not memoize arithmetic** | Hit-testing is `origin + row_h * i`, not a 100k-box spatial index. Store boxes **only for visible cells** (or derive hits from column prefixes). |
| **Indexes, not pointers** | `RowId` / `ColumnId` / `SeriesId` stay `u32` newtypes. No `Box<dyn Cell>`. |
| **Booleans out of band** | `CellValue::Redacted` is a variant, not `{display, hidden: Some(49.00)}`. Membership in the viewed grid *is* the license flag. |
| **SoA / hot-cold when N is large** | v0.1 still uses AoS `Row { cells: Vec<CellValue> }` (honest for small grids). v0.1+ backlog: redaction bitset sidecar so `LicenseLens::apply` does not clone every `String` on hover. Do **not** SoA a 20-row config object (Acton P9). |
| **Encodings, not `dyn`** | `CellValue` enum in the paint loop. No trait objects per cell. Chart layouts later are another encoding on the same `DrawList`, not a JS chart behind a trait. |
| **Handles vs pointers** | Host holds a session token; the crate holds the grid. Do not hand out `&CellValue` into HTTP layers. |
| **Hardware cost** | 64-byte lines. A `CellBox` per *offscreen* cell is wasted DRAM. Pixmap is viewport-sized, capped (`MAX_PIXMAP_AXIS`). PNG stored-blocks waste bandwidth every hover. |

### 2.2 Rust architecture (idioms, not GoF soup)

| Principle | Applied here |
|---|---|
| **YAGNI / KISS** | `Surface::render(&Grid, &FrameRequest) -> Result<Frame, Error>` stays the façade. No builder framework, no visitor, no DI container. |
| **Borrowed args** | Read APIs take `&Grid`, `&str`, `&[u32]` for width overrides. Own only when storing (lens, theme, mode). |
| **Enums over stringly modes** | `SurfaceMode`, `AccessTier`, `CellValue`, `ClipboardPayload`. Invalid states are hard to represent. |
| **Newtype** | `RowId` / `ColumnId` — Kelley’s type-safety warning, free in Rust. |
| **`new` + `Default`** | `Surface::new`, `Surface::default` (sealed + public lens). |
| **`Result`, no `unwrap` in lib code** | Raster/grid failures are `Error`. Tests may unwrap. |
| **Encapsulation** | Private pixmap / deflate / font. Public: model, lens, mode, frame, hits, host. |
| **`#[non_exhaustive]` on published types** | Add before the first crates.io yank-risk: `Error`, `Frame`, `FrameRequest`, `TableMetrics`. Not required while unpublished, but do it as part of 0.1 freeze. |
| **Small crate / zero *required* deps** | Default graph stays empty. Optional `web` / `wgpu` later must not be default. **No** `png` / `miniz_oxide` until ADR explicitly allows. DEFLATE is in-crate. |
| **Contain unsafety** | v0.1 is safe Rust. If SIMD blit lands, it lives in a tiny module behind a safe façade. |
| **Strategy, not a zoo of widgets** | Lens and mode are policies. Paint path is one. Copyable does not swap the painter. |
| **Facade** | `Surface` is the façade. Hosts should not need `layout` internals. |
| **A11y is policy** | Sealed grids do not put values in the accessibility tree. Document licensed API as the accessible egress. Do not “fix a11y” with a hidden `<table>`. |
| **Least astonishment** | Viewport is a **window** (pixmap size), origin is **scroll**, metrics are **content size** for scrollbars. Caption is painted; it is host text only in `Copyable`. |

Anti-patterns we refuse: `Deref` as inheritance; clone-to-please-borrow-checker in the paint loop (reuse a `String` buffer); wrapping LWC/ECharts; CSS blur over live cells; Polars/Leptos/Axum as crate deps.

---

## 3. Version map

Table-first. Charts are 0.2, not a reason to delay 0.1.

| Version | Intent | Exit (must all be true) |
|---|---|---|
| **v0 (landed)** | Scaffold: table, lens, mode, stored PNG, tooltip PNG, contract greps | `cargo test -p sealed-surface` |
| **0.1.0 (this hardening, unpublished until bar)** | Virtualized table + sticky header + column width override + **real DEFLATE PNG** + `TableMetrics` + host examples + brutal tests | See §6 |
| **0.1.x** | Column resize feel, scroll helpers, paint_str reuse, fill_rect scanline (if not already), docs.rs polish, `#[non_exhaustive]` | still zero host values |
| **0.2.0** | Timeseries layout on **this** painter (crosshair as glyphs, no JS series). Same contract tests on tick labels. | `SeriesLayout::render` no longer `UnsupportedLayout` for timeseries |
| **0.3.0** | Scatter + treemap encodings | |
| **0.4.0** | Optional `web` WASM blit; optional `wgpu`. Values stay off the JS heap. | |
| **0.5.0** | Optional glyph-id shuffle + tenant watermark (**attribution**, not OCR-proof) | |
| **0.6.0** | Server tile protocol for 100k-row grids (map tiles, not one PNG) | |

Do not wait for 0.2 to publish 0.1. Publish as **table-first**. Do not publish before the 0.1 bar.

---

## 4. Performance work (0.1 → 0.6)

Ordered by what actually moves latency and RSS for a sealed dashboard.

### P0 — 0.1 (must)

1. **Viewport clip that does not layout the whole grid**  
   Pixmap size = visible window (`min(viewport, remaining content, MAX_PIXMAP_AXIS)`), not the full table. `origin_x` / `origin_y` are scroll. Sticky header: body scrolls, header stays. HitMap only contains on-screen cells.  
   *DoD:* the unit of work is the window. kinna-admin’s 16384² viewport must **not** allocate 16384² pixels — remaining-content clamp is the safety rail.

2. **In-crate DEFLATE (fixed Huffman + LZ77)**  
   v0 used zlib *stored* blocks (PNG that is barely smaller than raw RGB). Table frames are long runs of background RGB — LZ77 distance 3 crushes them. No crates.io deflate crate until ADR says so. Roundtrip tests (inflate what we emit).

3. **Stable column widths independent of scroll**  
   Measure (or accept host override) once; scrolling must not reflow columns. Override is how resize works without a second widget.

4. **`TableMetrics` query**  
   Hosts need content width/height and column widths **without** painting, so they can size scrollbars and send the next `FrameRequest`.

### P1 — 0.1.x / 0.2

5. **Reuse paint buffers** — one `String` (or stack buffer) per frame for `write_paint`, not `format!` per cell.  
6. **Scanline `fill_rect`** — clip once, write rows; copy first scanline down. Do not `put()` every pixel of a 200×18 cell.  
7. **Glyph blit** — 5×7 rows as a tight loop, not a callback per set bit (micro; do when `cargo asm` shows it).  
8. **Lens without cloning licensed strings every hover** — redaction sidecar / in-place view. Needed before 50k-row hover feels instant.  
9. **Glyph atlas + dirty rects** — only rebuild changed cells; atlas is a flyweight (intrinsic = bitmap, extrinsic = position/color). Charts will want this too.

### P2 — 0.4–0.6

10. **Optional `web` blit** — same pixmap, no cell strings across the JS boundary.  
11. **Tile protocol** — `Viewport` tiles like a map. 100k PDP rows. Host requests tiles; crate never emits a 100k-row PNG.  
12. **SIMD / `wgpu`** — only after the software path is the spec and tests stay native.

**Do not** add `png`, `image`, `tiny-skia`, or `miniz_oxide` to default features to “get compression.” Compression is a 200-line encoding, not a reason to balloon the publish graph.

---

## 5. Versatile API surface (what 0.1 adds, what we refuse)

Keep the façade small. Additive fields on `FrameRequest` / `Frame` beat a parallel API.

### 5.1 Add (0.1)

```text
TableMetrics {
  content_width, content_height,
  col_widths,
  row_height, header_height, pad,
  row_count, col_count,
}

Surface::metrics(&Grid) -> TableMetrics
  // lens applied for measurement (redacted cells contribute "...." / "LOCK")

FrameRequest {
  viewport,          // window in pixels (pixmap target)
  pointer,
  caption,
  column_widths,     // None = measure; Some = host resize
}

Viewport { origin_x, origin_y, width, height }
  // origin_x: horizontal scroll of table (header + body)
  // origin_y: vertical scroll of BODY only (header sticky)

Frame {
  png, hits, host, tooltip_png, viewed,
  content_width, content_height,   // for scrollbars
  visible_row_start, visible_row_end,  // half-open, viewed-grid indices
}

HitMap::at(x, y) -> Option<Hit>   // still pixmap space, still no values
MAX_PIXMAP_AXIS                   // documented cap
```

Copyable TSV is the **visible window** (lensed), not a secret full-grid dump. Hosts that need a full dump pass a viewport that covers content (still lensed; still 403 if sealed).

### 5.2 Keep as-is

- `LicenseLens` is the generic primitive; `AccessTier` is a convenience mapping. Hosts map their plans onto tiers. Do not put Kinna SKUs in the crate.
- `CellValue::{Empty, Text, Int, Float, Redacted}` — `Redacted` cannot carry a hidden scalar.
- Charts: `SeriesLayout::render` → `UnsupportedLayout` until 0.2.

### 5.3 Refuse (YAGNI until the version that names them)

- Wrapping Plotly / ECharts / lightweight-charts.
- HTML table or SVG document output in any mode.
- Hidden a11y `<table>`.
- Default-on WASM.
- Polars / Arrow as a grid type (hosts convert).
- Builder soup for `FrameRequest` (struct update is enough).
- Per-cell trait objects, `Rc<RefCell<Grid>>`, global `OnceLock` theme.
- Claiming OCR-proof, watermark-as-court-evidence, or DRM.

### 5.4 Host cookbook (required for 0.1 publish, not a second crate)

Half the moat is the host. Examples in this package (std only, no Axum dep):

- Legal DOM: `<img alt="">` + tooltip `<img>`; pointer as coordinates; `Content-Type: image/png`.
- Forbidden: interpolating `CellValue` into templates; tooltip JSON; SPA store of the same rows; CSS blur over live values.
- Scroll: read `TableMetrics`, set `Viewport.origin_*`, re-render.
- Clipboard: 403 when sealed; TSV only in `Copyable`.

A published lib whose users wire a JSON tooltip will collect 1-star issues that are their fault and still hurt the name. The example **is** the contract.

---

## 6. 0.1 publish bar (crates.io)

Worthy when **all** of these hold:

1. Contract tests still grep fixture values `"49.00"`, `"ACME-SKU-1"` out of sealed `audit_text()` (zero matches). Tooltip is PNG. Hits have no values. Lens applied inside `render`.
2. Virtualization tests: pixmap axis ≤ viewport and ≤ remaining content; scrolling changes which row sits at a pixmap `(x,y)`; off-screen rows are absent from `HitMap`; sticky header remains hittable at the top after `origin_y` > 0; column override is stable across scroll.
3. PNG: signature `\x89PNG\r\n\x1a\n`; DEFLATE roundtrip of scanlines; compressed solid-fill frame **smaller** than the stored-block encoder would have been.
4. `cargo test -p sealed-surface`, `fmt --check`, `clippy -- -D warnings`.
5. Examples `paint_grid` and `host_contract` build (`cargo run -p sealed-surface --example host_contract`).
6. README matches behavior (viewport is a window, not “paint the full grid”).
7. Dual license files (`LICENSE-MIT`, `LICENSE-APACHE`) present; rustdoc examples use `sku` / `price` / `qty`, not Kinna grains.
8. README first paragraph states: not DRM; not OCR-proof; sealed a11y egress is the licensed API.

Not a 0.1 requirement: charts, WASM, tiles, outline fonts, glyph shuffle.

After 0.1 feels like a real grid in `kinna-admin` (scroll + resize), extract-or-publish from this directory. Own repo is optional until issue volume justifies it.

---

## 7. Implementation notes for agents

- Rebuild from **workspace root**: `cargo test -p sealed-surface` / `cargo build --release`. No per-crate `target/`.
- No new crates.io dependencies without an ADR line.
- Do not rename parquet fields (N/A here) and do not `unwrap` in lib code.
- Prefer editing this crate over adding host framework deps.
- When 0.2 starts: steal **interaction grammar** (crosshair, two scales), not a JS library.

---

## 8. Current slice

**Now:** 0.1 unpublished but publish-shaped — virtualized table, DEFLATE PNG, metrics, host examples, `#[non_exhaustive]` on evolving types, crates.io metadata pointed at `shan-alexander/sealed-surface`.  
**Extract:** move this directory to its own git repo, `cargo publish`. Kinna then depends on crates.io.  
**Then:** 0.2 timeseries on this painter.
