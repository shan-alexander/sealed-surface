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
        Self {
            background: Rgb::new(0x0b, 0x0d, 0x10),
            header: Rgb::new(0x1c, 0x22, 0x30),
            grid: Rgb::new(0x2a, 0x31, 0x40),
            text: Rgb::new(0xe8, 0xee, 0xf7),
            redacted: Rgb::new(0x24, 0x28, 0x32),
            redacted_text: Rgb::new(0x6a, 0x73, 0x84),
            hover: Rgb::new(0x24, 0x30, 0x44),
            accent: Rgb::new(0x3d, 0x9e, 0xff),
            tooltip: Rgb::new(0x14, 0x18, 0x1f),
            series: Rgb::new(0x3d, 0x9e, 0xff),
            crosshair: Rgb::new(0xf0, 0x8c, 0x00),
        }
    }
}
