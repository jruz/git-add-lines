mod patch;

use std::collections::HashSet;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::Command;
use std::process::Stdio;

use clap::Parser;
use color_eyre::Result;
use color_eyre::eyre::bail;

use crate::patch::Patch;
use crate::patch::TransformOpts;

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
    lines: Vec<u32>,
}

fn main() -> Result<()> {
    color_eyre::install()?;

    let cli = Cli::parse();

    if cli.lines.is_empty() {
        bail!("No lines specified to stage");
    }

    let diff_output = Command::new("git")
        .args(["diff", "--no-color", "--"])
        .arg(&cli.file)
        .output()?;

    if !diff_output.status.success() {
        let stderr = String::from_utf8_lossy(&diff_output.stderr);
        bail!("git diff failed: {stderr}");
    }

    let diff = String::from_utf8(diff_output.stdout)?;

    if diff.is_empty() {
        bail!("No unstaged changes in {}", cli.file.display());
    }

    let patch = Patch::parse(&diff)?;

    let file_lines: HashSet<u32> = cli.lines.iter().copied().collect();
    let patch_indices = patch.file_lines_to_patch_indices(&file_lines);

    if patch_indices.is_empty() {
        bail!(
            "None of the specified lines ({}) are part of the diff",
            cli.lines
                .iter()
                .map(std::string::ToString::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        );
    }

    let transformed = patch.transform(&TransformOpts {
        file_name_override: None,
        included_line_indices: patch_indices,
        reverse: false,
    });

    let patch_str = transformed.format_plain();

    if patch_str.is_empty() {
        bail!("No matching lines found in the diff");
    }

    let mut apply = Command::new("git")
        .args(["apply", "--cached", "-"])
        .stdin(Stdio::piped())
        .spawn()?;

    if let Some(stdin) = apply.stdin.as_mut() {
        stdin.write_all(patch_str.as_bytes())?;
    }

    let status = apply.wait()?;

    if !status.success() {
        eprintln!("Generated patch:\n{patch_str}");
        bail!("git apply failed");
    }

    println!(
        "Staged line(s) {} from {}",
        cli.lines
            .iter()
            .map(std::string::ToString::to_string)
            .collect::<Vec<_>>()
            .join(", "),
        cli.file.display()
    );

    Ok(())
}
