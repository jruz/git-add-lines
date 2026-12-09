use std::path::{Path, PathBuf};

use crate::core::{patch, selection, stage};
use crate::utils::output::Output;

#[derive(Debug, clap::Args)]
#[group(id = "add")]
pub struct Arguments {
    #[arg(long, help = "Show patch without staging")]
    dry_run: bool,

    #[arg(help = "File to stage lines from")]
    file: Option<PathBuf>,

    #[arg(
        help = "Diff line numbers or inclusive ranges to stage (1-indexed, e.g. 2-5)",
        value_parser = selection::parse
    )]
    lines: Vec<selection::Item>,
}

fn failure(message: &str) -> Output {
    Output {
        success: false,
        text: format!("Error: {message}\n"),
    }
}

fn staged_line_text(line: &patch::StagedLine) -> String {
    let prefix = match line.kind {
        patch::StagedLineKind::Addition => "+",
        patch::StagedLineKind::Deletion => "-",
    };
    format!("  {prefix}{}: {}\n", line.line_number, line.content)
}

fn staged_text(file: &Path, staged_lines: &[patch::StagedLine]) -> String {
    let summary = format!(
        "Staged {} line(s) from {}\n",
        staged_lines.len(),
        file.display()
    );
    let lines: String = staged_lines.iter().map(staged_line_text).collect();
    format!("{summary}{lines}")
}

fn outcome_output(file: &Path, outcome: stage::Outcome) -> Output {
    let text = match outcome {
        stage::Outcome::Patch(patch_text) => patch_text,
        stage::Outcome::Staged(staged_lines) => staged_text(file, &staged_lines),
    };
    Output {
        success: true,
        text,
    }
}

pub fn run(arguments: &Arguments) -> Output {
    let Some(file) = &arguments.file else {
        return failure("file argument is required");
    };
    let request = stage::Request {
        dry_run: arguments.dry_run,
        file,
        lines: &arguments.lines,
    };
    match stage::run(&request) {
        Ok(outcome) => outcome_output(file, outcome),
        Err(error) => {
            let message = error.to_string();
            failure(&message)
        }
    }
}
