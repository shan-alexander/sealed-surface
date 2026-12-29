//! Timeseries layout on the sealed painter (no JS series, no SVG text).

use crate::appearance::{Appearance, MarkerStyle, TypeScale};
use crate::error::Error;
use crate::host::{push_tsv_field, ClipboardPayload, HostProjection, HostText};
use crate::layout::{CellBox, HitKind, HitMap, MAX_PIXMAP_AXIS};
use crate::model::{CellValue, Column, ColumnId, Grid, Row, RowId};
use crate::raster::Pixmap;
use crate::surface::{Frame, FrameRequest, Surface};

/// Identifier for a series. Opaque to the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SeriesId(pub u32);

/// One sample. `x` is the independent axis (time or category index).
///
/// A NaN or infinite `x` or `y` marks a **missing** sample: the line breaks
/// there, scatter paints no marker, and the axes ignore it. It gets no hit box
/// or tooltip, but still counts as an index, so the `row_index` of later hits
/// and the lens's leading-sample limit do not shift.
///
/// ```
/// use sealed_surface::{
///     FrameRequest, LicenseLens, Series, SeriesLayout, SeriesPoint, Surface, SurfaceMode,
///     Viewport,
/// };
///
/// let layout = SeriesLayout::try_new(vec![Series::new(
///     0,
///     "px",
///     vec![
///         SeriesPoint::new(0.0, 12.5),
///         SeriesPoint::new(1.0, 13.0),
///         SeriesPoint::new(2.0, f64::NAN), // no reading: a gap, not a value
///         SeriesPoint::new(3.0, 12.0),
///         SeriesPoint::new(4.0, 14.5),
///     ],
/// )])?;
/// let surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
/// let frame = surface.render_series(&layout, &FrameRequest::full(Viewport::window(320, 180)))?;
/// assert!(frame.host.audit_text().is_empty());
/// # Ok::<(), sealed_surface::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeriesPoint {
    /// Independent axis.
    pub x: f64,
    /// Dependent axis.
    pub y: f64,
}

impl SeriesPoint {
    /// Construct.
    #[must_use]
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// False for a missing sample (NaN or infinite coordinate).
    fn is_present(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

/// Named polyline.
#[derive(Debug, Clone, PartialEq)]
pub struct Series {
    /// Opaque id.
    pub id: SeriesId,
    /// Legend / schema label. Painted as glyphs. Not a datum in sealed host text.
    pub name: String,
    /// Samples in x order (caller should sort).
    pub points: Vec<SeriesPoint>,
}

impl Series {
    /// Construct.
    #[must_use]
    pub fn new(id: u32, name: impl Into<String>, points: Vec<SeriesPoint>) -> Self {
        Self {
            id: SeriesId(id),
            name: name.into(),
            points,
        }
    }
}

/// Timeseries or scatter. Same samples; paint encoding differs.
///
/// Treemap is [`crate::TreeLayout`] — a different encoding, not a series.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SeriesLayout {
    series: Vec<Series>,
}

impl SeriesLayout {
    /// Empty layout.
    #[must_use]
    pub fn new() -> Self {
        Self { series: Vec::new() }
    }

    /// One or more series.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidGrid`] when `series` is empty.
    pub fn try_new(series: Vec<Series>) -> Result<Self, Error> {
        if series.is_empty() {
            return Err(Error::InvalidGrid("at least one series is required"));
        }
        Ok(Self { series })
    }

    /// Series as supplied (pre-lens).
    #[must_use]
    pub fn series(&self) -> &[Series] {
        &self.series
    }

    /// Paint a timeseries on `surface` (same PNG / host contract as tables).
    ///
    /// # Errors
    ///
    /// Raster failure or empty layout.
    pub fn render(&self, surface: &Surface, request: &FrameRequest) -> Result<Frame, Error> {
        surface.render_series(self, request)
    }

    /// Scatter: same samples as [`Self::render`], unconnected markers (no polyline).
    ///
    /// # Errors
    ///
    /// Raster failure or empty layout.
    pub fn render_scatter(
        &self,
        surface: &Surface,
        request: &FrameRequest,
    ) -> Result<Frame, Error> {
        surface.render_scatter(self, request)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PlotKind {
    Line,
    Scatter,
}

pub(crate) fn render_timeseries(
    surface: &Surface,
    layout: &SeriesLayout,
    request: &FrameRequest,
) -> Result<Frame, Error> {
    render_plot(surface, layout, request, PlotKind::Line)
}

pub(crate) fn render_scatter_plot(
    surface: &Surface,
    layout: &SeriesLayout,
    request: &FrameRequest,
) -> Result<Frame, Error> {
    render_plot(surface, layout, request, PlotKind::Scatter)
}

fn render_plot(
    surface: &Surface,
    layout: &SeriesLayout,
    request: &FrameRequest,
    kind: PlotKind,
) -> Result<Frame, Error> {
    if layout.series.is_empty() {
        return Err(Error::InvalidGrid("at least one series is required"));
    }
    let viewed_series = surface.lens().apply_series(&layout.series);
    let placeholder = surface.lens().style.glyph_str();
    let Appearance {
        theme,
        type_scale: scale,
        chart: style,
    } = surface.appearance();

    let vp = request.viewport;
    let pixmap_w = vp.width.clamp(1, MAX_PIXMAP_AXIS);
    let pixmap_h = vp.height.clamp(1, MAX_PIXMAP_AXIS);
    let mut pm = Pixmap::new(pixmap_w, pixmap_h, theme.background)?;

    let right = scale.pad();
    let top: u32 = if request.caption.is_some() {
        scale.header_height()
    } else {
        scale.pad()
    };
    let bottom = scale.plot_bottom();
    let plot_y0 = top;
    let plot_h = pixmap_h.saturating_sub(top.saturating_add(bottom)).max(8);

    if let Some(caption) = &request.caption {
        pm.text_scaled(
            scale.pad(),
            scale.pixel(),
            caption,
            theme.accent,
            pixmap_w.saturating_sub(scale.pad()),
            scale,
        );
    }

    let (xmin, xmax, ymin, ymax) = bounds(&viewed_series);
    let ntick = usize::from(style.tick_count.max(2));
    let (xmin, xmax, xticks) = if style.nice_ticks {
        nice_axis(xmin, xmax, ntick)
    } else {
        (xmin, xmax, axis_ticks(xmin, xmax, ntick))
    };
    let (ymin, ymax, yticks) = if style.nice_ticks {
        nice_axis(ymin, ymax, ntick)
    } else {
        (ymin, ymax, axis_ticks(ymin, ymax, ntick))
    };

    let mut buf = String::with_capacity(16);
    let y_labels = TickLabels::for_ticks(&yticks);
    let plot_x0 = y_gutter(y_labels, &yticks, scale, pixmap_w, &mut buf);
    let plot_w = pixmap_w
        .saturating_sub(plot_x0.saturating_add(right))
        .max(8);
    let x_labels = TickLabels::for_ticks(&xticks);
    let plot_w = XAxis {
        labels: x_labels,
        ticks: &xticks,
        min: xmin,
        max: xmax,
        x0: plot_x0,
        scale,
        frame_w: pixmap_w,
    }
    .plot_width(plot_w, &mut buf);

    pm.fill_rect(plot_x0, plot_y0, plot_w, plot_h, style.plot_background);
    pm.hline(plot_x0, plot_y0, plot_w, theme.grid);
    pm.hline(
        plot_x0,
        plot_y0.saturating_add(plot_h.saturating_sub(1)),
        plot_w,
        theme.grid,
    );
    pm.vline(plot_x0, plot_y0, plot_h, theme.grid);
    pm.vline(
        plot_x0.saturating_add(plot_w.saturating_sub(1)),
        plot_y0,
        plot_h,
        theme.grid,
    );

    let mut boxes = Vec::new();

    let grid_line = theme.grid;
    for (i, t) in yticks.iter().enumerate() {
        let py = map_y(*t, ymin, ymax, plot_y0, plot_h);
        pm.hline(plot_x0, py, plot_w, grid_line);
        buf.clear();
        y_labels.write(*t, &mut buf);
        let tw = crate::font::measure(&buf, scale).saturating_add(Y_LABEL_GAP);
        let tx = plot_x0.saturating_sub(tw.min(plot_x0));
        pm.text_scaled(
            tx,
            py.saturating_sub(scale.pixel() * 3),
            &buf,
            theme.text,
            tw,
            scale,
        );
        boxes.push(CellBox {
            row_index: None,
            col_index: i as u32,
            row: RowId(0),
            col: ColumnId(i as u32),
            x: tx,
            y: py.saturating_sub(4),
            w: tw.max(8),
            h: scale.row_height().clamp(12, 16),
            header: false,
            kind: HitKind::TickY,
        });
    }
    for (i, t) in xticks.iter().enumerate() {
        let px = map_x(*t, xmin, xmax, plot_x0, plot_w);
        pm.vline(px, plot_y0, plot_h, grid_line);
        buf.clear();
        x_labels.write(*t, &mut buf);
        let measured = crate::font::measure(&buf, scale);
        let tw = measured.saturating_add(2);
        let mut tx = px.saturating_sub(tw / 2);
        // Narrowing the plot stops at a limit. A label that would still lose
        // digits moves left instead.
        let ink = measured.saturating_sub(scale.pixel());
        if tx.saturating_add(ink) > pixmap_w {
            tx = tx.min(pixmap_w.saturating_sub(measured));
        }
        let ty = plot_y0.saturating_add(plot_h).saturating_add(4);
        pm.text_scaled(tx, ty, &buf, theme.text, tw, scale);
        boxes.push(CellBox {
            row_index: None,
            col_index: i as u32,
            row: RowId(0),
            col: ColumnId(i as u32),
            x: tx,
            y: ty,
            w: tw.max(8),
            h: scale.row_height().clamp(10, 18),
            header: false,
            kind: HitKind::TickX,
        });
    }

    let baseline_y = plot_y0.saturating_add(plot_h.saturating_sub(1));
    for (si, series) in viewed_series.iter().enumerate() {
        let color = style.series[si % style.series.len()];
        let last_present = series.points.iter().rposition(|p| p.is_present());
        let mut prev: Option<(u32, u32)> = None;
        for (pi, pt) in series.points.iter().enumerate() {
            if !pt.is_present() {
                prev = None;
                continue;
            }
            // A sample with a gap on both sides has no segment to show it.
            let isolated = prev.is_none()
                && series.points.len() > 1
                && !series.points.get(pi + 1).is_some_and(|p| p.is_present());
            let px = map_x(pt.x, xmin, xmax, plot_x0, plot_w);
            let py = map_y(pt.y, ymin, ymax, plot_y0, plot_h);
            if kind == PlotKind::Line {
                if let Some((ax, ay)) = prev {
                    if style.area_fill {
                        fill_area_segment(
                            &mut pm,
                            ax,
                            ay,
                            px,
                            py,
                            baseline_y,
                            plot_x0,
                            plot_x0 + plot_w,
                            color,
                            style.area_alpha,
                        );
                    }
                    pm.stroke_aa(
                        f64::from(ax),
                        f64::from(ay),
                        f64::from(px),
                        f64::from(py),
                        color,
                        style.stroke_px,
                    );
                }
            }
            prev = Some((px, py));
            let hit_w = 8u32.max(scale.pixel() * 3);
            boxes.push(CellBox {
                row_index: Some(pi as u32),
                col_index: si as u32,
                row: RowId(pi as u32),
                col: ColumnId(series.id.0),
                x: px.saturating_sub(hit_w / 2),
                y: py.saturating_sub(hit_w / 2),
                w: hit_w,
                h: hit_w,
                header: false,
                kind: HitKind::Sample,
            });
            if kind == PlotKind::Scatter || isolated {
                let r = 2u32.max(scale.pixel());
                paint_marker(&mut pm, px, py, color, r);
            } else if matches!(style.markers, MarkerStyle::Last) && last_present == Some(pi) {
                pm.fill_rect(px.saturating_sub(2), py.saturating_sub(2), 5, 5, color);
            }
        }
        let legend_y = plot_y0.saturating_add(4);
        let legend_x = plot_x0
            .saturating_add(6)
            .saturating_add((si as u32).saturating_mul(scale.advance() * 8 + 16));
        pm.fill_rect(legend_x, legend_y, 10, 4, color);
        pm.text_scaled(
            legend_x.saturating_add(14),
            legend_y.saturating_sub(1),
            &series.name,
            theme.text,
            scale.advance() * 8,
            scale,
        );
    }

    let mut nearest: Option<(usize, usize, u32, u32, f64)> = None;
    if let Some(p) = request.pointer {
        if p.x >= plot_x0 && p.y >= plot_y0 && p.x < plot_x0 + plot_w && p.y < plot_y0 + plot_h {
            for (si, series) in viewed_series.iter().enumerate() {
                for (pi, pt) in series.points.iter().enumerate() {
                    if !pt.is_present() {
                        continue;
                    }
                    let px = map_x(pt.x, xmin, xmax, plot_x0, plot_w);
                    let py = map_y(pt.y, ymin, ymax, plot_y0, plot_h);
                    let dx = i64::from(p.x) - i64::from(px);
                    let dy = i64::from(p.y) - i64::from(py);
                    let d2 = (dx * dx + dy * dy) as f64;
                    let better = match nearest {
                        None => true,
                        Some((_, _, _, _, best)) => d2 < best,
                    };
                    if better {
                        nearest = Some((si, pi, px, py, d2));
                    }
                }
            }
        }
    }

    if let Some((_, _, px, py, _)) = nearest {
        pm.stroke_aa(
            f64::from(px),
            f64::from(plot_y0),
            f64::from(px),
            f64::from(plot_y0 + plot_h),
            theme.crosshair,
            1,
        );
        pm.stroke_aa(
            f64::from(plot_x0),
            f64::from(py),
            f64::from(plot_x0 + plot_w),
            f64::from(py),
            theme.crosshair,
            1,
        );
        if matches!(style.markers, MarkerStyle::Hover | MarkerStyle::Last) {
            pm.fill_rect(
                px.saturating_sub(3),
                py.saturating_sub(3),
                7,
                7,
                theme.crosshair,
            );
        }
    }

    let hits = HitMap { boxes };
    let tooltip_png = match (request.pointer, nearest) {
        (Some(_), Some((si, pi, _, _, _))) => {
            series_tooltip(&viewed_series, si, pi, placeholder, theme, scale)?
        }
        _ => None,
    };

    let viewed = series_to_grid(&viewed_series)?;
    let n = viewed.rows.len() as u32;
    let host = series_host(surface, request, &viewed_series);

    let png = pm.to_png()?;
    Ok(Frame {
        png,
        hits,
        host,
        tooltip_png,
        viewed,
        content_width: pixmap_w,
        content_height: pixmap_h,
        visible_row_start: 0,
        visible_row_end: n,
    })
}

/// Space between a Y label and the plot, in pixels.
const Y_LABEL_GAP: u32 = 4;

/// Left edge of the plot: room for the widest Y label.
///
/// Never narrower than [`TypeScale::plot_left`], so axes with ordinary labels
/// keep their layout. The gutter stops growing at half the frame, which leaves
/// a readable plot; a label wider than that still runs into it uncut, because a
/// number with digits missing would read as a different number.
fn y_gutter(
    labels: TickLabels,
    ticks: &[f64],
    scale: TypeScale,
    frame_w: u32,
    buf: &mut String,
) -> u32 {
    let mut widest = 0;
    for t in ticks {
        buf.clear();
        labels.write(*t, buf);
        widest = widest.max(crate::font::measure(buf, scale));
    }
    let min = scale.plot_left();
    widest.saturating_add(Y_LABEL_GAP).min(frame_w / 2).max(min)
}

/// The X axis, before painting: used to make room for its labels.
struct XAxis<'a> {
    labels: TickLabels,
    ticks: &'a [f64],
    min: f64,
    max: f64,
    x0: u32,
    scale: TypeScale,
    frame_w: u32,
}

impl XAxis<'_> {
    /// Plot width with room on the right for the X labels.
    ///
    /// Unchanged when every label's pixels fit, so short labels keep their
    /// layout. Otherwise the plot ends further left by as little as needed,
    /// which keeps each label centred under its tick. The plot never gets
    /// narrower than half its original width (or 8 pixels).
    fn plot_width(&self, plot_w: u32, buf: &mut String) -> u32 {
        let start = |t: f64, w: u32, measured: u32| {
            map_x(t, self.min, self.max, self.x0, w).saturating_sub(measured.saturating_add(2) / 2)
        };
        let clipped = self.ticks.iter().any(|&t| {
            buf.clear();
            self.labels.write(t, buf);
            let measured = crate::font::measure(buf, self.scale);
            let ink = measured.saturating_sub(self.scale.pixel());
            start(t, plot_w, measured).saturating_add(ink) > self.frame_w
        });
        if !clipped {
            return plot_w;
        }
        let min_w = (plot_w - plot_w / 2).max(8).min(plot_w);
        let mut width = plot_w;
        for &t in self.ticks {
            buf.clear();
            self.labels.write(t, buf);
            let measured = crate::font::measure(buf, self.scale);
            // Keep the whole label box inside, which leaves a small margin.
            let box_w = measured.saturating_add(2).max(8);
            let fits = |w: u32| start(t, w, measured).saturating_add(box_w) <= self.frame_w;
            if fits(width) {
                continue;
            }
            if !fits(min_w) {
                width = min_w;
                break;
            }
            // Ticks only move left as the plot narrows: binary search for the
            // widest plot that fits this label.
            let mut lo = min_w;
            let mut hi = width;
            while hi - lo > 1 {
                let mid = lo + (hi - lo) / 2;
                if fits(mid) {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            width = lo;
        }
        width
    }
}

fn series_tooltip(
    series: &[Series],
    si: usize,
    pi: usize,
    placeholder: &str,
    theme: crate::theme::Theme,
    scale: TypeScale,
) -> Result<Option<Vec<u8>>, Error> {
    let Some(s) = series.get(si) else {
        return Ok(None);
    };
    let Some(pt) = s.points.get(pi) else {
        return Ok(None);
    };
    let mut label = String::new();
    label.push_str(&s.name);
    label.push_str(": ");
    fmt_num(pt.y, &mut label);
    if s.points.is_empty() {
        label.push_str(placeholder);
    }
    let tw = crate::font::measure(&label, scale)
        .saturating_add(16)
        .max(48);
    let th = scale.row_height().saturating_add(6).max(22);
    let mut pm = Pixmap::new(tw.max(40), th, theme.tooltip)?;
    pm.fill_rect(0, 0, pm.width(), 1, theme.accent);
    pm.text_scaled(
        6,
        scale.pixel() * 2,
        &label,
        theme.text,
        pm.width().saturating_sub(8),
        scale,
    );
    Ok(Some(pm.to_png()?))
}

fn series_host(surface: &Surface, request: &FrameRequest, series: &[Series]) -> HostProjection {
    if surface.mode().is_sealed() {
        return HostProjection::sealed();
    }
    let mut text_nodes = Vec::new();
    if let Some(caption) = &request.caption {
        text_nodes.push(HostText {
            kind: "caption",
            text: caption.clone(),
        });
    }
    let mut tsv = String::from("series\tx\ty\n");
    for s in series {
        for p in &s.points {
            push_tsv_field(&mut tsv, &s.name);
            tsv.push('\t');
            fmt_num(p.x, &mut tsv);
            tsv.push('\t');
            fmt_num(p.y, &mut tsv);
            tsv.push('\n');
        }
    }
    HostProjection {
        text_nodes,
        clipboard: Some(ClipboardPayload::Tsv(tsv)),
    }
}

fn series_to_grid(series: &[Series]) -> Result<Grid, Error> {
    let columns = vec![
        Column::new(0, "series"),
        Column::new(1, "x"),
        Column::new(2, "y"),
    ];
    let mut rows = Vec::new();
    let mut id = 0u32;
    for s in series {
        for p in &s.points {
            let mut xs = String::new();
            let mut ys = String::new();
            fmt_num(p.x, &mut xs);
            fmt_num(p.y, &mut ys);
            rows.push(Row::new(
                id,
                vec![
                    CellValue::text(s.name.clone()),
                    CellValue::text(xs),
                    CellValue::text(ys),
                ],
            ));
            id += 1;
        }
    }
    if rows.is_empty() {
        rows.push(Row::new(
            0,
            vec![
                CellValue::Redacted,
                CellValue::Redacted,
                CellValue::Redacted,
            ],
        ));
    }
    Grid::try_new(columns, rows)
}

fn bounds(series: &[Series]) -> (f64, f64, f64, f64) {
    let mut xmin = f64::INFINITY;
    let mut xmax = f64::NEG_INFINITY;
    let mut ymin = f64::INFINITY;
    let mut ymax = f64::NEG_INFINITY;
    for s in series {
        for p in s.points.iter().filter(|p| p.is_present()) {
            xmin = xmin.min(p.x);
            xmax = xmax.max(p.x);
            ymin = ymin.min(p.y);
            ymax = ymax.max(p.y);
        }
    }
    if !xmin.is_finite() {
        return (0.0, 1.0, 0.0, 1.0);
    }
    if is_flat(xmin, xmax) {
        xmax = flat_top(xmin);
    }
    if is_flat(ymin, ymax) {
        ymax = flat_top(ymin);
    }
    (xmin, xmax, ymin, ymax)
}

/// Whether `min..max` has no spread worth drawing.
///
/// The limit is `1e-9` of the values' own size, capped at the historical
/// `1e-9`, so a span such as `1e-10..5e-10` is drawn as a span rather than as
/// one flat value, while ordinary axes keep their old threshold.
fn is_flat(min: f64, max: f64) -> bool {
    let span = max - min;
    let size = min.abs().max(max.abs());
    span == 0.0 || span < 1e-9 * size.min(1.0)
}

/// Upper end of the axis for data that all sits at `v`.
///
/// One unit above `v`, as before, unless that would swamp `v` (below `1e-9`)
/// or leave tick steps below the gap between neighbouring `f64` values (large
/// `v`, where adding `1` does nothing or less than a tick step). Then the axis
/// extends by the larger of `|v|` and sixteen gaps between neighbouring `f64` values.
fn flat_top(v: f64) -> f64 {
    let size = v.abs();
    let unit_top = v + 1.0;
    let gap = spacing(v);
    if size > 0.0 && (size < 1e-9 || (unit_top - v) * 0.2 < gap) {
        let pad = size.max(gap * 16.0);
        if v + pad > v && (v + pad).is_finite() {
            return v + pad;
        }
    }
    unit_top
}

/// Gap between `v` and the next `f64` away from zero, for finite `v`.
fn spacing(v: f64) -> f64 {
    let a = v.abs();
    if a == 0.0 {
        return f64::from_bits(1);
    }
    if !a.is_finite() {
        return f64::INFINITY;
    }
    f64::from_bits(a.to_bits() + 1) - a
}

fn axis_ticks(min: f64, max: f64, n: usize) -> Vec<f64> {
    let n = n.max(2);
    let span = max - min;
    (0..n)
        .map(|i| min + span * (i as f64) / ((n - 1) as f64))
        .collect()
}

fn nice_num(x: f64, round: bool) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 1.0;
    }
    let exp = x.log10().floor();
    let f = x / 10f64.powf(exp);
    let nf = if round {
        if f < 1.5 {
            1.0
        } else if f < 3.0 {
            2.0
        } else if f < 7.0 {
            5.0
        } else {
            10.0
        }
    } else if f <= 1.0 {
        1.0
    } else if f <= 2.0 {
        2.0
    } else if f <= 5.0 {
        5.0
    } else {
        10.0
    };
    nf * 10f64.powf(exp)
}

fn nice_axis(min: f64, max: f64, ntick: usize) -> (f64, f64, Vec<f64>) {
    let ntick = ntick.max(2);
    let range = nice_num(max - min, false);
    // No absolute floor: a floor of `1e-9` flattened axes whose whole span is
    // smaller than that. `nice_num` already returns a positive step.
    let step = nice_num(range / (ntick as f64 - 1.0), true);
    let lo = (min / step).floor() * step;
    let hi = (max / step).ceil() * step;
    let mut ticks = Vec::new();
    let mut x = lo;
    let mut guard = 0u32;
    while x <= hi + step * 0.5 && guard < 32 {
        ticks.push(x);
        x += step;
        guard += 1;
    }
    if ticks.len() < 2 {
        ticks = axis_ticks(min, max, ntick);
        return (min, max, ticks);
    }
    (lo, hi, ticks)
}

#[allow(clippy::too_many_arguments)]
fn fill_area_segment(
    pm: &mut Pixmap,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    baseline: u32,
    clip_l: u32,
    clip_r: u32,
    color: crate::theme::Rgb,
    alpha: u8,
) {
    let (xa, xb, ya, yb) = if x0 <= x1 {
        (x0, x1, y0, y1)
    } else {
        (x1, x0, y1, y0)
    };
    if xb == xa {
        return;
    }
    let dx = f64::from(xb - xa);
    for x in xa..=xb {
        if x < clip_l || x >= clip_r {
            continue;
        }
        let t = f64::from(x - xa) / dx;
        let y = (f64::from(ya) + (f64::from(yb) - f64::from(ya)) * t) as u32;
        let (top, bot) = if y < baseline {
            (y, baseline)
        } else {
            (baseline, y)
        };
        for yy in top..=bot {
            pm.blend(x, yy, color, alpha);
        }
    }
}

fn map_x(x: f64, xmin: f64, xmax: f64, x0: u32, w: u32) -> u32 {
    let t = ((x - xmin) / (xmax - xmin)).clamp(0.0, 1.0);
    x0 + ((t * f64::from(w.saturating_sub(1))) as u32)
}

fn map_y(y: f64, ymin: f64, ymax: f64, y0: u32, h: u32) -> u32 {
    let t = ((y - ymin) / (ymax - ymin)).clamp(0.0, 1.0);
    y0 + (((1.0 - t) * f64::from(h.saturating_sub(1))) as u32)
}

fn paint_marker(pm: &mut Pixmap, px: u32, py: u32, color: crate::theme::Rgb, r: u32) {
    let d = r.saturating_mul(2).saturating_add(1);
    pm.fill_rect(px.saturating_sub(r), py.saturating_sub(r), d, d, color);
}

/// Largest magnitude (exclusive) that `"{:.2}"` can round to zero.
const TWO_DECIMAL_ZERO_LIMIT: f64 = 0.005;
/// Below this magnitude, fixed notation needs more than
/// [`MAX_SMALL_DECIMALS`] places, so scientific notation is used instead.
const SCIENTIFIC_BELOW: f64 = 1e-6;
/// Most fraction digits used for small values in fixed notation.
const MAX_SMALL_DECIMALS: usize = 8;

/// Format a chart / treemap number for glyph painting and copyable TSV.
///
/// Two decimals with trailing zeros trimmed, except that a nonzero value that
/// would round to `0` keeps enough fraction digits to stay nonzero (at most
/// eight), and magnitudes below `1e-6` use scientific notation (`2.5e-7`).
pub(crate) fn fmt_num(v: f64, out: &mut String) {
    use std::fmt::Write as _;
    let start = out.len();
    let a = v.abs();
    if v.is_finite() && v != 0.0 && a < TWO_DECIMAL_ZERO_LIMIT {
        if a < SCIENTIFIC_BELOW {
            let _ = write!(out, "{v:e}");
        } else {
            // Enough digits for two significant digits; a >= 1e-6 keeps this <= 8.
            let leading_zeros = (-a.log10()).floor().max(0.0) as usize;
            let decimals = leading_zeros.saturating_add(2).min(MAX_SMALL_DECIMALS);
            let _ = write!(out, "{v:.decimals$}");
            trim_fraction_zeros(out, start);
        }
        return;
    }
    let _ = write!(out, "{v:.2}");
    trim_fraction_zeros(out, start);
}

/// How to write the tick labels of one axis.
///
/// The precision comes from the tick *step*, not from each value, so every
/// label on an axis is written to the same accuracy and neighbouring ticks stay
/// distinguishable: `1.102, 1.104` instead of `1.1, 1.1`.
#[derive(Debug, Clone, Copy)]
struct TickLabels {
    step: f64,
    decimals: usize,
    scientific: bool,
}

impl TickLabels {
    /// `ticks` must be evenly spaced and ascending, as `nice_axis` and
    /// `axis_ticks` return them.
    fn for_ticks(ticks: &[f64]) -> Self {
        let (first, last) = match (ticks.first(), ticks.last()) {
            (Some(a), Some(b)) => (*a, *b),
            _ => (0.0, 0.0),
        };
        let step = (last - first) / ticks.len().saturating_sub(1).max(1) as f64;
        let decimals = if step > 0.0 && step.is_finite() {
            // Two significant digits of the step; trailing zeros are trimmed.
            ((-step.log10()).floor().max(0.0) as usize).saturating_add(2)
        } else {
            2
        };
        Self {
            step,
            decimals,
            scientific: first.abs().max(last.abs()) < SCIENTIFIC_BELOW,
        }
    }

    /// Append the label for `tick`.
    fn write(self, tick: f64, out: &mut String) {
        use std::fmt::Write as _;
        // Ticks are built by repeated addition, so the one at zero can come out
        // as something like `2.8e-17`.
        if tick.abs() < self.step * 1e-6 {
            out.push('0');
            return;
        }
        if self.scientific {
            // Round the mantissa where the step's own digits end.
            let above_step = (tick.abs() / self.step).log10().ceil().max(0.0) as usize;
            let start = out.len();
            let _ = write!(out, "{tick:.*e}", above_step.saturating_add(1));
            if let Some(e) = out[start..].find('e').map(|i| start + i) {
                let kept = out[start..e]
                    .trim_end_matches('0')
                    .trim_end_matches('.')
                    .len();
                out.replace_range(start + kept..e, "");
            }
            return;
        }
        // A tick far smaller than the step could round to "0" here (only without
        // `nice_ticks`), so it keeps its own digits.
        if self.decimals <= 2 || tick.abs() < self.step * 0.05 {
            fmt_num(tick, out);
            return;
        }
        let start = out.len();
        let _ = write!(out, "{tick:.*}", self.decimals);
        trim_fraction_zeros(out, start);
    }
}

/// Strip trailing fraction zeros (and a bare trailing `.`) from the number
/// appended at `start`. Whole numbers without a `.` are left alone.
fn trim_fraction_zeros(out: &mut String, start: usize) {
    if !out[start..].contains('.') {
        return;
    }
    while out.len() > start && out.ends_with('0') {
        out.pop();
    }
    if out.len() > start && out.ends_with('.') {
        out.pop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fmt(v: f64) -> String {
        let mut s = String::new();
        fmt_num(v, &mut s);
        s
    }

    #[test]
    fn fmt_num_keeps_two_decimal_style_for_ordinary_values() {
        for (v, want) in [
            (0.0, "0"),
            (-0.0, "-0"),
            (1.0, "1"),
            (49.0, "49"),
            (12.37, "12.37"),
            (0.5, "0.5"),
            (0.25, "0.25"),
            (0.125, "0.12"),
            (0.01, "0.01"),
            (0.005, "0.01"),
            (-2.5, "-2.5"),
            (1234.5678, "1234.57"),
        ] {
            assert_eq!(fmt(v), want, "{v:?}");
        }
        assert_eq!(fmt(f64::NAN), "NaN");
        assert_eq!(fmt(f64::INFINITY), "inf");
    }

    #[test]
    fn fmt_num_never_rounds_nonzero_small_values_to_zero() {
        for (v, want) in [
            (0.0049, "0.0049"),
            (0.004, "0.004"),
            (0.0012, "0.0012"),
            (-0.002, "-0.002"),
            (0.00025, "0.00025"),
            (0.000012, "0.000012"),
            (1e-6, "0.000001"),
            (2.5e-7, "2.5e-7"),
            (-1.5e-10, "-1.5e-10"),
            (5e-324, "5e-324"),
        ] {
            let got = fmt(v);
            assert_eq!(got, want, "{v:?}");
            assert_ne!(got.parse::<f64>().unwrap_or(0.0), 0.0, "{v:?} -> {got:?}");
        }
    }

    fn nice_labels(min: f64, max: f64) -> Vec<String> {
        labels(&nice_axis(min, max, 5).2)
    }

    fn labels(ticks: &[f64]) -> Vec<String> {
        let format = TickLabels::for_ticks(ticks);
        ticks
            .iter()
            .map(|t| {
                let mut s = String::new();
                format.write(*t, &mut s);
                s
            })
            .collect()
    }

    #[test]
    fn tick_labels_follow_the_step_on_a_narrow_axis() {
        assert_eq!(
            nice_labels(1.1012, 1.1078),
            ["1.1", "1.102", "1.104", "1.106", "1.108"]
        );
        assert_eq!(
            nice_labels(0.001, 0.005),
            ["0.001", "0.002", "0.003", "0.004", "0.005"]
        );
        assert_eq!(
            nice_labels(-0.012, 0.006),
            ["-0.015", "-0.01", "-0.005", "0", "0.005", "0.01"]
        );
    }

    #[test]
    fn tick_at_zero_is_labelled_zero() {
        // -0.6 + 0.2 + 0.2 + 0.2 is not exactly zero in f64.
        for (min, max) in [(-0.6, 0.2), (-0.3, 0.1), (-0.7, 0.7), (-0.06, 0.02)] {
            let got = nice_labels(min, max);
            assert!(got.iter().any(|l| l == "0"), "{min}..{max}: {got:?}");
            assert!(got.iter().all(|l| l.len() <= 5), "{min}..{max}: {got:?}");
        }
        assert_eq!(labels(&[-0.0, 1.0, 2.0]), ["0", "1", "2"]);
    }

    #[test]
    fn tick_labels_on_a_tiny_axis_stay_scientific_and_short() {
        assert_eq!(
            nice_labels(0.0, 8e-8),
            ["0", "2e-8", "4e-8", "6e-8", "8e-8"]
        );
        assert_eq!(
            nice_labels(1e-7, 1.2e-7),
            ["1e-7", "1.05e-7", "1.1e-7", "1.15e-7", "1.2e-7"]
        );
    }

    #[test]
    fn ordinary_tick_labels_are_unchanged() {
        assert_eq!(nice_labels(3.0, 58.0), ["0", "20", "40", "60"]);
        assert_eq!(
            nice_labels(0.0, 1.0),
            ["0", "0.2", "0.4", "0.6", "0.8", "1"]
        );
        assert_eq!(
            nice_labels(12.31, 12.38),
            ["12.3", "12.32", "12.34", "12.36", "12.38"]
        );
        // Uneven steps from `nice_ticks: false` keep the two-decimal style.
        assert_eq!(labels(&axis_ticks(0.0, 1.0, 4)), ["0", "0.33", "0.67", "1"]);
        // A small nonzero first tick must not read as zero.
        assert_eq!(labels(&axis_ticks(0.003, 1.0, 2)), ["0.003", "1"]);
        assert_eq!(
            labels(&axis_ticks(0.00004, 0.00204, 2)),
            ["0.00004", "0.002"]
        );
    }

    #[test]
    fn nice_tick_labels_are_distinct_and_accurate() {
        for base in [0.0, -1.0, 1.1, 99.99, 1234.5] {
            for exp in -7..4 {
                for mantissa in [1.0, 1.7, 2.3, 4.2, 6.6, 9.1] {
                    let span = mantissa * 10f64.powi(exp);
                    let ticks = nice_axis(base, base + span, 5).2;
                    let step = ticks[1] - ticks[0];
                    let got = labels(&ticks);
                    for (i, (tick, label)) in ticks.iter().zip(&got).enumerate() {
                        let read: f64 = label.parse().expect("label is a number");
                        assert!(
                            (read - tick).abs() < step * 0.01,
                            "{base}+{span}: tick {tick:?} labelled {label:?}"
                        );
                        assert!(!got[..i].contains(label), "{base}+{span}: {got:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn fmt_num_appends_without_touching_prefix() {
        let mut s = String::from("rate.v0: ");
        fmt_num(3.5, &mut s);
        assert_eq!(s, "rate.v0: 3.5");
        let mut s = String::from("10");
        fmt_num(20.0, &mut s);
        assert_eq!(s, "1020");
    }
    /// Decoded RGB rows of a frame, without PNG filter bytes.
    fn frame_rgb(frame: &Frame) -> Vec<u8> {
        let mut z = Vec::new();
        let mut i = 8;
        while i + 12 <= frame.png.len() {
            let len = u32::from_be_bytes(frame.png[i..i + 4].try_into().unwrap()) as usize;
            if &frame.png[i + 4..i + 8] == b"IDAT" {
                z.extend_from_slice(&frame.png[i + 8..i + 8 + len]);
            }
            i += len + 12;
        }
        let raw = crate::deflate::zlib_inflate(&z).unwrap();
        raw.chunks_exact(frame.content_width as usize * 3 + 1)
            .flat_map(|row| row[1..].iter().copied())
            .collect()
    }

    #[test]
    fn last_x_label_paints_every_digit() {
        for look in [
            Appearance::compact(),
            Appearance::large(),
            Appearance::xlarge(),
        ] {
            for scatter in [false, true] {
                // Wide enough to keep the label centred, and narrow enough to
                // need the label itself to move left.
                for factor in [2, 1] {
                    let scale = look.type_scale;
                    let width = if factor == 2 {
                        400 * scale.pixel()
                    } else {
                        scale.plot_left() + 40
                    };
                    let layout = SeriesLayout::try_new(vec![Series::new(
                        0,
                        "s",
                        vec![
                            SeriesPoint::new(-5000.0, 1.0),
                            SeriesPoint::new(-1000.0, 4.0),
                        ],
                    )])
                    .unwrap();
                    let mut surface =
                        Surface::new(crate::SurfaceMode::Sealed, crate::LicenseLens::open());
                    surface.set_appearance(look);
                    let request = FrameRequest::full(crate::Viewport::window(width, 260));
                    let frame = if scatter {
                        surface.render_scatter(&layout, &request)
                    } else {
                        surface.render_series(&layout, &request)
                    }
                    .unwrap();

                    let b = *frame
                        .hits
                        .boxes
                        .iter()
                        .rev()
                        .find(|b| b.kind == HitKind::TickX)
                        .unwrap();
                    let theme = look.theme;
                    let label = "-1000";
                    let label_w = crate::font::measure(label, scale);
                    let mut expected =
                        Pixmap::new(label_w, 7 * scale.pixel(), theme.background).unwrap();
                    expected.text_scaled(0, 0, label, theme.text, label_w, scale);
                    let rgb = frame_rgb(&frame);
                    assert!(
                        b.x + label_w - scale.pixel() <= width,
                        "{scale:?}, scatter {scatter}, width {width}: label box ends outside"
                    );
                    for y in 0..expected.height() {
                        for x in 0..label_w - scale.pixel() {
                            let i = ((b.y + y) * width + b.x + x) as usize * 3;
                            let want = expected.get(x, y).unwrap();
                            let got = &rgb[i..i + 3];
                            if factor == 2 {
                                assert_eq!(
                                    got,
                                    &[want.r, want.g, want.b],
                                    "{scale:?}, scatter {scatter}, width {width}: pixel {x},{y}"
                                );
                            } else if want == theme.text {
                                // Neighbouring labels overlap on a frame this
                                // narrow, but every digit is still painted.
                                assert_eq!(
                                    got,
                                    &[want.r, want.g, want.b],
                                    "{scale:?}, scatter {scatter}, width {width}: pixel {x},{y}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}
