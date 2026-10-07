mod error;
mod patch;
mod version;

use std::collections::HashSet;
use std::path::PathBuf;
use std::process::Command;

use clap::Parser;

use crate::error::{Error, Result};
use crate::patch::{
    StagedLine, StagedLineKind, TransformOpts, patch_diff_line_count,
    patch_diff_lines_to_patch_indices, patch_diffable_lines, patch_format_numbered,
    patch_format_plain, patch_parse, patch_staged_lines, patch_transform,
};

#[derive(Parser)]
#[command(name = "git-add-lines")]
#[command(version = version::clap_version())]
#[command(about = "Stage specific lines from a file")]
#[command(
    long_about = "Stage specific lines from a file by diff line number.\n\n\
    Run with just a filename to see the numbered diff. \
    Line numbers are 1-indexed positions within the diff body. \
    Only changed lines (additions and deletions) can be staged."
)]
#[command(after_help = "Examples:\n  \
    git-add-lines src/main.rs          Show numbered diff\n  \
    git-add-lines src/main.rs 2 3 5    Stage diff lines 2, 3, and 5")]
struct Cli {
    #[arg(long, help = "Show patch without staging")]
    dry_run: bool,

    #[arg(help = "File to stage lines from")]
    file: Option<PathBuf>,

    #[arg(help = "Diff line numbers to stage (1-indexed)")]
    lines: Vec<usize>,
}

struct RunOutput {
    patch: Option<String>,
    staged_lines: Vec<StagedLine>,
}

fn main() {
    let cli = Cli::parse();

    let Some(file) = &cli.file else {
        eprintln!("Error: file argument is required");
        std::process::exit(1);
    };

    match run(file, &cli) {
        Ok(output) => {
            if let Some(patch) = output.patch {
                print!("{patch}");
                return;
            }
            println!(
                "Staged {} line(s) from {}",
                output.staged_lines.len(),
                file.display()
            );
            for line in output.staged_lines {
                let prefix = match line.kind {
                    StagedLineKind::Addition => "+",
                    StagedLineKind::Deletion => "-",
                };
                println!("  {}{}: {}", prefix, line.line_number, line.content);
            }
        }
        Err(err) => {
            eprintln!("Error: {err}");
            std::process::exit(1);
        }
    }
}

fn git_repo_root() -> Result<PathBuf> {
    let output = Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .output()?;

    if !output.status.success() {
        return Err(Error::GitDiffFailed {
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        });
    }

    let root = String::from_utf8(output.stdout)?;
    let trimmed_root = root.trim();
    let repo_root = PathBuf::from(trimmed_root);
    Ok(repo_root)
}

fn validate_lines(
    lines: &[usize],
    total_diff_lines: usize,
    diffable_lines: &HashSet<usize>,
) -> Result<()> {
    let mut lines_outside_range: Vec<usize> = Vec::new();
    let mut lines_not_changed: Vec<usize> = Vec::new();

    for &line in lines {
        if line == 0 || line > total_diff_lines {
            lines_outside_range.push(line);
        } else if diffable_lines.contains(&line) {
        } else {
            lines_not_changed.push(line);
        }
    }

    let has_valid_lines = lines
        .iter()
        .any(|line| !lines_outside_range.contains(line) && !lines_not_changed.contains(line));

    if (!lines_outside_range.is_empty() || !lines_not_changed.is_empty()) && !has_valid_lines {
        let mut errors: Vec<String> = Vec::new();
        for line in &lines_outside_range {
            errors.push(format!(
                "Line {line} is outside diff range (1-{total_diff_lines})"
            ));
        }
        for line in &lines_not_changed {
            errors.push(format!("Line {line} is not a changed line in the diff"));
        }
        return Err(Error::InvalidLines {
            message: errors.join("\n"),
        });
    }

    Ok(())
}

fn run(file: &PathBuf, cli: &Cli) -> Result<RunOutput> {
    let repo_root = git_repo_root()?;

    let diff_output = Command::new("git")
        .args(["diff", "--no-color", "--"])
        .arg(file)
        .output()?;

    if !diff_output.status.success() {
        return Err(Error::GitDiffFailed {
            stderr: String::from_utf8_lossy(&diff_output.stderr).into_owned(),
        });
    }

    let diff = String::from_utf8(diff_output.stdout)?;

    if diff.is_empty() {
        if file.exists() {
            return Err(Error::NoUnstagedChanges { file: file.clone() });
        }
        return Err(Error::FileNotFound { file: file.clone() });
    }

    let patch = patch_parse(&diff)?;

    if cli.lines.is_empty() {
        let numbered = patch_format_numbered(&patch);
        return Ok(RunOutput {
            patch: Some(numbered),
            staged_lines: Vec::new(),
        });
    }

    let diffable_lines = patch_diffable_lines(&patch);
    let total_diff_lines = patch_diff_line_count(&patch);

    validate_lines(&cli.lines, total_diff_lines, &diffable_lines)?;

    let selected_lines: HashSet<usize> = cli.lines.iter().copied().collect();
    let patch_indices = patch_diff_lines_to_patch_indices(&patch, &selected_lines)?;

    let transformed = patch_transform(
        &patch,
        &TransformOpts {
            included_line_indices: patch_indices,
        },
    )?;

    let patch_str = patch_format_plain(&transformed);

    if patch_str.is_empty() {
        return Err(Error::NoMatchingLines);
    }

    if cli.dry_run {
        return Ok(RunOutput {
            patch: Some(patch_str),
            staged_lines: Vec::new(),
        });
    }

    let mut patch_file = tempfile::Builder::new()
        .prefix("git-add-lines-")
        .suffix(".patch")
        .tempfile()?;
    let patch_bytes = patch_str.as_bytes();
    std::io::Write::write_all(&mut patch_file, patch_bytes)?;

    let patch_path = patch_file.path();
    let apply_output = Command::new("git")
        .args(["apply", "--cached"])
        .arg(patch_path)
        .current_dir(&repo_root)
        .output()?;

    if !apply_output.status.success() {
        return Err(Error::GitApplyFailed {
            stderr: String::from_utf8_lossy(&apply_output.stderr).into_owned(),
            patch: patch_str,
        });
    }

    let staged_lines = patch_staged_lines(&patch, &selected_lines);

    Ok(RunOutput {
        patch: None,
        staged_lines,
    })
}
