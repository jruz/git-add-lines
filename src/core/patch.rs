use std::collections::HashSet;

use regex::Regex;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Hunk index {index} not found in patch with {count} hunks")]
    HunkNotFound { index: usize, count: usize },

    #[error("Invalid hunk header: {header}")]
    InvalidHunkHeader { header: String },

    #[error("Invalid patch line prefix '{prefix}': {line}")]
    InvalidLine { prefix: char, line: String },

    #[error("Invalid patch offset: {message}")]
    InvalidPatchOffset { message: String },

    #[error(transparent)]
    ParseInt(#[from] std::num::ParseIntError),

    #[error(transparent)]
    Regex(#[from] regex::Error),
}

type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    Addition,
    Context,
    Deletion,
    NewlineMessage,
}

#[derive(Debug, Clone)]
pub struct Line {
    pub content: String,
    pub kind: LineKind,
}

#[derive(Debug, Clone)]
struct Hunk {
    body_lines: Vec<Line>,
    header_context: String,
    new_start: usize,
    old_start: usize,
}

#[derive(Debug, Clone)]
pub struct Patch {
    header: Vec<String>,
    hunks: Vec<Hunk>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StagedLineKind {
    Addition,
    Deletion,
}

pub struct StagedLine {
    pub content: String,
    pub kind: StagedLineKind,
    pub line_number: usize,
}

pub struct TransformOpts {
    pub included_line_indices: HashSet<usize>,
}

fn hunk_contains_changes(hunk: &Hunk) -> bool {
    hunk.body_lines
        .iter()
        .any(|line| matches!(line.kind, LineKind::Addition | LineKind::Deletion))
}

fn hunk_format_header_line(hunk: &Hunk) -> String {
    format!("{}{}", hunk_format_header_start(hunk), hunk.header_context)
}

fn hunk_format_header_start(hunk: &Hunk) -> String {
    let new_length = hunk_new_length(hunk);
    let new_length_display = if new_length == 1 {
        String::new()
    } else {
        format!(",{new_length}")
    };

    format!(
        "@@ -{},{} +{}{} @@",
        hunk.old_start,
        hunk_old_length(hunk),
        hunk.new_start,
        new_length_display
    )
}

fn hunk_line_count(hunk: &Hunk) -> usize {
    hunk.body_lines.len() + 1
}

fn hunk_new_length(hunk: &Hunk) -> usize {
    hunk.body_lines
        .iter()
        .filter(|line| matches!(line.kind, LineKind::Context | LineKind::Addition))
        .count()
}

fn hunk_old_length(hunk: &Hunk) -> usize {
    hunk.body_lines
        .iter()
        .filter(|line| matches!(line.kind, LineKind::Context | LineKind::Deletion))
        .count()
}

fn new_hunk_line(line: &str) -> Result<Line> {
    if line.is_empty() {
        return Ok(Line {
            content: String::new(),
            kind: LineKind::Context,
        });
    }

    let first_char = line.chars().next().ok_or_else(|| Error::InvalidLine {
        prefix: '?',
        line: line.to_string(),
    })?;

    let kind = match first_char {
        '+' => LineKind::Addition,
        '-' => LineKind::Deletion,
        '\\' => LineKind::NewlineMessage,
        ' ' => LineKind::Context,
        other => {
            return Err(Error::InvalidLine {
                prefix: other,
                line: line.to_string(),
            });
        }
    };

    Ok(Line {
        content: line.to_string(),
        kind,
    })
}

fn parse_hunk_header(header: &str) -> Result<(usize, usize, String)> {
    let re = Regex::new(r"^@@ -(\d+)[^\+]+\+(\d+)[^@]+@@(.*)$")?;

    let caps = re
        .captures(header)
        .ok_or_else(|| Error::InvalidHunkHeader {
            header: header.to_string(),
        })?;

    let old_start: usize = caps
        .get(1)
        .ok_or_else(|| Error::InvalidHunkHeader {
            header: header.to_string(),
        })?
        .as_str()
        .parse()?;
    let new_start: usize = caps
        .get(2)
        .ok_or_else(|| Error::InvalidHunkHeader {
            header: header.to_string(),
        })?
        .as_str()
        .parse()?;
    let header_context = caps
        .get(3)
        .ok_or_else(|| Error::InvalidHunkHeader {
            header: header.to_string(),
        })?
        .as_str()
        .to_string();

    Ok((old_start, new_start, header_context))
}

fn patch_contains_changes(patch: &Patch) -> bool {
    patch.hunks.iter().any(hunk_contains_changes)
}

pub fn diff_line_count(patch: &Patch) -> usize {
    patch.hunks.iter().map(|hunk| hunk.body_lines.len()).sum()
}

pub fn diffable_lines(patch: &Patch) -> HashSet<usize> {
    let mut diffable_lines = HashSet::new();
    let mut diff_line = 0;

    for hunk in &patch.hunks {
        for line in &hunk.body_lines {
            diff_line += 1;
            if matches!(line.kind, LineKind::Addition | LineKind::Deletion) {
                diffable_lines.insert(diff_line);
            }
        }
    }

    diffable_lines
}

pub fn diff_lines_to_patch_indices(
    patch: &Patch,
    diff_lines: &HashSet<usize>,
) -> Result<HashSet<usize>> {
    let mut patch_indices = HashSet::new();
    let mut diff_line = 0;

    for (hunk_idx, hunk) in patch.hunks.iter().enumerate() {
        let patch_line_start = patch_hunk_start_idx(patch, hunk_idx)? + 1;

        for (body_idx, _line) in hunk.body_lines.iter().enumerate() {
            diff_line += 1;
            if diff_lines.contains(&diff_line) {
                let patch_line_idx = patch_line_start + body_idx;
                patch_indices.insert(patch_line_idx);
            }
        }
    }

    Ok(patch_indices)
}

pub fn format_numbered(patch: &Patch) -> String {
    let total_lines = diff_line_count(patch);
    let width = total_lines.to_string().len();
    let padding = " ".repeat(width);
    let mut result = String::new();
    let mut diff_line: usize = 0;

    for hunk in &patch.hunks {
        result.push_str(&padding);
        result.push_str("  ");
        let header = hunk_format_header_line(hunk);
        result.push_str(&header);
        result.push('\n');

        for line in &hunk.body_lines {
            diff_line += 1_usize;
            let is_changed = matches!(line.kind, LineKind::Addition | LineKind::Deletion);

            if is_changed {
                let num = format!("{diff_line:>width$}");
                result.push_str(&num);
            } else {
                result.push_str(&padding);
            }
            result.push_str("  ");
            result.push_str(&line.content);
            result.push('\n');
        }
    }

    result
}

pub fn format_plain(patch: &Patch) -> String {
    if !patch_contains_changes(patch) {
        return String::new();
    }

    let mut result = String::new();

    for line in &patch.header {
        result.push_str(line);
        result.push('\n');
    }

    for hunk in &patch.hunks {
        let header = hunk_format_header_line(hunk);
        result.push_str(&header);
        result.push('\n');

        for line in &hunk.body_lines {
            result.push_str(&line.content);
            result.push('\n');
        }
    }

    result
}

fn patch_hunk_start_idx(patch: &Patch, hunk_index: usize) -> Result<usize> {
    let mut result = patch.header.len();
    for idx in 0..hunk_index {
        let hunk = patch.hunks.get(idx).ok_or(Error::HunkNotFound {
            index: idx,
            count: patch.hunks.len(),
        })?;
        result += hunk_line_count(hunk);
    }
    Ok(result)
}

pub fn parse(patch_str: &str) -> Result<Patch> {
    let lines: Vec<&str> = patch_str.trim_end_matches('\n').split('\n').collect();

    let mut hunks: Vec<Hunk> = Vec::new();
    let mut patch_header: Vec<String> = Vec::new();
    let mut current_hunk: Option<&mut Hunk> = None;

    for line in lines {
        if line.starts_with("@@") {
            let (old_start, new_start, header_context) = parse_hunk_header(line)?;

            hunks.push(Hunk {
                body_lines: Vec::new(),
                header_context,
                new_start,
                old_start,
            });
            current_hunk = hunks.last_mut();
        } else if let Some(hunk) = current_hunk.as_mut() {
            let body_line = new_hunk_line(line)?;
            hunk.body_lines.push(body_line);
        } else {
            let header_line = line.to_string();
            patch_header.push(header_line);
        }
    }

    Ok(Patch {
        header: patch_header,
        hunks,
    })
}

pub fn staged_lines(patch: &Patch, selected_diff_lines: &HashSet<usize>) -> Vec<StagedLine> {
    let mut result = Vec::new();
    let mut diff_line = 0;

    for hunk in &patch.hunks {
        for line in &hunk.body_lines {
            diff_line += 1;
            if !selected_diff_lines.contains(&diff_line) {
                continue;
            }
            match line.kind {
                LineKind::Addition => {
                    result.push(StagedLine {
                        content: line.content.chars().skip(1).collect(),
                        line_number: diff_line,
                        kind: StagedLineKind::Addition,
                    });
                }
                LineKind::Deletion => {
                    result.push(StagedLine {
                        content: line.content.chars().skip(1).collect(),
                        line_number: diff_line,
                        kind: StagedLineKind::Deletion,
                    });
                }
                LineKind::Context | LineKind::NewlineMessage => {}
            }
        }
    }

    result
}

pub fn transform(patch: &Patch, opts: &TransformOpts) -> Result<Patch> {
    let header = transform_header(patch);
    let hunks = transform_hunks(patch, opts)?;

    Ok(Patch { header, hunks })
}

fn transform_header(patch: &Patch) -> Vec<String> {
    patch.header.clone()
}

fn transform_hunks(patch: &Patch, opts: &TransformOpts) -> Result<Vec<Hunk>> {
    let mut new_hunks: Vec<Hunk> = Vec::new();
    let mut start_offset: isize = 0;

    for (idx, hunk) in patch.hunks.iter().enumerate() {
        let first_line_idx = patch_hunk_start_idx(patch, idx)?;
        let (new_offset, new_hunk) = transform_hunk(hunk, start_offset, first_line_idx, opts)?;
        start_offset = new_offset;

        if hunk_contains_changes(&new_hunk) {
            new_hunks.push(new_hunk);
        }
    }

    Ok(new_hunks)
}

fn transform_hunk(
    hunk: &Hunk,
    start_offset: isize,
    first_line_idx: usize,
    opts: &TransformOpts,
) -> Result<(isize, Hunk)> {
    let new_lines = transform_hunk_lines(hunk, first_line_idx, opts);
    let (new_new_start, new_start_offset) =
        transform_hunk_header(&new_lines, hunk.old_start, start_offset)?;

    let new_hunk = Hunk {
        body_lines: new_lines,
        header_context: hunk.header_context.clone(),
        new_start: new_new_start,
        old_start: hunk.old_start,
    };

    Ok((new_start_offset, new_hunk))
}

fn transform_hunk_header(
    new_body_lines: &[Line],
    old_start: usize,
    start_offset: isize,
) -> Result<(usize, isize)> {
    let old_length = new_body_lines
        .iter()
        .filter(|line| matches!(line.kind, LineKind::Context | LineKind::Deletion))
        .count();

    let new_length = new_body_lines
        .iter()
        .filter(|line| matches!(line.kind, LineKind::Context | LineKind::Addition))
        .count();

    let new_start_offset: isize = if old_length == 0 {
        1
    } else if new_length == 0 {
        -1
    } else {
        0
    };

    let old_start_signed = isize::try_from(old_start).map_err(|err| Error::InvalidPatchOffset {
        message: format!("old_start exceeds isize: {err}"),
    })?;
    let new_start_computed = old_start_signed + start_offset + new_start_offset;
    let new_start =
        usize::try_from(new_start_computed).map_err(|err| Error::InvalidPatchOffset {
            message: format!("computed new_start is negative: {err}"),
        })?;
    let old_length_signed =
        isize::try_from(old_length).map_err(|err| Error::InvalidPatchOffset {
            message: format!("old_length exceeds isize: {err}"),
        })?;
    let new_length_signed =
        isize::try_from(new_length).map_err(|err| Error::InvalidPatchOffset {
            message: format!("new_length exceeds isize: {err}"),
        })?;
    let final_offset = start_offset + new_length_signed - old_length_signed;

    Ok((new_start, final_offset))
}

fn transform_hunk_lines(hunk: &Hunk, first_line_idx: usize, opts: &TransformOpts) -> Vec<Line> {
    let mut skipped_newline_message_index: Option<usize> = None;
    let mut new_lines: Vec<Line> = Vec::new();

    for (idx, line) in hunk.body_lines.iter().enumerate() {
        let line_idx = idx + first_line_idx + 1;

        if line.content.is_empty() {
            break;
        }

        let is_line_selected = opts.included_line_indices.contains(&line_idx);

        if is_line_selected
            || (line.kind == LineKind::NewlineMessage
                && skipped_newline_message_index != Some(line_idx))
            || line.kind == LineKind::Context
        {
            let selected_line = line.clone();
            new_lines.push(selected_line);
            continue;
        }

        if line.kind == LineKind::Deletion {
            let rest: String = line.content.chars().skip(1).collect();
            new_lines.push(Line {
                content: format!(" {rest}"),
                kind: LineKind::Context,
            });
            continue;
        }

        if line.kind == LineKind::Addition {
            skipped_newline_message_index = Some(line_idx + 1);
        }
    }

    new_lines
}
