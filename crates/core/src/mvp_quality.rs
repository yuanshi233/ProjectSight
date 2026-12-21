//! Bounded overlong-line measurements promoted from the reviewed T04 candidate.

use std::num::NonZeroUsize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LineLengthUnit {
    UnicodeScalars,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct OverlongLine {
    pub(crate) line_number: usize,
    pub(crate) measured_length: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OverlongLineError {
    ResultLimitExceeded,
    LineNumberOverflow,
}

/// Measures caller-supplied physical lines as-is and never returns partial results.
pub(crate) fn measure_overlong_lines<'line>(
    lines: impl IntoIterator<Item = &'line str>,
    unit: LineLengthUnit,
    threshold: NonZeroUsize,
    result_limit: NonZeroUsize,
) -> Result<Vec<OverlongLine>, OverlongLineError> {
    let mut measurements = Vec::new();
    let mut line_number = 0usize;
    for line in lines {
        line_number = line_number
            .checked_add(1)
            .ok_or(OverlongLineError::LineNumberOverflow)?;
        let measured_length = match unit {
            LineLengthUnit::UnicodeScalars => line.chars().count(),
        };
        if measured_length > threshold.get() {
            if measurements.len() == result_limit.get() {
                return Err(OverlongLineError::ResultLimitExceeded);
            }
            measurements.push(OverlongLine {
                line_number,
                measured_length,
            });
        }
    }
    Ok(measurements)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn positive(value: usize) -> NonZeroUsize {
        NonZeroUsize::new(value).expect("positive test input")
    }

    #[test]
    fn returns_ordered_measurements_at_exact_result_limit() {
        let lines = ["", "ab", " abc ", " ", "abcd", "ab"];
        assert_eq!(
            measure_overlong_lines(
                lines,
                LineLengthUnit::UnicodeScalars,
                positive(2),
                positive(2)
            ),
            Ok(vec![
                OverlongLine {
                    line_number: 3,
                    measured_length: 5
                },
                OverlongLine {
                    line_number: 5,
                    measured_length: 4
                },
            ])
        );
    }

    #[test]
    fn exceeding_limit_returns_error_without_partial_results() {
        let lines = ["abc", "abcd"];
        assert_eq!(
            measure_overlong_lines(
                lines,
                LineLengthUnit::UnicodeScalars,
                positive(2),
                positive(1)
            ),
            Err(OverlongLineError::ResultLimitExceeded)
        );
    }
}
