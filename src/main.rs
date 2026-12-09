mod commands;
mod core;
mod utils;

use std::process::ExitCode;

use clap::Parser as _;
use commands::{add, version};
use utils::output::Output;

#[derive(Debug, clap::Parser)]
#[command(name = "git-add-lines")]
#[command(version = version::text())]
#[command(about = "Stage specific lines from a file")]
#[command(
    long_about = "Stage specific lines from a file by diff line number.\n\n\
    Run with just a filename to see the numbered diff. \
    Line numbers are 1-indexed positions within the diff body. \
    Only changed lines (additions and deletions) can be staged. \
    Ranges are inclusive and skip unchanged lines."
)]
#[command(after_help = "Examples:\n  \
    git-add-lines src/main.rs          Show numbered diff\n  \
    git-add-lines src/main.rs 2 3 5    Stage diff lines 2, 3, and 5\n  \
    git-add-lines src/main.rs 2-5 8    Stage changed diff lines 2 through 5 and line 8")]
#[command(args_conflicts_with_subcommands = true)]
struct Arguments {
    #[command(flatten)]
    add: add::Arguments,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Clone, Copy, Debug, clap::Subcommand)]
enum Command {
    #[command(about = "Show version and build metadata")]
    Version,
}

fn run(arguments: &Arguments) -> Output {
    match arguments.command {
        Some(Command::Version) => version::run(),
        None => add::run(&arguments.add),
    }
}

fn main() -> ExitCode {
    let arguments = Arguments::parse();
    let output = run(&arguments);
    if output.success {
        print!("{}", output.text);
        return ExitCode::SUCCESS;
    }
    eprint!("{}", output.text);
    ExitCode::FAILURE
}
