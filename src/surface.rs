//! Public render entry.

use crate::appearance::Appearance;
use crate::error::Error;
use crate::host::{push_tsv_field, ClipboardPayload, HostProjection, HostText};
use crate::layout::{self, HitMap, Pointer, TableGeom, TableMetrics, Viewport};
use crate::lens::LicenseLens;
use crate::mode::SurfaceMode;
use crate::model::{CellValue, Grid};
use crate::raster::{Clip, Pixmap};
use crate::theme::Theme;

/// Inputs for one frame.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct FrameRequest {
    /// Window. `origin_*` scrolls; pixmap is the visible remainder, capped.
    pub viewport: Viewport,
    /// Optional pointer for hover fill + tooltip PNG (pixmap space).
    pub pointer: Option<Pointer>,
    /// Optional caption. Painted as glyphs. Included in host text **only** when copyable.
    pub caption: Option<String>,
    /// Host column widths in pixels. `None` measures from the viewed grid.
    /// Extra entries are ignored; missing columns are measured.
    pub column_widths: Option<Vec<u32>>,
}

impl FrameRequest {
    /// Full default origin, no pointer, measured columns.
    #[must_use]
    pub fn full(viewport: Viewport) -> Self {
        Self {
            viewport,
            pointer: None,
            caption: None,
            column_widths: None,
        }
    }

    /// Pointer in pixmap space (hover + tooltip).
    #[must_use]
    pub fn pointer(mut self, pointer: Pointer) -> Self {
        self.pointer = Some(pointer);
        self
    }

    /// Caption painted as glyphs (host text only when copyable).
    #[must_use]
    pub fn caption(mut self, caption: impl Into<String>) -> Self {
        self.caption = Some(caption.into());
        self
    }

    /// Host-provided column widths (pixels). Missing columns are measured.
    #[must_use]
    pub fn column_widths(mut self, widths: Vec<u32>) -> Self {
        self.column_widths = Some(widths);
        self
    }
}

/// One painted frame plus the host leak surface.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct Frame {
    /// PNG bytes (`image/png`).
    pub png: Vec<u8>,
    /// Hit index in the same pixel space as `png` (visible cells only).
    pub hits: HitMap,
    /// Strings the host may emit. Empty of cell values when sealed.
    pub host: HostProjection,
    /// Tooltip PNG when `pointer` hit a data cell. Never a JSON value.
    pub tooltip_png: Option<Vec<u8>>,
    /// Grid after the lens (redacted cells have no original scalars).
    pub viewed: Grid,
    /// Full table width (scrollbars). Independent of the viewport.
    pub content_width: u32,
    /// Full table height (scrollbars). Independent of the viewport.
    pub content_height: u32,
    /// First visible data-row index (viewed grid).
    pub visible_row_start: u32,
    /// Exclusive end of visible data-row indices.
    pub visible_row_end: u32,
}

/// Stateful renderer.
#[derive(Debug, Clone)]
pub struct Surface {
    mode: SurfaceMode,
    lens: LicenseLens,
    appearance: Appearance,
}

impl Surface {
    /// Construct (compact 5×7 default appearance).
    #[must_use]
    pub fn new(mode: SurfaceMode, lens: LicenseLens) -> Self {
        Self {
            mode,
            lens,
            appearance: Appearance::default(),
        }
    }

    /// Replace mode (same painter).
    pub fn set_mode(&mut self, mode: SurfaceMode) {
        self.mode = mode;
    }

    /// Current mode.
    #[must_use]
    pub const fn mode(&self) -> SurfaceMode {
        self.mode
    }

    /// Replace lens.
    pub fn set_lens(&mut self, lens: LicenseLens) {
        self.lens = lens;
    }

    /// Current lens.
    #[must_use]
    pub fn lens(&self) -> &LicenseLens {
        &self.lens
    }

    /// Override theme (keeps type scale and chart style).
    pub fn set_theme(&mut self, theme: Theme) {
        self.appearance.theme = theme;
        self.appearance.chart = crate::appearance::ChartStyle::from_theme(&theme);
    }

    /// Current theme.
    #[must_use]
    pub const fn theme(&self) -> Theme {
        self.appearance.theme
    }

    /// Replace the full look.
    pub fn set_appearance(&mut self, appearance: Appearance) {
        self.appearance = appearance;
    }

    /// Current look.
    #[must_use]
    pub const fn appearance(&self) -> Appearance {
        self.appearance
    }

    /// Glyph / cell metrics only.
    pub fn set_type_scale(&mut self, scale: crate::appearance::TypeScale) {
        self.appearance.type_scale = scale;
    }

    /// Paint a timeseries ([`crate::SeriesLayout`]) with the same seal contract.
    ///
    /// # Errors
    ///
    /// Empty layout or raster failure.
    pub fn render_series(
        &self,
        layout: &crate::SeriesLayout,
        request: &FrameRequest,
    ) -> Result<Frame, Error> {
        crate::chart::render_timeseries(self, layout, request)
    }

    /// Scatter: same samples as [`Self::render_series`], unconnected markers.
    ///
    /// # Errors
    ///
    /// Empty layout or raster failure.
    pub fn render_scatter(
        &self,
        layout: &crate::SeriesLayout,
        request: &FrameRequest,
    ) -> Result<Frame, Error> {
        crate::chart::render_scatter_plot(self, layout, request)
    }

    /// Squarified treemap ([`crate::TreeLayout`]).
    ///
    /// # Errors
    ///
    /// Raster failure or empty mass after the lens (still paints an empty well).
    pub fn render_tree(
        &self,
        layout: &crate::TreeLayout,
        request: &FrameRequest,
    ) -> Result<Frame, Error> {
        crate::tree::render_tree(self, layout, request)
    }

    /// Content size and column widths after the lens, without painting.
    #[must_use]
    pub fn metrics(&self, grid: &Grid) -> TableMetrics {
        layout::metrics(grid, &self.lens, None, self.appearance.type_scale)
    }

    /// Apply lens, paint the **visible window**, encode PNG, build host projection.
    ///
    /// # Errors
    ///
    /// Invalid grid (via lens output), raster failure, or PNG encode failure.
    pub fn render(&self, grid: &Grid, request: &FrameRequest) -> Result<Frame, Error> {
        let viewed = self.lens.apply(grid);
        let placeholder = self.lens.style.glyph_str();
        let override_w = request.column_widths.as_deref();
        let geom = layout::layout_visible(
            &viewed,
            placeholder,
            request.viewport,
            override_w,
            self.appearance.type_scale,
        );

        let mut pm = Pixmap::new(
            geom.pixmap_w,
            geom.pixmap_h,
            self.appearance.theme.background,
        )?;
        self.paint_table(&mut pm, &viewed, &geom, placeholder, request.pointer);

        if let Some(caption) = &request.caption {
            pm.text_scaled(
                geom.pad,
                1,
                caption,
                self.appearance.theme.accent,
                geom.pixmap_w.saturating_sub(geom.pad),
                self.appearance.type_scale,
            );
        }

        let png = pm.to_png()?;
        let hits = HitMap { boxes: geom.boxes };

        let tooltip_png = match request.pointer {
            Some(p) => self.tooltip_png(&viewed, &hits, p, placeholder)?,
            None => None,
        };

        let host = self.host_projection(&viewed, request, geom.first_row, geom.row_end);

        Ok(Frame {
            png,
            hits,
            host,
            tooltip_png,
            viewed,
            content_width: geom.content_width,
            content_height: geom.content_height,
            visible_row_start: geom.first_row,
            visible_row_end: geom.row_end,
        })
    }

    fn paint_table(
        &self,
        pm: &mut Pixmap,
        grid: &Grid,
        geom: &TableGeom,
        placeholder: &str,
        pointer: Option<Pointer>,
    ) {
        let hover = pointer.and_then(|p| {
            geom.boxes
                .iter()
                .rev()
                .find(|b| b.contains(p.x, p.y))
                .copied()
        });

        let mut buf = String::with_capacity(32);
        let theme = self.appearance.theme;
        let scale = self.appearance.type_scale;
        let inset = scale.pixel().saturating_mul(2).max(2);
        // Boxes are cut to the window, so text is placed from the whole cell:
        // it scrolls with the cell instead of sticking to the window edge.
        let mut left = i64::from(geom.pad) - i64::from(geom.origin_x);
        let cell_left: Vec<i64> = geom
            .col_widths
            .iter()
            .map(|w| {
                let x = left;
                left += i64::from(*w);
                x
            })
            .collect();
        let body_top = i64::from(geom.pad + geom.header_h) - i64::from(geom.origin_y);
        for b in &geom.boxes {
            let ci = b.col_index as usize;
            let (Some(x), Some(w)) = (cell_left.get(ci), geom.col_widths.get(ci)) else {
                continue;
            };
            let text_x = x + i64::from(inset);
            let text_w = w.saturating_sub(inset * 2);
            let clip = Clip {
                x: b.x,
                y: b.y,
                w: b.w,
                h: b.h,
            };
            if b.header {
                let Some(col) = grid.columns.get(b.col_index as usize) else {
                    continue;
                };
                pm.fill_rect(b.x, b.y, b.w, b.h, theme.header);
                let text_y = i64::from(b.y) + i64::from(scale.pixel() * 3);
                pm.text_clipped(
                    (text_x, text_y),
                    clip,
                    &col.header,
                    theme.accent,
                    text_w,
                    scale,
                );
                continue;
            }
            let Some(ri) = b.row_index else {
                continue;
            };
            let Some(row) = grid.rows.get(ri as usize) else {
                continue;
            };
            let Some(cell) = row.cells.get(b.col_index as usize) else {
                continue;
            };
            let is_hover = hover.is_some_and(|h| {
                h.row_index == b.row_index && h.col_index == b.col_index && !h.header
            });
            let fill = if matches!(cell, CellValue::Redacted) {
                theme.redacted
            } else if is_hover {
                theme.hover
            } else {
                theme.background
            };
            pm.fill_rect(b.x, b.y, b.w, b.h, fill);
            buf.clear();
            let color = if matches!(cell, CellValue::Redacted) {
                cell.write_paint(&mut buf, placeholder);
                theme.redacted_text
            } else {
                cell.write_paint(&mut buf, placeholder);
                theme.text
            };
            let text_y =
                body_top + i64::from(ri) * i64::from(geom.row_h) + i64::from(scale.pixel() * 2);
            pm.text_clipped((text_x, text_y), clip, &buf, color, text_w, scale);
        }

        self.paint_gridlines(pm, geom);
    }

    fn paint_gridlines(&self, pm: &mut Pixmap, geom: &TableGeom) {
        // Layout saturates the content width at `u32::MAX`. The same limit here
        // still covers every visible pixel, because no origin or pixmap edge
        // lies beyond that width.
        let table_w: u32 = geom
            .col_widths
            .iter()
            .copied()
            .fold(0u32, u32::saturating_add);
        let pad = geom.pad;
        let body_top = pad + geom.header_h;
        let grid = self.appearance.theme.grid;
        let last_y = {
            let y = i64::from(body_top) + i64::from(geom.row_end) * i64::from(geom.row_h)
                - i64::from(geom.origin_y);
            y.clamp(
                i64::from(body_top),
                i64::from(geom.pixmap_h.saturating_sub(1)),
            ) as u32
        };

        if let Some((x, w)) = clip_hline(pad, table_w, geom.origin_x, geom.pixmap_w) {
            pm.hline(x, pad, w, grid);
            if body_top < geom.pixmap_h {
                pm.hline(x, body_top.min(geom.pixmap_h.saturating_sub(1)), w, grid);
            }
        }

        let v_h = last_y.saturating_sub(pad).max(1);
        let mut x_content = pad;
        for wcol in &geom.col_widths {
            if let Some((x, _)) = clip_vline(x_content, geom.origin_x, geom.pixmap_w) {
                pm.vline(x, pad, v_h.min(geom.pixmap_h.saturating_sub(pad)), grid);
            }
            x_content = x_content.saturating_add(*wcol);
        }
        if let Some((x, _)) = clip_vline(x_content, geom.origin_x, geom.pixmap_w) {
            pm.vline(x, pad, v_h.min(geom.pixmap_h.saturating_sub(pad)), grid);
        }

        for ri in geom.first_row..=geom.row_end {
            let y = i64::from(body_top) + i64::from(ri) * i64::from(geom.row_h)
                - i64::from(geom.origin_y);
            if y < i64::from(body_top) || y >= i64::from(geom.pixmap_h) {
                continue;
            }
            if let Some((x, w)) = clip_hline(pad, table_w, geom.origin_x, geom.pixmap_w) {
                pm.hline(x, y as u32, w, grid);
            }
        }
    }

    fn tooltip_png(
        &self,
        grid: &Grid,
        hits: &HitMap,
        pointer: Pointer,
        placeholder: &str,
    ) -> Result<Option<Vec<u8>>, Error> {
        let Some(hit) = hits.at(pointer.x, pointer.y) else {
            return Ok(None);
        };
        if hit.kind != crate::layout::HitKind::Cell {
            return Ok(None);
        }
        let Some(ri) = hit.row_index else {
            return Ok(None);
        };
        let Some(row) = grid.rows.get(ri as usize) else {
            return Ok(None);
        };
        let Some(cell) = row.cells.get(hit.col_index as usize) else {
            return Ok(None);
        };
        let Some(col) = grid.columns.get(hit.col_index as usize) else {
            return Ok(None);
        };
        let mut body = String::new();
        cell.write_paint(&mut body, placeholder);
        let label = format!("{}: {body}", col.header);
        let scale = self.appearance.type_scale;
        let tw = crate::font::measure(&label, scale)
            .saturating_add(16)
            .max(48);
        let th = scale.row_height().saturating_add(4).max(22);
        let mut pm = Pixmap::new(tw.max(40), th, self.appearance.theme.tooltip)?;
        pm.fill_rect(0, 0, pm.width(), 1, self.appearance.theme.accent);
        pm.text_scaled(
            6,
            scale.pixel().saturating_mul(2),
            &label,
            self.appearance.theme.text,
            pm.width().saturating_sub(8),
            scale,
        );
        Ok(Some(pm.to_png()?))
    }

    fn host_projection(
        &self,
        viewed: &Grid,
        request: &FrameRequest,
        row_start: u32,
        row_end: u32,
    ) -> HostProjection {
        if self.mode.is_sealed() {
            return HostProjection::sealed();
        }
        let mut text_nodes = Vec::new();
        if let Some(caption) = &request.caption {
            text_nodes.push(HostText {
                kind: "caption",
                text: caption.clone(),
            });
        }
        let mut tsv = String::new();
        for (i, col) in viewed.columns.iter().enumerate() {
            if i > 0 {
                tsv.push('\t');
            }
            push_tsv_field(&mut tsv, &col.header);
        }
        tsv.push('\n');
        let start = row_start as usize;
        let end = (row_end as usize).min(viewed.rows.len());
        for row in viewed.rows.get(start..end).unwrap_or(&[]) {
            for (i, cell) in row.cells.iter().enumerate() {
                if i > 0 {
                    tsv.push('\t');
                }
                if let Some(s) = cell.copy_str() {
                    push_tsv_field(&mut tsv, &s);
                }
            }
            tsv.push('\n');
        }
        HostProjection {
            text_nodes,
            clipboard: Some(ClipboardPayload::Tsv(tsv)),
        }
    }
}

fn clip_hline(content_x: u32, span: u32, origin: u32, pixmap_w: u32) -> Option<(u32, u32)> {
    let x1 = content_x as i64 - origin as i64;
    let x2 = x1 + span as i64;
    let vis_x1 = x1.max(0);
    let vis_x2 = x2.min(pixmap_w as i64);
    if vis_x2 <= vis_x1 {
        return None;
    }
    Some((vis_x1 as u32, (vis_x2 - vis_x1) as u32))
}

fn clip_vline(content_x: u32, origin: u32, pixmap_w: u32) -> Option<(u32, u32)> {
    let x = content_x as i64 - origin as i64;
    if x < 0 || x >= pixmap_w as i64 {
        return None;
    }
    Some((x as u32, 1))
}

impl Default for Surface {
    fn default() -> Self {
        Self::new(
            SurfaceMode::Sealed,
            LicenseLens::from_tier(crate::AccessTier::Public),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appearance::TypeScale;
    use crate::model::{Column, Row};
    use crate::LicenseLens;

    fn paint(surface: &Surface, grid: &Grid, viewport: Viewport) -> (Pixmap, TableGeom) {
        let scale = surface.appearance.type_scale;
        let geom = layout::layout_visible(grid, "....", viewport, None, scale);
        let theme = surface.appearance.theme;
        let mut pm = Pixmap::new(geom.pixmap_w, geom.pixmap_h, theme.background).unwrap();
        surface.paint_table(&mut pm, grid, &geom, "....", None);
        (pm, geom)
    }

    /// Scrolling moves the picture: every pixel of a scrolled window is the
    /// pixel that lies `origin` further into the unscrolled table.
    #[test]
    fn a_scrolled_window_is_a_crop_of_the_whole_table() {
        let columns = vec![
            Column::new(0, "account"),
            Column::new(1, "balance"),
            Column::new(2, "state"),
        ];
        let rows = (0..9u32)
            .map(|i| {
                let last = if i % 2 == 0 {
                    CellValue::Redacted
                } else {
                    CellValue::text("open")
                };
                Row::new(
                    i,
                    vec![
                        CellValue::text(format!("ACC-{i}")),
                        CellValue::int(1_234_567 + i64::from(i) * 1_111),
                        last,
                    ],
                )
            })
            .collect();
        let grid = Grid::try_new(columns, rows).unwrap();

        for scale in [TypeScale::Compact, TypeScale::Large, TypeScale::XLarge] {
            let mut surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
            surface.set_type_scale(scale);
            let (whole, full) = paint(&surface, &grid, Viewport::window(2000, 2000));
            let body_top = full.pad + full.header_h;
            for (ox, oy) in [(0, 5), (9, 0), (31, 0), (70, 23), (101, 40)] {
                let view = Viewport::window(83, 97).scrolled(ox, oy);
                let (window, _) = paint(&surface, &grid, view);
                // The bottom row of pixels closes the frame, so it is not a crop.
                for y in 0..window.height() - 1 {
                    // The header is sticky; only the body moves vertically.
                    let from_y = if y <= body_top { y } else { y + oy };
                    for x in 0..window.width() {
                        assert_eq!(
                            window.get(x, y),
                            whole.get(x + ox, from_y),
                            "{scale:?}, origin ({ox}, {oy}), pixel ({x}, {y})"
                        );
                    }
                }
            }
        }
    }

    /// Host widths may add up to more than `u32::MAX`. Layout already saturates
    /// that sum, and the horizontal grid lines must run across the visible table.
    #[test]
    fn horizontal_gridlines_span_tables_wider_than_u32() {
        let grid = Grid::try_new(
            vec![Column::new(0, ""), Column::new(1, ""), Column::new(2, "")],
            (0..3)
                .map(|i| Row::new(i, vec![CellValue::Empty; 3]))
                .collect(),
        )
        .unwrap();
        let surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
        let theme = surface.theme();

        for widths in [
            [40, 50, 60],
            [1 << 31, (1 << 31) - 20, 12],
            [40, u32::MAX, 60],
            [1 << 31, 1 << 31, 20],
            [u32::MAX, u32::MAX, u32::MAX],
        ] {
            let total: i64 = widths.iter().map(|&w| i64::from(w)).sum();
            let second = widths[0].min(u32::MAX - 100);
            for origin in [0, 3, 20, second, 1 << 31, u32::MAX - 1000, u32::MAX] {
                let viewport = Viewport::window(160, 100).scrolled(origin, 0);
                let scale = surface.appearance.type_scale;
                let geom = layout::layout_visible(&grid, "....", viewport, Some(&widths), scale);
                let mut pm = Pixmap::new(geom.pixmap_w, geom.pixmap_h, theme.background).unwrap();
                surface.paint_gridlines(&mut pm, &geom);

                // Exact content coordinates, with no saturation.
                let start = i64::from(geom.pad);
                let end = start + total;
                let top = geom.pad + geom.header_h;
                for y in [geom.pad, top, top + geom.row_h, top + 2 * geom.row_h] {
                    for x in 0..geom.pixmap_w {
                        let content = i64::from(x) + i64::from(geom.origin_x);
                        let expected = if content >= start && content < end {
                            theme.grid
                        } else {
                            theme.background
                        };
                        let pixel = pm.get(x, y).unwrap();
                        // Vertical lines cross the horizontal ones; skip them.
                        if expected == theme.background && pixel == theme.grid {
                            let mut boundary = start;
                            let mut vertical = content == boundary;
                            for w in widths {
                                boundary = (boundary + i64::from(w)).min(i64::from(u32::MAX));
                                vertical |= content == boundary;
                            }
                            if vertical {
                                continue;
                            }
                        }
                        assert_eq!(
                            pixel, expected,
                            "widths {widths:?}, origin {origin}, pixel ({x}, {y})"
                        );
                    }
                }
            }
        }
    }
}
