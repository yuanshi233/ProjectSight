//! Borrowed physical-line mapping promoted from the reviewed T03 candidate.
//! It operates only on already-decoded text; it does not read or classify files.

use std::ops::Range;

pub(crate) fn physical_lines(text: &str) -> impl Iterator<Item = &str> {
    physical_line_ranges(text).map(|range| &text[range])
}

/// Yields UTF-8 byte ranges for physical lines, starting at line 1.
pub(crate) fn physical_line_ranges(text: &str) -> impl Iterator<Item = Range<usize>> + '_ {
    let mut start = 0;
    std::iter::from_fn(move || {
        let rest = &text.as_bytes()[start..];
        if rest.is_empty() {
            return None;
        }
        let len = rest
            .iter()
            .position(|&byte| matches!(byte, b'\r' | b'\n'))
            .unwrap_or(rest.len());
        let terminator_len = match rest.get(len) {
            Some(b'\r') if rest.get(len + 1) == Some(&b'\n') => 2,
            Some(_) => 1,
            None => 0,
        };
        let end = start + len;
        let range = start..end;
        start = end + terminator_len;
        Some(range)
    })
}

#[cfg(test)]
mod tests {
    use super::{physical_line_ranges, physical_lines};

    #[test]
    fn empty_and_terminated_text_have_no_phantom_line() {
        assert_eq!(physical_lines("").count(), 0);
        assert_eq!(physical_line_ranges("").count(), 0);
        for input in ["\n", "\r", "\r\n"] {
            assert!(physical_lines(input).eq([""]));
        }
        assert!(physical_lines("a\r\nb").eq(["a", "b"]));
        assert!(physical_lines("a\n\n").eq(["a", ""]));
        assert!(physical_lines("a\r\nb\n").count() == 2);
    }

    #[test]
    fn mixed_endings_report_byte_offsets() {
        let input = String::from("甲\r\né\r🙂\n\r\n終");
        let expected = [0..3, 5..7, 8..12, 13..13, 15..18];
        assert!(physical_line_ranges(&input).eq(expected.iter().cloned()));
        assert!(physical_lines(&input).eq(["甲", "é", "🙂", "", "終"]));
    }
}
