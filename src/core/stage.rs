use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::core::{git, patch, selection};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("File not found: {file}")]
    FileNotFound { file: PathBuf },

    #[error(transparent)]
    Git(#[from] git::Error),

    #[error("No matching lines found in the diff")]
    NoMatchingLines,

    #[error("No unstaged changes in {file}")]
    NoUnstagedChanges { file: PathBuf },

    #[error(transparent)]
    Patch(#[from] patch::Error),

    #[error(transparent)]
    Selection(#[from] selection::Error),
}

pub struct Request<'request> {
    pub dry_run: bool,
    pub file: &'request Path,
    pub lines: &'request [selection::Item],
}

pub enum Outcome {
    Patch(String),
    Staged(Vec<patch::StagedLine>),
}

fn unstaged_patch(file: &Path) -> Result<patch::Patch, Error> {
    let diff = git::diff(file)?;
    if diff.is_empty() && file.exists() {
        return Err(Error::NoUnstagedChanges {
            file: file.to_path_buf(),
        });
    }
    if diff.is_empty() {
        return Err(Error::FileNotFound {
            file: file.to_path_buf(),
        });
    }
    let parsed = patch::parse(&diff)?;
    Ok(parsed)
}

fn selected_patch(
    unstaged: &patch::Patch,
    selected_lines: &HashSet<usize>,
) -> Result<String, Error> {
    let patch_indices = patch::diff_lines_to_patch_indices(unstaged, selected_lines)?;
    let transformed = patch::transform(
        unstaged,
        &patch::TransformOpts {
            included_line_indices: patch_indices,
        },
    )?;
    let formatted = patch::format_plain(&transformed);
    if formatted.is_empty() {
        return Err(Error::NoMatchingLines);
    }
    Ok(formatted)
}

pub fn run(request: &Request<'_>) -> Result<Outcome, Error> {
    let repo_root = git::repo_root()?;
    let unstaged = unstaged_patch(request.file)?;

    if request.lines.is_empty() {
        let numbered = patch::format_numbered(&unstaged);
        let outcome = Outcome::Patch(numbered);
        return Ok(outcome);
    }

    let diffable_lines = patch::diffable_lines(&unstaged);
    let total_diff_lines = patch::diff_line_count(&unstaged);
    let selected_lines = selection::resolve(request.lines, total_diff_lines, &diffable_lines)?;
    let patch_text = selected_patch(&unstaged, &selected_lines)?;

    if request.dry_run {
        let outcome = Outcome::Patch(patch_text);
        return Ok(outcome);
    }

    git::apply_cached(&patch_text, &repo_root)?;
    let staged_lines = patch::staged_lines(&unstaged, &selected_lines);
    let outcome = Outcome::Staged(staged_lines);
    Ok(outcome)
}
