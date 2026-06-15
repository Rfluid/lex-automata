//! Command-line surface for `lex-automata`, defined with `clap`'s derive
//! API. The layout mirrors [`docs/reference/cli.md`] one-to-one: three
//! subcommands (`build`, `run`, `viz`) plus `generate-completions`, with the
//! global `--verbose` / `--quiet` / `--color` options.
//!
//! [`docs/reference/cli.md`]: ../../../docs/reference/cli.md

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};
use clap_complete::Shell;

/// Lexical-analyzer generator: compile regular definitions into a lexical
/// analysis table and tokenize source text with it.
#[derive(Debug, Parser)]
#[command(
    name = "lex-automata",
    version,
    about = "Lexical-analyzer generator (regex definitions → DFA table → tokens).",
    propagate_version = true
)]
pub struct Cli {
    #[command(flatten)]
    pub global: GlobalOpts,

    #[command(subcommand)]
    pub command: Command,
}

/// Options available on every subcommand.
#[derive(Debug, Args)]
pub struct GlobalOpts {
    /// Increase log verbosity (repeatable: -v, -vv, -vvv).
    #[arg(short, long, global = true, action = clap::ArgAction::Count)]
    pub verbose: u8,

    /// Silence informational output (errors still print).
    #[arg(short, long, global = true)]
    pub quiet: bool,

    /// Color mode for log output.
    #[arg(long, global = true, value_enum, default_value_t = ColorMode::Auto)]
    pub color: ColorMode,
}

/// `--color` policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Default)]
pub enum ColorMode {
    /// Color when stderr is a terminal.
    #[default]
    Auto,
    /// Always color.
    Always,
    /// Never color.
    Never,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Compile a regex-defs file into a lexical-analysis table.
    Build(BuildArgs),

    /// Tokenize a source text against a previously built table.
    Run(RunArgs),

    /// Visualize an intermediate DFA or the final lex table.
    Viz {
        #[command(subcommand)]
        target: VizTarget,
    },

    /// Generate a shell completion script on stdout.
    GenerateCompletions {
        /// Target shell (bash, zsh, fish, …).
        shell: Shell,
    },
}

/// `lex-automata build <DEFS> --out <TABLE> [--format <FMT>]`.
#[derive(Debug, Args)]
pub struct BuildArgs {
    /// Path to the regex-defs file (see reference/input-format.md).
    pub defs: PathBuf,

    /// Where to write the compiled table.
    #[arg(short, long)]
    pub out: PathBuf,

    /// On-disk table format.
    #[arg(long, value_enum, default_value_t = TableFormat::Json)]
    pub format: TableFormat,

    /// Also write the per-definition DFAs and the pre-determinization NFA
    /// into this directory, one file per artefact.
    #[arg(long)]
    pub keep_intermediate: Option<PathBuf>,
}

/// On-disk lex-table serialization format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Default)]
pub enum TableFormat {
    /// JSON (default).
    #[default]
    Json,
    /// TOML.
    Toml,
}

/// `lex-automata run <TABLE> <INPUT> [--out <TOKENS>]`.
#[derive(Debug, Args)]
pub struct RunArgs {
    /// Path to the compiled lex table.
    pub table: PathBuf,

    /// Path to the source text. Use `-` for stdin.
    pub input: PathBuf,

    /// Where to write the token list. Defaults to stdout.
    #[arg(short, long)]
    pub out: Option<PathBuf>,

    /// Whitespace policy for splitting lexemes.
    #[arg(long, value_enum, default_value_t = SeparatorArg::Any)]
    pub separator: SeparatorArg,

    /// What to do on the first unrecognised lexeme.
    #[arg(long, value_enum, default_value_t = ErrorModeArg::Continue)]
    pub error_mode: ErrorModeArg,
}

/// `--separator` policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Default)]
pub enum SeparatorArg {
    /// Split on any Unicode whitespace (default).
    #[default]
    Any,
    /// Split on `\n` only.
    Newline,
}

/// `--error-mode` policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Default)]
pub enum ErrorModeArg {
    /// Stop at the first `<_, erro!>`.
    Stop,
    /// Emit all tokens, errors included (default).
    #[default]
    Continue,
}

#[derive(Debug, Subcommand)]
pub enum VizTarget {
    /// Render per-definition DFA(s) from a regex-defs file.
    Dfa(VizDfaArgs),
    /// Render the final lex table.
    Table(VizTableArgs),
}

/// `lex-automata viz dfa <DEFS> [--name <ID>] [--format <FMT>]`.
#[derive(Debug, Args)]
pub struct VizDfaArgs {
    /// Path to the regex-defs file.
    pub defs: PathBuf,

    /// Render only the DFA for the named definition. If omitted, every
    /// definition's DFA is rendered in declaration order.
    #[arg(short, long)]
    pub name: Option<String>,

    /// Which construction stage to render: the minimized DFA (default) or the
    /// raw Aho followpos DFA, before minimization.
    #[arg(long, value_enum, default_value_t = DfaStage::Min)]
    pub stage: DfaStage,

    /// Output format.
    #[arg(short, long, value_enum, default_value_t = VizFormat::Ascii)]
    pub format: VizFormat,
}

/// Which DFA construction stage `viz dfa` renders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Default)]
pub enum DfaStage {
    /// The minimized DFA (default).
    #[default]
    Min,
    /// The raw Aho followpos DFA, before minimization.
    Aho,
}

/// `lex-automata viz table <TABLE> [--format <FMT>]`.
#[derive(Debug, Args)]
pub struct VizTableArgs {
    /// Path to the compiled lex table.
    pub table: PathBuf,

    /// Output format.
    #[arg(short, long, value_enum, default_value_t = VizFormat::Ascii)]
    pub format: VizFormat,
}

/// Visualization output format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Default)]
pub enum VizFormat {
    /// ASCII transition table (default).
    #[default]
    Ascii,
    /// Graphviz DOT.
    Dot,
}
