mod error;
mod patch;

use std::collections::HashSet;
use std::path::PathBuf;
use std::process::Command;

use clap::Parser;

use crate::error::{Error, Result};
use crate::patch::{
    StagedLine, StagedLineKind, TransformOpts, patch_file_lines_to_patch_indices,
    patch_format_plain, patch_parse, patch_staged_lines, patch_transform,
};

#[derive(Parser)]
#[command(name = "git-lines")]
#[command(version)]
#[command(about = "Stage specific lines from a file")]
#[command(long_about = "Stage specific lines from a file by line number.\n\n\
    Line numbers are 1-indexed and correspond to the current state of the file \
    (the \"new\" side of the diff). Only lines that are part of the unstaged diff \
    can be staged.")]
#[command(after_help = "Examples:\n  git-lines src/main.rs 10 15 20    Stage lines 10, 15, and 20")]
struct Cli {
    #[arg(help = "File to stage lines from")]
    file: PathBuf,

    #[arg(help = "Line numbers to stage (1-indexed)")]
    lines: Vec<usize>,
}

struct RunOutput {
    staged_lines: Vec<StagedLine>,
    warning: Option<String>,
}

fn main() {
    let cli = Cli::parse();

    match run(&cli) {
        Ok(output) => {
            if let Some(warning) = output.warning {
                eprintln!("Warning: {warning}");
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
        return Err(Error::NoUnstagedChanges {
            file: cli.file.clone(),
        });
    }

    let patch = patch_parse(&diff)?;

    let file_lines: HashSet<usize> = cli.lines.iter().copied().collect();
    let patch_indices = patch_file_lines_to_patch_indices(&patch, &file_lines)?;

    if patch_indices.is_empty() {
        let lines_str = cli
            .lines
            .iter()
            .map(std::string::ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        return Err(Error::LinesNotInDiff { lines: lines_str });
    }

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

    let mut patch_file = tempfile::Builder::new()
        .prefix("git-lines-")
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
        staged_lines,
        warning: None,
    })
}
