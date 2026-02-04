use std::collections::HashSet;

use color_eyre::Result;
use color_eyre::eyre::bail;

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

impl PatchLine {
    fn is_change(&self) -> bool {
        matches!(self.kind, PatchLineKind::Addition | PatchLineKind::Deletion)
    }
}

#[derive(Debug, Clone)]
struct Hunk {
    body_lines: Vec<PatchLine>,
    header_context: String,
    new_start: u32,
    old_start: u32,
}

impl Hunk {
    fn contains_changes(&self) -> bool {
        self.body_lines.iter().any(PatchLine::is_change)
    }

    fn format_header_line(&self) -> String {
        format!("{}{}", self.format_header_start(), self.header_context)
    }

    fn format_header_start(&self) -> String {
        let new_length = self.new_length();
        let new_length_display = if new_length == 1 {
            String::new()
        } else {
            format!(",{new_length}")
        };

        format!(
            "@@ -{},{} +{}{} @@",
            self.old_start,
            self.old_length(),
            self.new_start,
            new_length_display
        )
    }

    fn line_count(&self) -> usize {
        self.body_lines.len() + 1
    }

    fn new_length(&self) -> u32 {
        u32::try_from(
            self.body_lines
                .iter()
                .filter(|line| {
                    matches!(line.kind, PatchLineKind::Context | PatchLineKind::Addition)
                })
                .count(),
        )
        .unwrap_or(0)
    }

    fn old_length(&self) -> u32 {
        u32::try_from(
            self.body_lines
                .iter()
                .filter(|line| {
                    matches!(line.kind, PatchLineKind::Context | PatchLineKind::Deletion)
                })
                .count(),
        )
        .unwrap_or(0)
    }
}

#[derive(Debug, Clone)]
pub struct Patch {
    header: Vec<String>,
    hunks: Vec<Hunk>,
}

impl Patch {
    fn contains_changes(&self) -> bool {
        self.hunks.iter().any(Hunk::contains_changes)
    }

    pub fn file_lines_to_patch_indices(&self, file_lines: &HashSet<u32>) -> HashSet<usize> {
        let mut patch_indices = HashSet::new();

        for (hunk_idx, hunk) in self.hunks.iter().enumerate() {
            let patch_line_start = self.hunk_start_idx(hunk_idx) + 1;
            let mut current_new_line = hunk.new_start;

            for (body_idx, line) in hunk.body_lines.iter().enumerate() {
                let patch_line_idx = patch_line_start + body_idx;

                match line.kind {
                    PatchLineKind::Addition | PatchLineKind::Context => {
                        if file_lines.contains(&current_new_line) {
                            patch_indices.insert(patch_line_idx);
                        }
                        current_new_line += 1;
                    }
                    PatchLineKind::Deletion => {
                        if file_lines.contains(&current_new_line) {
                            patch_indices.insert(patch_line_idx);
                        }
                    }
                    PatchLineKind::NewlineMessage => {}
                }
            }
        }

        patch_indices
    }

    pub fn format_plain(&self) -> String {
        if !self.contains_changes() {
            return String::new();
        }

        let mut result = String::new();

        for line in &self.header {
            result.push_str(line);
            result.push('\n');
        }

        for hunk in &self.hunks {
            result.push_str(&hunk.format_header_line());
            result.push('\n');

            for line in &hunk.body_lines {
                result.push_str(&line.content);
                result.push('\n');
            }
        }

        result
    }

    fn hunk_start_idx(&self, hunk_index: usize) -> usize {
        let mut result = self.header.len();
        for idx in 0..hunk_index {
            if let Some(hunk) = self.hunks.get(idx) {
                result += hunk.line_count();
            }
        }
        result
    }

    pub fn parse(patch_str: &str) -> Result<Self> {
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
                hunk.body_lines.push(new_hunk_line(line));
            } else {
                patch_header.push(line.to_string());
            }
        }

        Ok(Self {
            header: patch_header,
            hunks,
        })
    }

    pub fn transform(&self, opts: &TransformOpts) -> Self {
        let header = self.transform_header(opts);
        let hunks = self.transform_hunks(opts);

        Self { header, hunks }
    }

    fn transform_header(&self, opts: &TransformOpts) -> Vec<String> {
        if let Some(file_name) = &opts.file_name_override {
            return vec![format!("--- a/{file_name}"), format!("+++ b/{file_name}")];
        }

        self.header.clone()
    }

    fn transform_hunks(&self, opts: &TransformOpts) -> Vec<Hunk> {
        let mut new_hunks: Vec<Hunk> = Vec::new();
        let mut start_offset: i32 = 0;

        for (idx, hunk) in self.hunks.iter().enumerate() {
            let first_line_idx = self.hunk_start_idx(idx);
            let (new_offset, new_hunk) = transform_hunk(hunk, start_offset, first_line_idx, opts);
            start_offset = new_offset;

            if new_hunk.contains_changes() {
                new_hunks.push(new_hunk);
            }
        }

        new_hunks
    }
}

pub struct TransformOpts {
    pub file_name_override: Option<String>,
    pub included_line_indices: HashSet<usize>,
    pub reverse: bool,
}

fn new_hunk_line(line: &str) -> PatchLine {
    if line.is_empty() {
        return PatchLine {
            content: String::new(),
            kind: PatchLineKind::Context,
        };
    }

    let first_char = line.chars().next();
    let kind = match first_char {
        Some('+') => PatchLineKind::Addition,
        Some('-') => PatchLineKind::Deletion,
        Some('\\') => PatchLineKind::NewlineMessage,
        _ => PatchLineKind::Context,
    };

    PatchLine {
        content: line.to_string(),
        kind,
    }
}

fn parse_hunk_header(header: &str) -> Result<(u32, u32, String)> {
    let re = regex::Regex::new(r"^@@ -(\d+)[^\+]+\+(\d+)[^@]+@@(.*)$")?;

    let Some(caps) = re.captures(header) else {
        bail!("Invalid hunk header: {header}");
    };

    let old_start: u32 = caps
        .get(1)
        .map_or("1", |matched| matched.as_str())
        .parse()
        .unwrap_or(1);

    let new_start: u32 = caps
        .get(2)
        .map_or("1", |matched| matched.as_str())
        .parse()
        .unwrap_or(1);

    let header_context = caps
        .get(3)
        .map(|matched| matched.as_str().to_string())
        .unwrap_or_default();

    Ok((old_start, new_start, header_context))
}

fn transform_hunk(
    hunk: &Hunk,
    start_offset: i32,
    first_line_idx: usize,
    opts: &TransformOpts,
) -> (i32, Hunk) {
    let new_lines = transform_hunk_lines(hunk, first_line_idx, opts);
    let (new_new_start, new_start_offset) =
        transform_hunk_header(&new_lines, hunk.old_start, start_offset);

    let new_hunk = Hunk {
        body_lines: new_lines,
        header_context: hunk.header_context.clone(),
        new_start: new_new_start,
        old_start: hunk.old_start,
    };

    (new_start_offset, new_hunk)
}

fn transform_hunk_header(
    new_body_lines: &[PatchLine],
    old_start: u32,
    start_offset: i32,
) -> (u32, i32) {
    let old_length = i32::try_from(
        new_body_lines
            .iter()
            .filter(|line| matches!(line.kind, PatchLineKind::Context | PatchLineKind::Deletion))
            .count(),
    )
    .unwrap_or(0_i32);

    let new_length = i32::try_from(
        new_body_lines
            .iter()
            .filter(|line| matches!(line.kind, PatchLineKind::Context | PatchLineKind::Addition))
            .count(),
    )
    .unwrap_or(0_i32);

    let new_start_offset = if old_length == 0_i32 {
        1_i32
    } else if new_length == 0_i32 {
        -1_i32
    } else {
        0_i32
    };

    let old_start_signed = i32::try_from(old_start).unwrap_or(1_i32);
    let new_start = u32::try_from(old_start_signed + start_offset + new_start_offset).unwrap_or(1);
    let final_offset = start_offset + new_length - old_length;

    (new_start, final_offset)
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

        let dominated_by_deletions = line.kind == PatchLineKind::Deletion && !opts.reverse;
        let dominated_by_additions = line.kind == PatchLineKind::Addition && opts.reverse;

        if dominated_by_deletions || dominated_by_additions {
            let rest: String = line.content.chars().skip(1).collect();
            let content = format!(" {rest}");
            new_lines.push(PatchLine {
                content,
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
