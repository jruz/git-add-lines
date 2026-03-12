mod error;
mod patch;

use std::collections::HashSet;
use std::path::PathBuf;
use std::process::Command;

use clap::Parser;

use crate::error::{Error, Result};
use crate::patch::{
    StagedLine, StagedLineKind, TransformOpts, patch_diffable_lines,
    patch_file_lines_to_patch_indices, patch_format_plain, patch_parse, patch_staged_lines,
    patch_transform,
};

#[derive(Parser)]
#[command(name = "git-add-lines")]
#[command(version)]
#[command(about = "Stage specific lines from a file")]
#[command(long_about = "Stage specific lines from a file by line number.\n\n\
    Line numbers are 1-indexed and correspond to the current state of the file \
    (the \"new\" side of the diff). Only lines that are part of the unstaged diff \
    can be staged.")]
#[command(after_help = "Examples:\n  git-add-lines src/main.rs 10 15 20    Stage lines 10, 15, and 20")]
struct Cli {
    #[arg(long, help = "Show patch without staging")]
    dry_run: bool,

    #[arg(help = "File to stage lines from")]
    file: PathBuf,

    #[arg(help = "Line numbers to stage (1-indexed)")]
    lines: Vec<usize>,
}

struct RunOutput {
    patch: Option<String>,
    staged_lines: Vec<StagedLine>,
}

fn main() {
    let cli = Cli::parse();

    match run(&cli) {
        Ok(output) => {
            if let Some(patch) = output.patch {
                print!("{patch}");
                return;
            }
            println!(
                "Staged {} line(s) from {}",
                output.staged_lines.len(),
                cli.file.display()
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

fn file_line_count(path: &PathBuf) -> Result<usize> {
    let content = std::fs::read_to_string(path)?;
    Ok(content.lines().count())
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
    Ok(PathBuf::from(root.trim()))
}

fn validate_lines(
    lines: &[usize],
    total_lines: usize,
    diffable_lines: &HashSet<usize>,
) -> Result<()> {
    let mut lines_outside_range: Vec<usize> = Vec::new();
    let mut lines_not_in_diff: Vec<usize> = Vec::new();

    for &line in lines {
        if line == 0 || line > total_lines {
            lines_outside_range.push(line);
        } else if diffable_lines.contains(&line) {
        } else {
            lines_not_in_diff.push(line);
        }
    }

    let all_lines_invalid = !lines_outside_range.is_empty() || !lines_not_in_diff.is_empty();
    let has_valid_lines = lines
        .iter()
        .any(|line| !lines_outside_range.contains(line) && !lines_not_in_diff.contains(line));

    if all_lines_invalid && !has_valid_lines {
        let mut errors: Vec<String> = Vec::new();
        for line in &lines_outside_range {
            errors.push(format!(
                "Line {line} is outside file range (1-{total_lines})"
            ));
        }
        for line in &lines_not_in_diff {
            errors.push(format!("Line {line} is not part of the diff"));
        }
        return Err(Error::InvalidLines {
            message: errors.join("\n"),
        });
    }

    Ok(())
}

fn run(cli: &Cli) -> Result<RunOutput> {
    if cli.lines.is_empty() {
        return Err(Error::NoLinesSpecified);
    }

    let repo_root = git_repo_root()?;

    let diff_output = Command::new("git")
        .args(["diff", "--no-color", "--"])
        .arg(&cli.file)
        .output()?;

    if !diff_output.status.success() {
        return Err(Error::GitDiffFailed {
            stderr: String::from_utf8_lossy(&diff_output.stderr).into_owned(),
        });
    }

    let diff = String::from_utf8(diff_output.stdout)?;

    if diff.is_empty() {
        if cli.file.exists() {
            return Err(Error::NoUnstagedChanges {
                file: cli.file.clone(),
            });
        }
        return Err(Error::FileNotFound {
            file: cli.file.clone(),
        });
    }

    let patch = patch_parse(&diff)?;

    let diffable_lines = patch_diffable_lines(&patch);
    let file_lines_count = if cli.file.exists() {
        Some(file_line_count(&cli.file)?)
    } else {
        None
    };
    let max_diff_line = diffable_lines.iter().copied().max();

    let total_lines = match (file_lines_count, max_diff_line) {
        (Some(file_count), Some(diff_max)) => file_count.max(diff_max),
        (Some(file_count), None) => file_count,
        (None, Some(diff_max)) => diff_max,
        (None, None) => 0,
    };

    validate_lines(&cli.lines, total_lines, &diffable_lines)?;

    let file_lines: HashSet<usize> = cli.lines.iter().copied().collect();
    let patch_indices = patch_file_lines_to_patch_indices(&patch, &file_lines)?;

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
    std::io::Write::write_all(&mut patch_file, patch_str.as_bytes())?;

    let apply_output = Command::new("git")
        .args(["apply", "--cached"])
        .arg(patch_file.path())
        .current_dir(&repo_root)
        .output()?;

    if !apply_output.status.success() {
        return Err(Error::GitApplyFailed {
            stderr: String::from_utf8_lossy(&apply_output.stderr).into_owned(),
            patch: patch_str,
        });
    }

    let staged_lines = patch_staged_lines(&transformed);

    Ok(RunOutput {
        patch: None,
        staged_lines,
    })
}
