//! The settings of an X desktop, which come packed as the XSETTINGS protocol describes.

/// Finds a setting. A number comes as its four bytes.
pub fn value<'a>(all: &'a [u8], wanted: &str) -> Option<&'a [u8]> {
    let big = *all.first()? == 1;
    let short = |at: usize| {
        let bytes = all.get(at..at + 2)?.try_into().ok()?;
        Some(if big { u16::from_be_bytes(bytes) } else { u16::from_le_bytes(bytes) } as usize)
    };
    let long = |at: usize| {
        let bytes = all.get(at..at + 4)?.try_into().ok()?;
        Some(if big { u32::from_be_bytes(bytes) } else { u32::from_le_bytes(bytes) } as usize)
    };
    let mut at = 12;
    for _ in 0..long(8)? {
        let (kind, length) = (*all.get(at)?, short(at + 2)?);
        let name = all.get(at + 4..at + 4 + length)?;
        // The serial number of the last change stands between the name and the value.
        let start = at + 4 + length.next_multiple_of(4) + 4;
        let value = match kind {
            0 => start..start + 4,
            1 => start + 4..start + 4 + long(start)?,
            _ => start..start + 8,
        };
        if name == wanted.as_bytes() {
            return all.get(value);
        }
        at = value.end.next_multiple_of(4);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_of_setting_is_found() {
        let mut all = vec![0, 0, 0, 0, 7, 0, 0, 0, 3, 0, 0, 0];
        all.extend(b"\x01\0\x0d\0Net/ThemeName\0\0\0\x01\0\0\0\x05\0\0\0Adwai\0\0\0");
        all.extend(b"\x02\0\x03\0Tip\0\x01\0\0\0\x11\x11\x22\x22\x33\x33\xff\xff");
        all.extend(b"\0\0\x14\0Gtk/EnableAnimations\x01\0\0\0\x01\0\0\0");
        assert_eq!(value(&all, "Net/ThemeName"), Some(&b"Adwai"[..]));
        assert_eq!(value(&all, "Gtk/EnableAnimations"), Some(&[1, 0, 0, 0][..]));
        assert_eq!(value(&all, "Net/IconThemeName"), None);
        assert_eq!(value(&all[..40], "Gtk/EnableAnimations"), None);
    }
}
