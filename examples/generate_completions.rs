use std::io;

use clap::{CommandFactory, Parser};
use clap_complete::{Generator, Shell};
use omniline::cli::Cli;

#[derive(Parser)]
struct Args {
    #[arg(value_enum)]
    shell: Shell,
}

fn main() -> io::Result<()> {
    let mut command = Cli::command().bin_name("omniline");
    command.build();
    Args::parse()
        .shell
        .try_generate(&command, &mut io::stdout().lock())
}
