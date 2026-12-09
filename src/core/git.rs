use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("git apply failed: {stderr}\n\nGenerated patch:\n{patch}")]
    ApplyFailed { stderr: String, patch: String },

    #[error("git diff failed: {stderr}")]
    DiffFailed { stderr: String },

    #[error(transparent)]
    Io(#[from] std::io::Error),

    #[error(transparent)]
    Utf8(#[from] std::string::FromUtf8Error),
}

pub fn repo_root() -> Result<PathBuf, Error> {
    let output = Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .output()?;

    if !output.status.success() {
        return Err(Error::DiffFailed {
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        });
    }

    let root = String::from_utf8(output.stdout)?;
    let trimmed_root = root.trim();
    let repo_root = PathBuf::from(trimmed_root);
    Ok(repo_root)
}

pub fn diff(file: &Path) -> Result<String, Error> {
    let output = Command::new("git")
        .args(["diff", "--no-color", "--"])
        .arg(file)
        .output()?;

    if !output.status.success() {
        return Err(Error::DiffFailed {
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        });
    }

    let diff = String::from_utf8(output.stdout)?;
    Ok(diff)
}

pub fn apply_cached(patch: &str, repo_root: &Path) -> Result<(), Error> {
    let mut patch_file = tempfile::Builder::new()
        .prefix("git-add-lines-")
        .suffix(".patch")
        .tempfile()?;
    let patch_bytes = patch.as_bytes();
    std::io::Write::write_all(&mut patch_file, patch_bytes)?;

    let patch_path = patch_file.path();
    let output = Command::new("git")
        .args(["apply", "--cached"])
        .arg(patch_path)
        .current_dir(repo_root)
        .output()?;

    if !output.status.success() {
        return Err(Error::ApplyFailed {
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            patch: patch.to_owned(),
        });
    }

    Ok(())
}
