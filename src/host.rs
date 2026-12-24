//! What the host is allowed to put in HTML / clipboard.

/// One host-visible string. Must not be a cell datum in sealed mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostText {
    /// Role for audits (`caption`, `inspect`).
    pub kind: &'static str,
    /// Unicode the host may emit.
    pub text: String,
}

/// Clipboard payload produced only in copyable mode.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ClipboardPayload {
    /// Nothing.
    None,
    /// Tab-separated viewport including headers.
    ///
    /// One record per line, one tab between fields. A field that contains a
    /// tab, line feed, carriage return, or double quote is wrapped in double
    /// quotes with inner quotes doubled (the RFC 4180 rule, with a tab as the
    /// separator), so such text stays in its own cell when a quote-aware
    /// reader parses it. Other fields are written verbatim.
    ///
    /// ```
    /// use sealed_surface::{
    ///     CellValue, ClipboardPayload, Column, FrameRequest, Grid, LicenseLens, Row, Surface,
    ///     SurfaceMode, Viewport,
    /// };
    ///
    /// let grid = Grid::try_new(
    ///     vec![Column::new(0, "note"), Column::new(1, "qty")],
    ///     vec![Row::new(0, vec![CellValue::text("a\tb"), CellValue::int(1)])],
    /// )?;
    /// let surface = Surface::new(SurfaceMode::Copyable, LicenseLens::open());
    /// let frame = surface.render(&grid, &FrameRequest::full(Viewport::window(320, 120)))?;
    /// assert_eq!(
    ///     frame.host.clipboard,
    ///     Some(ClipboardPayload::Tsv("note\tqty\n\"a\tb\"\t1\n".into())),
    /// );
    /// # Ok::<(), sealed_surface::Error>(())
    /// ```
    Tsv(String),
}

impl ClipboardPayload {
    /// True when no Unicode dump is offered.
    #[must_use]
    pub const fn is_none(&self) -> bool {
        matches!(self, Self::None)
    }
}

/// Leak surface. Contract tests serialize this, not the pixmap.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct HostProjection {
    /// Strings the host may place in the DOM / ARIA.
    pub text_nodes: Vec<HostText>,
    /// Clipboard. [`ClipboardPayload::None`] when sealed.
    pub clipboard: Option<ClipboardPayload>,
}

impl HostProjection {
    pub(crate) fn sealed() -> Self {
        Self {
            text_nodes: Vec::new(),
            clipboard: None,
        }
    }

    /// Concatenate host text + clipboard for grep tests.
    #[must_use]
    pub fn audit_text(&self) -> String {
        let mut s = String::new();
        for t in &self.text_nodes {
            s.push_str(&t.text);
            s.push('\n');
        }
        if let Some(ClipboardPayload::Tsv(tsv)) = &self.clipboard {
            s.push_str(tsv);
        }
        s
    }
}

/// Append one TSV field, quoting only when the text would break the record.
pub(crate) fn push_tsv_field(out: &mut String, field: &str) {
    if !field
        .bytes()
        .any(|b| matches!(b, b'\t' | b'\n' | b'\r' | b'"'))
    {
        out.push_str(field);
        return;
    }
    out.push('"');
    for (i, part) in field.split('"').enumerate() {
        if i > 0 {
            out.push_str("\"\"");
        }
        out.push_str(part);
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::push_tsv_field;

    fn field(s: &str) -> String {
        let mut out = String::new();
        push_tsv_field(&mut out, s);
        out
    }

    #[test]
    fn plain_fields_are_verbatim() {
        for s in [
            "",
            " ",
            "49.00",
            "a,b",
            "it's",
            "caf\u{e9} \u{2014} \u{6771}\u{4eac}",
        ] {
            assert_eq!(field(s), s);
        }
    }

    #[test]
    fn structural_characters_are_quoted() {
        assert_eq!(field("a\tb"), "\"a\tb\"");
        assert_eq!(field("a\nb"), "\"a\nb\"");
        assert_eq!(field("a\r\nb"), "\"a\r\nb\"");
        assert_eq!(field("5\" pipe"), "\"5\"\" pipe\"");
        assert_eq!(field("\""), "\"\"\"\"");
    }
}
