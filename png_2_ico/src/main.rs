mod cli;
mod converter;

use clap::Parser;
use std::process::ExitCode;

fn main() -> ExitCode {
    let cli = cli::Cli::parse();
    converter::run(cli, &mut std::io::stdout(), &mut std::io::stderr())
}
