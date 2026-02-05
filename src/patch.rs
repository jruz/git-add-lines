use std::collections::HashSet;

use regex::Regex;

use crate::error::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatchLineKind {
    Addition,
    Context,
    Deletion,
    NewlineMessage,
}

#[derive(Debug, Clone)]
pub struct PatchLine {
    pub content: String,
    pub kind: PatchLineKind,
}

#[derive(Debug, Clone)]
struct Hunk {
    body_lines: Vec<PatchLine>,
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
        .any(|line| matches!(line.kind, PatchLineKind::Addition | PatchLineKind::Deletion))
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
        .filter(|line| matches!(line.kind, PatchLineKind::Context | PatchLineKind::Addition))
        .count()
}

fn hunk_old_length(hunk: &Hunk) -> usize {
    hunk.body_lines
        .iter()
        .filter(|line| matches!(line.kind, PatchLineKind::Context | PatchLineKind::Deletion))
        .count()
}

fn new_hunk_line(line: &str) -> Result<PatchLine> {
    if line.is_empty() {
        return Ok(PatchLine {
            content: String::new(),
            kind: PatchLineKind::Context,
        });
    }

    let first_char = line.chars().next().ok_or_else(|| Error::InvalidPatchLine {
        prefix: '?',
        line: line.to_string(),
    })?;

    let kind = match first_char {
        '+' => PatchLineKind::Addition,
        '-' => PatchLineKind::Deletion,
        '\\' => PatchLineKind::NewlineMessage,
        ' ' => PatchLineKind::Context,
        other => {
            return Err(Error::InvalidPatchLine {
                prefix: other,
                line: line.to_string(),
            });
        }
    };

    Ok(PatchLine {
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

pub fn patch_diffable_lines(patch: &Patch) -> HashSet<usize> {
    let mut diffable_lines = HashSet::new();

    for hunk in &patch.hunks {
        let mut current_old_line = hunk.old_start;
        let mut current_new_line = hunk.new_start;

        for line in &hunk.body_lines {
            match line.kind {
                PatchLineKind::Addition => {
                    diffable_lines.insert(current_new_line);
                    current_new_line += 1;
                }
                PatchLineKind::Deletion => {
                    diffable_lines.insert(current_old_line);
                    current_old_line += 1;
                }
                PatchLineKind::Context => {
                    current_old_line += 1;
                    current_new_line += 1;
                }
                PatchLineKind::NewlineMessage => {}
            }
        }
    }

    diffable_lines
}

pub fn patch_file_lines_to_patch_indices(
    patch: &Patch,
    file_lines: &HashSet<usize>,
) -> Result<HashSet<usize>> {
    let mut patch_indices = HashSet::new();

    for (hunk_idx, hunk) in patch.hunks.iter().enumerate() {
        let patch_line_start = patch_hunk_start_idx(patch, hunk_idx)? + 1;
        let mut current_old_line = hunk.old_start;
        let mut current_new_line = hunk.new_start;

        for (body_idx, line) in hunk.body_lines.iter().enumerate() {
            let patch_line_idx = patch_line_start + body_idx;

            match line.kind {
                PatchLineKind::Addition => {
                    if file_lines.contains(&current_new_line) {
                        patch_indices.insert(patch_line_idx);
                    }
                    current_new_line += 1;
                }
                PatchLineKind::Deletion => {
                    if file_lines.contains(&current_old_line) {
                        patch_indices.insert(patch_line_idx);
                    }
                    current_old_line += 1;
                }
                PatchLineKind::Context => {
                    if file_lines.contains(&current_new_line)
                        || file_lines.contains(&current_old_line)
                    {
                        patch_indices.insert(patch_line_idx);
                    }
                    current_old_line += 1;
                    current_new_line += 1;
                }
                PatchLineKind::NewlineMessage => {}
            }
        }
    }

    Ok(patch_indices)
}

pub fn patch_format_plain(patch: &Patch) -> String {
    if !patch_contains_changes(patch) {
        return String::new();
    }

    let mut result = String::new();

    for line in &patch.header {
        result.push_str(line);
        result.push('\n');
    }

    for hunk in &patch.hunks {
        result.push_str(&hunk_format_header_line(hunk));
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

pub fn patch_parse(patch_str: &str) -> Result<Patch> {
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
            hunk.body_lines.push(new_hunk_line(line)?);
        } else {
            patch_header.push(line.to_string());
        }
    }

    Ok(Patch {
        header: patch_header,
        hunks,
    })
}

pub fn patch_staged_lines(patch: &Patch) -> Vec<StagedLine> {
    let mut result = Vec::new();

    for hunk in &patch.hunks {
        let mut old_line = hunk.old_start;
        let mut new_line = hunk.new_start;

        for line in &hunk.body_lines {
            match line.kind {
                PatchLineKind::Addition => {
                    let content = line.content.chars().skip(1).collect();
                    result.push(StagedLine {
                        content,
                        line_number: new_line,
                        kind: StagedLineKind::Addition,
                    });
                    new_line += 1;
                }
                PatchLineKind::Deletion => {
                    let content = line.content.chars().skip(1).collect();
                    result.push(StagedLine {
                        content,
                        line_number: old_line,
                        kind: StagedLineKind::Deletion,
                    });
                    old_line += 1;
                }
                PatchLineKind::Context => {
                    old_line += 1;
                    new_line += 1;
                }
                PatchLineKind::NewlineMessage => {}
            }
        }
    }

    result
}

pub fn patch_transform(patch: &Patch, opts: &TransformOpts) -> Result<Patch> {
    let header = patch_transform_header(patch);
    let hunks = patch_transform_hunks(patch, opts)?;

    Ok(Patch { header, hunks })
}

fn patch_transform_header(patch: &Patch) -> Vec<String> {
    patch.header.clone()
}

fn patch_transform_hunks(patch: &Patch, opts: &TransformOpts) -> Result<Vec<Hunk>> {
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
    new_body_lines: &[PatchLine],
    old_start: usize,
    start_offset: isize,
) -> Result<(usize, isize)> {
    let old_length = new_body_lines
        .iter()
        .filter(|line| matches!(line.kind, PatchLineKind::Context | PatchLineKind::Deletion))
        .count();

    let new_length = new_body_lines
        .iter()
        .filter(|line| matches!(line.kind, PatchLineKind::Context | PatchLineKind::Addition))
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

fn transform_hunk_lines(
    hunk: &Hunk,
    first_line_idx: usize,
    opts: &TransformOpts,
) -> Vec<PatchLine> {
    let mut skipped_newline_message_index: Option<usize> = None;
    let mut new_lines: Vec<PatchLine> = Vec::new();

    for (idx, line) in hunk.body_lines.iter().enumerate() {
        let line_idx = idx + first_line_idx + 1;

        if line.content.is_empty() {
            break;
        }

        let is_line_selected = opts.included_line_indices.contains(&line_idx);

        if is_line_selected
            || (line.kind == PatchLineKind::NewlineMessage
                && skipped_newline_message_index != Some(line_idx))
            || line.kind == PatchLineKind::Context
        {
            new_lines.push(line.clone());
            continue;
        }

        if line.kind == PatchLineKind::Deletion {
            let rest: String = line.content.chars().skip(1).collect();
            new_lines.push(PatchLine {
                content: format!(" {rest}"),
                kind: PatchLineKind::Context,
            });
            continue;
        }

        if line.kind == PatchLineKind::Addition {
            skipped_newline_message_index = Some(line_idx + 1);
        }
    }

    new_lines
}
