use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("File not found: {file}")]
    FileNotFound { file: PathBuf },

    #[error("git apply failed: {stderr}\n\nGenerated patch:\n{patch}")]
    GitApplyFailed { stderr: String, patch: String },

    #[error("git diff failed: {stderr}")]
    GitDiffFailed { stderr: String },

    #[error("Hunk index {index} not found in patch with {count} hunks")]
    HunkNotFound { index: usize, count: usize },

    #[error("Invalid hunk header: {header}")]
    InvalidHunkHeader { header: String },

    #[error("{message}")]
    InvalidLines { message: String },

    #[error("Invalid patch line prefix '{prefix}': {line}")]
    InvalidPatchLine { prefix: char, line: String },

    #[error("Invalid patch offset: {message}")]
    InvalidPatchOffset { message: String },

    #[error(transparent)]
    Io(#[from] std::io::Error),

    #[error("No lines specified to stage")]
    NoLinesSpecified,

    #[error("No matching lines found in the diff")]
    NoMatchingLines,

    #[error("No unstaged changes in {file}")]
    NoUnstagedChanges { file: PathBuf },

    #[error(transparent)]
    ParseInt(#[from] std::num::ParseIntError),

    #[error(transparent)]
    Regex(#[from] regex::Error),

    #[error(transparent)]
    Utf8(#[from] std::string::FromUtf8Error),
}

pub type Result<T> = std::result::Result<T, Error>;
