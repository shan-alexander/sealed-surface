//! Chart layouts share the sealed painter. v0 is a reservation.

use crate::error::Error;
use crate::surface::{Frame, FrameRequest};

/// Identifier for a series. Opaque to the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SeriesId(pub u32);

/// One point in a future timeseries / scatter layout.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeriesPoint {
    /// Independent axis.
    pub x: f64,
    /// Dependent axis.
    pub y: f64,
}

/// Placeholder so hosts can depend on `sealed_surface::chart` now.
#[derive(Debug, Clone, Default)]
pub struct SeriesLayout;

impl SeriesLayout {
    /// Timeseries / scatter paint. Not implemented in v0.
    ///
    /// # Errors
    ///
    /// Always [`Error::UnsupportedLayout`].
    pub fn render(&self, _request: &FrameRequest) -> Result<Frame, Error> {
        Err(Error::UnsupportedLayout("series"))
    }
}
