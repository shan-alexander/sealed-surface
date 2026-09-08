//! Optional look: type scale, chart style, composed appearance.
//!
//! [`Appearance::default`] is the 0.3 product look. [`TypeScale::compact`]
//! restores 0.2.0 table metrics (5×7, row 18).

use crate::theme::{Rgb, Theme};

/// Glyph size and cell metrics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum TypeScale {
    /// 5×7, row 18 — pixel-identical to 0.2.0.
    Compact,
    /// 5×7 at 2× (10×14). Default.
    #[default]
    Comfortable,
    /// 5×7 at 3× (15×21).
    Large,
}

impl TypeScale {
    /// 0.2.0 metrics.
    #[must_use]
    pub const fn compact() -> Self {
        Self::Compact
    }

    /// Default readable scale.
    #[must_use]
    pub const fn comfortable() -> Self {
        Self::Comfortable
    }

    /// Extra-large glyphs.
    #[must_use]
    pub const fn large() -> Self {
        Self::Large
    }

    /// Integer scale of the 5×7 atlas.
    #[must_use]
    pub const fn pixel(self) -> u32 {
        match self {
            Self::Compact => 1,
            Self::Comfortable => 2,
            Self::Large => 3,
        }
    }

    /// Advance including 1px (× scale) gap.
    #[must_use]
    pub const fn advance(self) -> u32 {
        6 * self.pixel()
    }

    /// Body row height.
    #[must_use]
    pub const fn row_height(self) -> u32 {
        match self {
            Self::Compact => 18,
            Self::Comfortable => 28,
            Self::Large => 40,
        }
    }

    /// Sticky header height.
    #[must_use]
    pub const fn header_height(self) -> u32 {
        match self {
            Self::Compact => 20,
            Self::Comfortable => 32,
            Self::Large => 44,
        }
    }

    /// Outer padding.
    #[must_use]
    pub const fn pad(self) -> u32 {
        match self {
            Self::Compact => 8,
            Self::Comfortable => 12,
            Self::Large => 16,
        }
    }

    /// Horizontal cell padding.
    #[must_use]
    pub const fn cell_pad_x(self) -> u32 {
        match self {
            Self::Compact => 8,
            Self::Comfortable => 12,
            Self::Large => 16,
        }
    }

    /// Auto column min width.
    #[must_use]
    pub const fn min_col(self) -> u32 {
        match self {
            Self::Compact => 56,
            Self::Comfortable => 88,
            Self::Large => 120,
        }
    }

    /// Auto column max width.
    #[must_use]
    pub const fn max_col(self) -> u32 {
        match self {
            Self::Compact => 240,
            Self::Comfortable => 360,
            Self::Large => 480,
        }
    }

    /// Y-axis label gutter for charts.
    #[must_use]
    pub const fn plot_left(self) -> u32 {
        self.advance().saturating_mul(7).saturating_add(self.pad())
    }

    /// X-axis label band.
    #[must_use]
    pub const fn plot_bottom(self) -> u32 {
        self.row_height().saturating_add(4)
    }
}

/// Where to draw series markers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum MarkerStyle {
    /// No vertex dots.
    None,
    /// Last sample only.
    Last,
    /// Hovered / nearest sample (default).
    #[default]
    Hover,
}

/// Timeseries look. Independent of table metrics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct ChartStyle {
    /// Polyline thickness in pixels (1–4). Default 2.
    pub stroke_px: u8,
    /// Fill under the line.
    pub area_fill: bool,
    /// Area blend 0–255 against the plot background.
    pub area_alpha: u8,
    /// Target tick count (nice numbers may differ).
    pub tick_count: u8,
    /// 1–2–5 × 10^n ticks.
    pub nice_ticks: bool,
    /// Up to four series colors.
    pub series: [Rgb; 4],
    /// Plot well (distinct from page background).
    pub plot_background: Rgb,
    /// Vertex markers.
    pub markers: MarkerStyle,
}

impl Default for ChartStyle {
    fn default() -> Self {
        Self::from_theme(&Theme::default())
    }
}

impl ChartStyle {
    /// Derive a chart style from a theme (plot well + series palette).
    #[must_use]
    pub fn from_theme(theme: &Theme) -> Self {
        Self {
            stroke_px: 2,
            area_fill: true,
            area_alpha: 48,
            tick_count: 5,
            nice_ticks: true,
            series: [
                theme.series,
                Rgb::new(0x3e, 0xc8, 0xbf),
                theme.crosshair,
                Rgb::new(0xc0, 0x84, 0xfc),
            ],
            plot_background: Rgb::new(
                theme.background.r.saturating_add(14),
                theme.background.g.saturating_add(16),
                theme.background.b.saturating_add(22),
            ),
            markers: MarkerStyle::Hover,
        }
    }
}

/// Full look. Default is comfortable type + dark high-readability theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Appearance {
    /// Colors.
    pub theme: Theme,
    /// Glyph / cell metrics.
    pub type_scale: TypeScale,
    /// Timeseries stroke/fill/ticks.
    pub chart: ChartStyle,
}

impl Default for Appearance {
    fn default() -> Self {
        let theme = Theme::default();
        Self {
            chart: ChartStyle::from_theme(&theme),
            theme,
            type_scale: TypeScale::Comfortable,
        }
    }
}

impl Appearance {
    /// 0.2.0 pixel metrics, current default palette.
    #[must_use]
    pub fn compact() -> Self {
        Self {
            type_scale: TypeScale::Compact,
            ..Self::default()
        }
    }

    /// Light page, dark text.
    #[must_use]
    pub fn light() -> Self {
        let theme = Theme::light();
        Self {
            chart: ChartStyle::from_theme(&theme),
            theme,
            type_scale: TypeScale::Comfortable,
        }
    }

    /// Near-max contrast (dark).
    #[must_use]
    pub fn high_contrast() -> Self {
        let theme = Theme::high_contrast();
        Self {
            chart: ChartStyle::from_theme(&theme),
            theme,
            type_scale: TypeScale::Comfortable,
        }
    }

    /// Large glyphs, default dark theme.
    #[must_use]
    pub fn large() -> Self {
        Self {
            type_scale: TypeScale::Large,
            ..Self::default()
        }
    }
}
