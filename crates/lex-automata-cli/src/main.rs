//! `lex-automata` — command-line front-end for the lexical-analyzer
//! generator framework.
//!
//! Thin by design: parse arguments, set up logging, dispatch to one of the
//! [`commands`], and exit with the code that command returns. All regex and
//! automata logic lives in `lex-automata-core`; this binary only does
//! argument parsing, file I/O, and rendering.

mod cli;
mod commands;

use clap::Parser;

use cli::{Cli, Command, VizTarget};

fn main() {
    let cli = Cli::parse();
    commands::init_logging(&cli.global);

    let code = match &cli.command {
        Command::Build(args) => commands::build(args),
        Command::Run(args) => commands::run(args),
        Command::Viz { target } => match target {
            VizTarget::Dfa(args) => commands::viz_dfa(args),
            VizTarget::Table(args) => commands::viz_table(args),
        },
        Command::GenerateCompletions { shell } => commands::generate_completions(*shell),
    };

    std::process::exit(code);
}
