//! Palette. Default is a dark dashboard (obsidian + electric blue).

/// RGB888 color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
}

impl Rgb {
    /// Construct.
    #[must_use]
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// `self * (255-a)/255 + other * a/255`.
    #[must_use]
    pub fn mix(self, other: Self, a: u8) -> Self {
        let ia = 255u16.saturating_sub(u16::from(a));
        let aa = u16::from(a);
        Self {
            r: ((u16::from(self.r) * ia + u16::from(other.r) * aa) / 255) as u8,
            g: ((u16::from(self.g) * ia + u16::from(other.g) * aa) / 255) as u8,
            b: ((u16::from(self.b) * ia + u16::from(other.b) * aa) / 255) as u8,
        }
    }
}

/// Surface colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Theme {
    /// Page fill.
    pub background: Rgb,
    /// Header fill.
    pub header: Rgb,
    /// Grid lines.
    pub grid: Rgb,
    /// Licensed cell text.
    pub text: Rgb,
    /// Redacted fill.
    pub redacted: Rgb,
    /// Redacted glyphs.
    pub redacted_text: Rgb,
    /// Hover fill.
    pub hover: Rgb,
    /// Header text / accent.
    pub accent: Rgb,
    /// Tooltip fill.
    pub tooltip: Rgb,
    /// Timeseries polyline.
    pub series: Rgb,
    /// Crosshair lines.
    pub crosshair: Rgb,
}

impl Default for Theme {
    fn default() -> Self {
        Self::dark()
    }
}

impl Theme {
    /// Dark dashboard, higher contrast than 0.2.0.
    #[must_use]
    pub const fn dark() -> Self {
        Self {
            background: Rgb::new(0x0e, 0x11, 0x16),
            header: Rgb::new(0x1a, 0x22, 0x2e),
            grid: Rgb::new(0x3a, 0x46, 0x5a),
            text: Rgb::new(0xf2, 0xf6, 0xfc),
            redacted: Rgb::new(0x24, 0x28, 0x32),
            redacted_text: Rgb::new(0x8a, 0x93, 0xa4),
            hover: Rgb::new(0x28, 0x36, 0x4c),
            accent: Rgb::new(0x5a, 0xb4, 0xff),
            tooltip: Rgb::new(0x12, 0x16, 0x1e),
            series: Rgb::new(0x5a, 0xb4, 0xff),
            crosshair: Rgb::new(0xff, 0xa8, 0x2e),
        }
    }

    /// Light page.
    #[must_use]
    pub const fn light() -> Self {
        Self {
            background: Rgb::new(0xf4, 0xf6, 0xfa),
            header: Rgb::new(0xe4, 0xea, 0xf2),
            grid: Rgb::new(0xb8, 0xc2, 0xd0),
            text: Rgb::new(0x12, 0x16, 0x1c),
            redacted: Rgb::new(0xdc, 0xe0, 0xe8),
            redacted_text: Rgb::new(0x6a, 0x73, 0x84),
            hover: Rgb::new(0xd4, 0xe4, 0xf8),
            accent: Rgb::new(0x0b, 0x5c, 0xcf),
            tooltip: Rgb::new(0xff, 0xff, 0xff),
            series: Rgb::new(0x0b, 0x5c, 0xcf),
            crosshair: Rgb::new(0xc4, 0x5c, 0x00),
        }
    }

    /// Dark, near-white text, strong grid.
    #[must_use]
    pub const fn high_contrast() -> Self {
        Self {
            background: Rgb::new(0x00, 0x00, 0x00),
            header: Rgb::new(0x1a, 0x1a, 0x1a),
            grid: Rgb::new(0x88, 0x88, 0x88),
            text: Rgb::new(0xff, 0xff, 0xff),
            redacted: Rgb::new(0x33, 0x33, 0x33),
            redacted_text: Rgb::new(0xaa, 0xaa, 0xaa),
            hover: Rgb::new(0x33, 0x33, 0x55),
            accent: Rgb::new(0x66, 0xcc, 0xff),
            tooltip: Rgb::new(0x00, 0x00, 0x00),
            series: Rgb::new(0x66, 0xff, 0x66),
            crosshair: Rgb::new(0xff, 0xee, 0x00),
        }
    }
}
