//! Table geometry and hit testing.
//!
//! Layout is **viewport-clipped**. Column widths are a separate measure pass so
//! scrolling does not reflow. Hit boxes exist only for on-screen cells.

use crate::appearance::TypeScale;
use crate::model::{ColumnId, Grid, RowId};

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
    #[must_use]
    pub fn at(&self, x: u32, y: u32) -> Option<Hit> {
        self.boxes
            .iter()
            .rev()
            .find(|b| b.contains(x, y))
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

pub(crate) fn measure_col_widths(
    grid: &Grid,
    placeholder: &str,
    override_w: Option<&[u32]>,
    scale: TypeScale,
) -> Vec<u32> {
    let n = grid.columns.len();
    let mut col_widths = Vec::with_capacity(n);
    let mut buf = String::with_capacity(32);
    let adv = scale.advance();
    let pad_x = scale.cell_pad_x();
    for (ci, col) in grid.columns.iter().enumerate() {
        if let Some(w) = override_w.and_then(|ws| ws.get(ci)).copied() {
            col_widths.push(w.max(8));
            continue;
        }
        let mut max_chars = col.header.chars().count();
        for row in &grid.rows {
            if let Some(cell) = row.cells.get(ci) {
                buf.clear();
                cell.write_paint(&mut buf, placeholder);
                max_chars = max_chars.max(buf.chars().count());
            }
        }
        let w = ((max_chars as u32).saturating_mul(adv) + pad_x * 2)
            .clamp(scale.min_col(), scale.max_col());
        col_widths.push(w);
    }
    col_widths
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
    placeholder: &str,
    override_w: Option<&[u32]>,
    scale: TypeScale,
) -> TableMetrics {
    let col_widths = measure_col_widths(grid, placeholder, override_w, scale);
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
    let col_widths = measure_col_widths(grid, placeholder, override_w, scale);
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
