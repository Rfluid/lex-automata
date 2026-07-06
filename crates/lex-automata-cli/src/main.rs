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

use cli::{Cli, Command, GrammarCommand, GrammarVizTarget, VizTarget};

/// Restore the default `SIGPIPE` disposition.
///
/// Rust ignores `SIGPIPE` at startup, which turns a closed downstream pipe
/// (e.g. `lex-automata viz … | head`) into an `ErrorKind::BrokenPipe` that
/// `print!` unwraps into a panic. Resetting to `SIG_DFL` makes the kernel
/// terminate us silently instead — the conventional Unix CLI behaviour.
#[cfg(unix)]
fn reset_sigpipe() {
    // SAFETY: `signal` with `SIG_DFL` is async-signal-safe and called once,
    // before any threads are spawned.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
}

#[cfg(not(unix))]
fn reset_sigpipe() {}

fn main() {
    reset_sigpipe();

    let cli = Cli::parse();
    commands::init_logging(&cli.global);

    let code = match &cli.command {
        Command::Build(args) => commands::build(args),
        Command::Run(args) => commands::run(args),
        Command::Viz { target } => match target {
            VizTarget::Dfa(args) => commands::viz_dfa(args),
            VizTarget::Table(args) => commands::viz_table(args),
        },
        Command::Grammar { command } => match command {
            GrammarCommand::Build(args) => commands::grammar_build(args),
            GrammarCommand::Parse(args) => commands::grammar_parse(args),
            GrammarCommand::Viz { target } => match target {
                GrammarVizTarget::Automaton(args) => commands::grammar_viz_automaton(args),
                GrammarVizTarget::Table(args) => commands::grammar_viz_table(args),
            },
        },
        Command::Compile(args) => commands::compile(args),
        Command::GenerateCompletions { shell } => commands::generate_completions(*shell),
    };

    std::process::exit(code);
}
