use std::collections::HashSet;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Invalid selection '{value}': use a line number or an inclusive range like 2-5")]
    InvalidSyntax { value: String },

    #[error("Line {line} is outside diff range (1-{total_diff_lines})")]
    OutOfBounds {
        line: usize,
        total_diff_lines: usize,
    },

    #[error(transparent)]
    ParseInt(#[from] std::num::ParseIntError),

    #[error("Range {start}-{end} is reversed: start must not exceed end")]
    ReversedRange { start: usize, end: usize },

    #[error("Line {line} is not a changed line in the diff")]
    UnchangedLine { line: usize },

    #[error("Line 0 is outside diff range (line numbers start at 1)")]
    ZeroLine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineSelection {
    Line(usize),
    Range { start: usize, end: usize },
}

fn parse_line_number(value: &str) -> Result<usize, Error> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(Error::InvalidSyntax {
            value: value.to_string(),
        });
    }

    let line = value.parse()?;
    if line == 0 {
        return Err(Error::ZeroLine);
    }

    Ok(line)
}

pub fn parse(value: &str) -> Result<LineSelection, Error> {
    let Some((start, end)) = value.split_once('-') else {
        let line = parse_line_number(value)?;
        let selection = LineSelection::Line(line);
        return Ok(selection);
    };

    let start = parse_line_number(start)?;
    let end = parse_line_number(end)?;
    if start > end {
        return Err(Error::ReversedRange { start, end });
    }

    Ok(LineSelection::Range { start, end })
}

fn validate_bound(line: usize, total_diff_lines: usize) -> Result<(), Error> {
    if line > total_diff_lines {
        return Err(Error::OutOfBounds {
            line,
            total_diff_lines,
        });
    }

    Ok(())
}

pub fn resolve(
    selections: &[LineSelection],
    total_diff_lines: usize,
    diffable_lines: &HashSet<usize>,
) -> Result<HashSet<usize>, Error> {
    let mut selected_lines = HashSet::new();

    for selection in selections {
        match *selection {
            LineSelection::Line(line) => {
                validate_bound(line, total_diff_lines)?;
                if !diffable_lines.contains(&line) {
                    return Err(Error::UnchangedLine { line });
                }
                selected_lines.insert(line);
            }
            LineSelection::Range { start, end } => {
                validate_bound(end, total_diff_lines)?;
                let changed_lines = (start..=end).filter(|line| diffable_lines.contains(line));
                selected_lines.extend(changed_lines);
            }
        }
    }

    Ok(selected_lines)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{Error, LineSelection};

    #[test]
    fn parses_lines_and_inclusive_ranges() {
        for (value, expected) in [
            ("2", LineSelection::Line(2)),
            ("2-5", LineSelection::Range { start: 2, end: 5 }),
            ("3-3", LineSelection::Range { start: 3, end: 3 }),
        ] {
            assert!(matches!(super::parse(value), Ok(actual) if actual == expected));
        }
    }

    #[test]
    fn rejects_invalid_syntax() {
        for value in [
            "", "abc", "2-", "-5", "2-3-4", "2..5", "2,5", "+2", " 2", "2 -5",
        ] {
            assert!(matches!(
                super::parse(value),
                Err(Error::InvalidSyntax { value: invalid_value }) if value.contains(&invalid_value)
            ));
        }
    }

    #[test]
    fn rejects_zero_reversed_and_overflowing_selections() {
        for value in ["0", "0-2", "2-0"] {
            assert!(matches!(super::parse(value), Err(Error::ZeroLine)));
        }
        assert!(matches!(
            super::parse("5-2"),
            Err(Error::ReversedRange { start: 5, end: 2 })
        ));
        for value in [
            "999999999999999999999999999999",
            "1-999999999999999999999999999999",
        ] {
            assert!(matches!(super::parse(value), Err(Error::ParseInt(_))));
        }
    }

    #[test]
    fn resolves_mixed_overlapping_selections_without_context() {
        let selections = [
            LineSelection::Range { start: 1, end: 4 },
            LineSelection::Range { start: 3, end: 5 },
            LineSelection::Line(3),
        ];
        let diffable_lines = HashSet::from([2, 3, 5]);
        assert!(matches!(
            super::resolve(&selections, 5, &diffable_lines),
            Ok(selected_lines) if selected_lines == diffable_lines
        ));
    }

    #[test]
    fn rejects_invalid_selections_even_with_valid_lines() {
        let diffable_lines = HashSet::from([2, 3]);
        for selection in [
            LineSelection::Line(6),
            LineSelection::Range { start: 2, end: 6 },
            LineSelection::Range {
                start: 1,
                end: 999_999_999,
            },
        ] {
            let selections = [LineSelection::Line(2), selection];
            assert!(matches!(
                super::resolve(&selections, 5, &diffable_lines),
                Err(Error::OutOfBounds {
                    line,
                    total_diff_lines: 5
                }) if line > 5
            ));
        }
        let selections = [LineSelection::Line(2), LineSelection::Line(1)];
        assert!(matches!(
            super::resolve(&selections, 5, &diffable_lines),
            Err(Error::UnchangedLine { line: 1 })
        ));
    }

    #[test]
    fn context_only_range_resolves_to_no_lines() {
        let selections = [LineSelection::Range { start: 1, end: 1 }];
        let diffable_lines = HashSet::from([2, 3]);
        assert!(matches!(
            super::resolve(&selections, 4, &diffable_lines),
            Ok(selected_lines) if selected_lines.is_empty()
        ));
    }
}
