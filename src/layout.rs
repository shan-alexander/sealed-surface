//! Table geometry and hit testing.
//!
//! Layout is **viewport-clipped**. Column widths are a separate measure pass so
//! scrolling does not reflow. Hit boxes exist only for on-screen cells.

use crate::appearance::TypeScale;
use crate::lens::LicenseLens;
use crate::model::{CellValue, ColumnId, Grid, RowId};

/// Hard cap on one pixmap axis. Hosts that need more should tile.
pub const MAX_PIXMAP_AXIS: u32 = 8192;

/// Pixel viewport. `origin_*` is the scroll; `width`/`height` is the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Viewport {
    /// Horizontal scroll in content pixels (header + body).
    pub origin_x: u32,
    /// Vertical scroll in **body** pixels (header is sticky).
    pub origin_y: u32,
    /// Window width in pixels.
    pub width: u32,
    /// Window height in pixels.
    pub height: u32,
}

impl Default for Viewport {
    fn default() -> Self {
        Self::window(960, 360)
    }
}

impl Viewport {
    /// Window at origin `(0, 0)`.
    #[must_use]
    pub const fn window(width: u32, height: u32) -> Self {
        Self {
            origin_x: 0,
            origin_y: 0,
            width,
            height,
        }
    }

    /// Set scroll origins (body `origin_y`, table `origin_x`).
    #[must_use]
    pub const fn scrolled(mut self, origin_x: u32, origin_y: u32) -> Self {
        self.origin_x = origin_x;
        self.origin_y = origin_y;
        self
    }

    /// Clamp origins so they do not run past [`TableMetrics`] content.
    #[must_use]
    pub fn clamp_to(mut self, metrics: &TableMetrics) -> Self {
        let max_x = metrics.content_width.saturating_sub(1);
        let body = metrics.row_count.saturating_mul(metrics.row_height);
        self.origin_x = self.origin_x.min(max_x);
        self.origin_y = self.origin_y.min(body);
        self
    }

    /// Pan by signed pixels, then [`Self::clamp_to`].
    #[must_use]
    pub fn scroll_by(self, dx: i32, dy: i32, metrics: &TableMetrics) -> Self {
        let nx = (i64::from(self.origin_x) + i64::from(dx)).max(0) as u32;
        let ny = (i64::from(self.origin_y) + i64::from(dy)).max(0) as u32;
        self.scrolled(nx, ny).clamp_to(metrics)
    }
}

/// Pointer in **pixmap** (window) pixel space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pointer {
    /// X.
    pub x: u32,
    /// Y.
    pub y: u32,
}

impl Pointer {
    /// Construct.
    #[must_use]
    pub const fn new(x: u32, y: u32) -> Self {
        Self { x, y }
    }
}

/// What a pixel hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum HitKind {
    /// Column header.
    Header,
    /// Data cell.
    Cell,
    /// Timeseries sample. `Hit.col_index` is series index; `row_index` is point index.
    Sample,
    /// X-axis tick (index in `col_index`).
    TickX,
    /// Y-axis tick (index in `col_index`).
    TickY,
    /// Treemap node. `Hit.col` is [`crate::TreeId`]; `row_index` is leaf index when the node is a leaf.
    Node,
}

/// Opaque hit. **No values.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Hit {
    /// Row id (0 for header hits).
    pub row: RowId,
    /// Column id.
    pub col: ColumnId,
    /// Row index in the view grid (`None` on header).
    pub row_index: Option<u32>,
    /// Column index.
    pub col_index: u32,
    /// Kind.
    pub kind: HitKind,
}

/// Axis-aligned box used for paint and hit tests (pixmap space).
#[derive(Debug, Clone, Copy)]
pub(crate) struct CellBox {
    pub row_index: Option<u32>,
    pub col_index: u32,
    pub row: RowId,
    pub col: ColumnId,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub header: bool,
    pub kind: HitKind,
}

impl CellBox {
    pub(crate) fn contains(self, x: u32, y: u32) -> bool {
        x >= self.x
            && y >= self.y
            && x < self.x.saturating_add(self.w)
            && y < self.y.saturating_add(self.h)
    }

    fn center_distance_sq(self, x: u32, y: u32) -> i64 {
        let dx = i64::from(x) - i64::from(self.x) - i64::from(self.w / 2);
        let dy = i64::from(y) - i64::from(self.y) - i64::from(self.h / 2);
        dx * dx + dy * dy
    }

    pub(crate) fn hit(self) -> Hit {
        Hit {
            row: self.row,
            col: self.col,
            row_index: self.row_index,
            col_index: self.col_index,
            kind: self.kind,
        }
    }
}

/// Spatial index of the **visible** window only.
#[derive(Debug, Clone, Default)]
pub struct HitMap {
    pub(crate) boxes: Vec<CellBox>,
}

impl HitMap {
    /// Hit at pixmap pixel, last-drawn wins (cells over empty chrome).
    ///
    /// Boxes of close chart samples overlap, so within any [`HitKind::Sample`] box
    /// the sample nearest to the pixel wins: the one the crosshair and tooltip
    /// show for a pointer there.
    #[must_use]
    pub fn at(&self, x: u32, y: u32) -> Option<Hit> {
        let top = self.boxes.iter().rev().find(|b| b.contains(x, y))?;
        if top.kind != HitKind::Sample {
            return Some(top.hit());
        }
        // The first of equally near samples, as in the chart's own search.
        self.boxes
            .iter()
            .filter(|b| b.kind == HitKind::Sample)
            .min_by_key(|b| b.center_distance_sq(x, y))
            .map(|b| b.hit())
    }

    /// Number of recorded boxes (visible cells + headers). Tests / diagnostics.
    #[must_use]
    pub fn len(&self) -> usize {
        self.boxes.len()
    }

    /// True when no boxes were recorded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.boxes.is_empty()
    }
}

/// Content size and column widths. Does not depend on the viewport.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct TableMetrics {
    /// Full table width including padding.
    pub content_width: u32,
    /// Full table height including padding and header.
    pub content_height: u32,
    /// Per-column pixel widths (content, no pad).
    pub col_widths: Vec<u32>,
    /// Body row height.
    pub row_height: u32,
    /// Sticky header height.
    pub header_height: u32,
    /// Outer padding.
    pub pad: u32,
    /// Data row count.
    pub row_count: u32,
    /// Column count.
    pub col_count: u32,
}

impl TableMetrics {
    /// Y of the first body pixel in content space (header bottom).
    #[must_use]
    pub fn body_top(&self) -> u32 {
        self.pad.saturating_add(self.header_height)
    }

    /// Maximum `origin_x` a host should send (inclusive).
    #[must_use]
    pub fn max_origin_x(&self) -> u32 {
        self.content_width.saturating_sub(1)
    }

    /// Maximum `origin_y` (body pixels) a host should send.
    #[must_use]
    pub fn max_origin_y(&self) -> u32 {
        self.row_count.saturating_mul(self.row_height)
    }

    /// Column widths with `index` set to `width` (clamped to ≥ 8px).
    #[must_use]
    pub fn resize_column(&self, index: usize, width: u32) -> Vec<u32> {
        let mut widths = self.col_widths.clone();
        if let Some(slot) = widths.get_mut(index) {
            *slot = width.max(8);
        }
        widths
    }

    /// Metrics after a column resize (content width recomputed).
    #[must_use]
    pub fn with_resized_column(&self, index: usize, width: u32) -> Self {
        let col_widths = self.resize_column(index, width);
        let content_width = col_widths
            .iter()
            .copied()
            .fold(0u32, u32::saturating_add)
            .saturating_add(self.pad.saturating_mul(2))
            .max(1);
        Self {
            content_width,
            col_widths,
            ..self.clone()
        }
    }
}

pub(crate) struct TableGeom {
    pub pixmap_w: u32,
    pub pixmap_h: u32,
    pub content_width: u32,
    pub content_height: u32,
    pub col_widths: Vec<u32>,
    pub boxes: Vec<CellBox>,
    pub first_row: u32,
    pub row_end: u32,
    pub origin_x: u32,
    pub origin_y: u32,
    pub pad: u32,
    pub row_h: u32,
    pub header_h: u32,
}

/// Column widths in pixels: host override, else widest painted cell or header.
///
/// Measures what `lens` lets through, as if `grid` had been through
/// [`LicenseLens::apply`] first, without building that grid. The content of a
/// redacted cell is never read, so it cannot affect a width. A grid that was
/// already viewed takes [`LicenseLens::open`].
///
/// One pass in row order, because each row's cells are contiguous. A cell is
/// only formatted when it could widen its column, and a column that reached the
/// scale's maximum width is not looked at again.
pub(crate) fn measure_col_widths(
    grid: &Grid,
    lens: &LicenseLens,
    placeholder: &str,
    override_w: Option<&[u32]>,
    scale: TypeScale,
) -> Vec<u32> {
    let adv = scale.advance();
    let pad_x = scale.cell_pad_x();
    let host_width = |ci: usize| override_w.and_then(|ws| ws.get(ci)).copied();
    // More characters than this cannot change the clamped width.
    let cap = scale.max_col().saturating_sub(pad_x * 2).div_ceil(adv) as usize;

    let mut max_chars: Vec<usize> = grid
        .columns
        .iter()
        .enumerate()
        .map(|(ci, col)| match host_width(ci) {
            Some(_) => cap,
            None => crate::font::compose::painted_len(&col.header).min(cap),
        })
        .collect();

    let placeholder_chars = placeholder.chars().count();
    let (clear, redacted) = grid
        .rows
        .split_at(lens.sample_clear_rows.min(grid.rows.len()));
    if !redacted.is_empty() {
        for widest in &mut max_chars {
            *widest = (*widest).max(placeholder_chars.min(cap));
        }
    }
    let mut open = max_chars.iter().filter(|m| **m < cap).count();

    let allowed: Vec<bool> = grid
        .columns
        .iter()
        .map(|col| lens.column_allowed(col.id))
        .collect();
    let mut buf = String::with_capacity(32);
    for row in clear {
        if open == 0 {
            break;
        }
        for (ci, (widest, allowed)) in max_chars.iter_mut().zip(&allowed).enumerate() {
            if *widest >= cap {
                continue;
            }
            let cell = match row.cells.get(ci) {
                Some(cell) if *allowed => cell,
                _ => &CellValue::Redacted,
            };
            let chars = chars_if_wider(cell, *widest, placeholder_chars, &mut buf);
            if chars > *widest {
                *widest = chars.min(cap);
                open -= usize::from(*widest == cap);
            }
        }
    }

    max_chars
        .iter()
        .enumerate()
        .map(|(ci, chars)| match host_width(ci) {
            Some(w) => w.max(8),
            None => (*chars as u32 * adv + pad_x * 2).clamp(scale.min_col(), scale.max_col()),
        })
        .collect()
}

/// Painted length of `cell` in characters when it exceeds `widest`. Otherwise
/// any number up to `widest`, so cells that cannot matter skip formatting.
///
/// Must agree with [`CellValue::write_paint`].
fn chars_if_wider(
    cell: &CellValue,
    widest: usize,
    placeholder_chars: usize,
    buf: &mut String,
) -> usize {
    match cell {
        CellValue::Empty => 0,
        CellValue::Redacted => placeholder_chars,
        // UTF-8 never has more characters than bytes.
        CellValue::Text(s) if s.len() <= widest => 0,
        CellValue::Text(s) => crate::font::compose::painted_len(s),
        CellValue::Int(v) => usize::from(*v < 0) + decimal_digits(v.unsigned_abs()),
        CellValue::Float { value, decimals } => {
            let magnitude = value.abs();
            // NaN fails this test too and takes the formatting path.
            if magnitude < 1e15 {
                let d = usize::from((*decimals).min(8));
                // Rounding adds at most one to the integer part (9.996 -> 10.00).
                let longest = usize::from(value.is_sign_negative())
                    + decimal_digits(magnitude as u64 + 1)
                    + if d == 0 { 0 } else { d + 1 };
                if longest <= widest {
                    return 0;
                }
            }
            buf.clear();
            cell.write_paint(buf, "");
            buf.chars().count()
        }
    }
}

fn decimal_digits(v: u64) -> usize {
    v.checked_ilog10().map_or(1, |log| log as usize + 1)
}

pub(crate) fn content_size(n_rows: u32, col_widths: &[u32], scale: TypeScale) -> (u32, u32) {
    let pad = scale.pad();
    let content_w = col_widths
        .iter()
        .copied()
        .fold(0u32, u32::saturating_add)
        .saturating_add(pad.saturating_mul(2))
        .max(1);
    let content_h = pad
        .saturating_add(scale.header_height())
        .saturating_add(n_rows.saturating_mul(scale.row_height()))
        .saturating_add(pad)
        .max(1);
    (content_w, content_h)
}

pub(crate) fn metrics(
    grid: &Grid,
    lens: &LicenseLens,
    override_w: Option<&[u32]>,
    scale: TypeScale,
) -> TableMetrics {
    let col_widths = measure_col_widths(grid, lens, lens.style.glyph_str(), override_w, scale);
    let n_rows = grid.rows.len() as u32;
    let (content_width, content_height) = content_size(n_rows, &col_widths, scale);
    TableMetrics {
        content_width,
        content_height,
        col_count: col_widths.len() as u32,
        col_widths,
        row_height: scale.row_height(),
        header_height: scale.header_height(),
        pad: scale.pad(),
        row_count: n_rows,
    }
}

pub(crate) fn layout_visible(
    grid: &Grid,
    placeholder: &str,
    viewport: Viewport,
    override_w: Option<&[u32]>,
    scale: TypeScale,
) -> TableGeom {
    let pad = scale.pad();
    let row_h = scale.row_height();
    let header_h = scale.header_height();
    let open = LicenseLens::open();
    let col_widths = measure_col_widths(grid, &open, placeholder, override_w, scale);
    let n_rows = grid.rows.len() as u32;
    let (content_width, content_height) = content_size(n_rows, &col_widths, scale);

    let origin_x = viewport.origin_x.min(content_width.saturating_sub(1));
    let body_h = n_rows.saturating_mul(row_h);
    let origin_y = viewport.origin_y.min(body_h);

    let remain_w = content_width.saturating_sub(origin_x).max(1);
    let remain_h = pad
        .saturating_add(header_h)
        .saturating_add(body_h.saturating_sub(origin_y))
        .saturating_add(pad)
        .max(1);
    let pixmap_w = viewport.width.clamp(1, MAX_PIXMAP_AXIS).min(remain_w);
    let pixmap_h = viewport.height.clamp(1, MAX_PIXMAP_AXIS).min(remain_h);

    let body_top = pad + header_h;
    let first_row = origin_y.checked_div(row_h).unwrap_or(0);
    let mut row_end = first_row;
    if n_rows > 0 && pixmap_h > body_top {
        let visible_body = pixmap_h.saturating_sub(body_top);
        let skip_px = origin_y % row_h;
        let rows_fit = visible_body
            .saturating_add(skip_px)
            .saturating_add(row_h.saturating_sub(1))
            / row_h;
        row_end = first_row.saturating_add(rows_fit).min(n_rows);
    } else if n_rows > 0 && pixmap_h > pad {
        row_end = first_row.saturating_add(1).min(n_rows);
    }

    let mut boxes = Vec::new();
    let mut x_content = pad;
    for (ci, col) in grid.columns.iter().enumerate() {
        let w = col_widths[ci];
        if let Some((x, vis_w)) = clip_axis(x_content, w, origin_x, pixmap_w) {
            boxes.push(CellBox {
                row_index: None,
                col_index: ci as u32,
                row: RowId(0),
                col: col.id,
                x,
                y: pad,
                w: vis_w,
                h: header_h,
                header: true,
                kind: HitKind::Header,
            });
        }
        x_content = x_content.saturating_add(w);
    }

    for ri in first_row..row_end {
        let Some(row) = grid.rows.get(ri as usize) else {
            break;
        };
        let y_pm = body_top as i64 + i64::from(ri) * i64::from(row_h) - i64::from(origin_y);
        let y_bottom = y_pm + i64::from(row_h);
        let vis_y1 = y_pm.max(i64::from(body_top)).max(0);
        let vis_y2 = y_bottom.min(i64::from(pixmap_h));
        if vis_y2 <= vis_y1 {
            continue;
        }
        let mut x_content = pad;
        for (ci, col) in grid.columns.iter().enumerate() {
            let w = col_widths[ci];
            if let Some((x, vis_w)) = clip_axis(x_content, w, origin_x, pixmap_w) {
                boxes.push(CellBox {
                    row_index: Some(ri),
                    col_index: ci as u32,
                    row: row.id,
                    col: col.id,
                    x,
                    y: vis_y1 as u32,
                    w: vis_w,
                    h: (vis_y2 - vis_y1) as u32,
                    header: false,
                    kind: HitKind::Cell,
                });
            }
            x_content = x_content.saturating_add(w);
        }
    }

    TableGeom {
        pixmap_w,
        pixmap_h,
        content_width,
        content_height,
        col_widths,
        boxes,
        first_row,
        row_end,
        origin_x,
        origin_y,
        pad,
        row_h,
        header_h,
    }
}

/// Map a content-space span onto the pixmap. `None` if fully off-screen.
fn clip_axis(content_x: u32, span: u32, origin: u32, pixmap: u32) -> Option<(u32, u32)> {
    let x1 = content_x as i64 - origin as i64;
    let x2 = x1 + span as i64;
    let vis_x1 = x1.max(0);
    let vis_x2 = x2.min(pixmap as i64);
    if vis_x2 <= vis_x1 {
        return None;
    }
    Some((vis_x1 as u32, (vis_x2 - vis_x1) as u32))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lens::RedactionStyle;
    use crate::model::{Column, Row};

    const SCALES: [TypeScale; 3] = [TypeScale::Compact, TypeScale::Large, TypeScale::XLarge];

    /// The definition: format every cell and take the longest.
    fn widths_by_formatting(
        grid: &Grid,
        placeholder: &str,
        override_w: Option<&[u32]>,
        scale: TypeScale,
    ) -> Vec<u32> {
        (0..grid.columns.len())
            .map(|ci| {
                if let Some(w) = override_w.and_then(|ws| ws.get(ci)) {
                    return (*w).max(8);
                }
                let chars = grid
                    .rows
                    .iter()
                    .map(|r| r.cells[ci].paint_str(placeholder).chars().count())
                    .chain([grid.columns[ci].header.chars().count()])
                    .max()
                    .unwrap_or(0);
                (chars as u32 * scale.advance() + scale.cell_pad_x() * 2)
                    .clamp(scale.min_col(), scale.max_col())
            })
            .collect()
    }

    fn edge_cells() -> Vec<CellValue> {
        let mut cells = vec![
            CellValue::Empty,
            CellValue::Redacted,
            CellValue::text(""),
            CellValue::text("plain ascii text"),
            CellValue::text(
                "\u{e9}\u{e8}\u{4ef7}\u{683c}\u{1f600}\u{e9}\u{e8}\u{4ef7}\u{683c}\u{1f600}",
            ),
            CellValue::text("x".repeat(39)),
            CellValue::text("x".repeat(500)),
            CellValue::int(i64::MIN),
            CellValue::int(i64::MAX),
        ];
        let mut power = 1i64;
        for _ in 0..18 {
            for v in [power - 1, power, power + 1] {
                cells.push(CellValue::int(v));
                cells.push(CellValue::int(-v));
            }
            power *= 10;
        }
        let mut floats = vec![0.0, f64::NAN, f64::INFINITY, f64::MIN_POSITIVE, f64::MAX];
        for exp in 0..18 {
            let p = 10f64.powi(exp);
            floats.extend([p, p - 0.5, p - 0.05, p - 0.005, p - 0.004, p + 0.5]);
            floats.push(1.0 / p);
        }
        for v in floats {
            for decimals in [0, 1, 2, 8, 200] {
                cells.push(CellValue::float(v, decimals));
                cells.push(CellValue::float(-v, decimals));
            }
        }
        cells
    }

    #[test]
    fn painted_length_is_exact_whenever_it_would_widen_the_column() {
        let mut buf = String::new();
        for cell in edge_cells() {
            let painted = cell.paint_str("....").chars().count();
            for widest in 0..48 {
                let got = chars_if_wider(&cell, widest, 4, &mut buf);
                if painted > widest {
                    assert_eq!(got, painted, "{cell:?} against {widest}");
                } else {
                    assert!(got <= widest, "{cell:?} against {widest}: {got}");
                }
            }
        }
    }

    #[test]
    fn widths_match_formatting_every_cell() {
        let cells = edge_cells();
        let n = cells.len();
        // Every cell leads once, so each one meets both narrow and wide columns.
        for start in 0..n {
            let rows = (0..3)
                .map(|ri| {
                    let at = |k: usize| cells[(start + ri * 7 + k * 31) % n].clone();
                    Row::new(ri as u32, vec![at(0), at(1), at(2)])
                })
                .collect();
            let columns = vec![
                Column::new(0, "id"),
                Column::new(1, "a header longer than most values"),
                Column::new(2, ""),
            ];
            let grid = Grid::try_new(columns, rows).unwrap();
            for scale in SCALES {
                for host in [None, Some(&[3u32][..]), Some(&[90, 500, 0, 7][..])] {
                    assert_eq!(
                        measure_col_widths(&grid, &LicenseLens::open(), "....", host, scale),
                        widths_by_formatting(&grid, "....", host, scale),
                        "start {start}, {scale:?}, {host:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn measuring_through_a_lens_matches_measuring_the_viewed_grid() {
        let cells = edge_cells();
        let n = cells.len();
        let columns = || {
            vec![
                Column::new(7, "id"),
                Column::new(8, "a header longer than most values"),
                Column::new(9, ""),
            ]
        };
        let mut grids = vec![Grid::try_new(columns(), vec![]).unwrap()];
        for start in 0..n {
            let rows = (0..4)
                .map(|ri| {
                    let at = |k: usize| cells[(start + ri * 7 + k * 31) % n].clone();
                    Row::new(ri as u32, vec![at(0), at(1), at(2)])
                })
                .collect();
            grids.push(Grid::try_new(columns(), rows).unwrap());
        }
        // Public fields let a host skip `try_new` and its row length check.
        let mut ragged = grids[1].clone();
        ragged.rows[0].cells.truncate(1);
        ragged.rows[1].cells.push(CellValue::text("x".repeat(39)));
        grids.push(ragged);

        let mut lenses = Vec::new();
        for clear in [0, 1, 2, 4, usize::MAX] {
            for ids in [None, Some(vec![]), Some(vec![9, 7]), Some(vec![8, 1])] {
                for style in [RedactionStyle::Dots, RedactionStyle::Lock] {
                    let mut lens = LicenseLens::open().with_style(style);
                    lens.sample_clear_rows = clear;
                    lens.allowed_columns =
                        ids.clone().map(|v| v.into_iter().map(ColumnId).collect());
                    lenses.push(lens);
                }
            }
        }
        for grid in &grids {
            for lens in &lenses {
                let viewed = lens.apply(grid);
                for scale in SCALES {
                    for host in [None, Some(&[90, 500][..])] {
                        // A placeholder longer than most cells shows where it counts.
                        for placeholder in [lens.style.glyph_str(), "a long placeholder"] {
                            assert_eq!(
                                measure_col_widths(grid, lens, placeholder, host, scale),
                                widths_by_formatting(&viewed, placeholder, host, scale),
                                "{lens:?}, {scale:?}, {host:?}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn no_rows_measures_headers() {
        let grid =
            Grid::try_new(vec![Column::new(0, "a header with no rows below")], vec![]).unwrap();
        for scale in SCALES {
            assert_eq!(
                measure_col_widths(&grid, &LicenseLens::open(), "....", None, scale),
                widths_by_formatting(&grid, "....", None, scale)
            );
        }
    }
}
