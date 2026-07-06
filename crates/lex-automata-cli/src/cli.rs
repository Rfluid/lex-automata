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

    /// SLR parser generator (part 2): build a parse table from a grammar,
    /// parse a token list, or visualize the automaton/table.
    Grammar {
        #[command(subcommand)]
        command: GrammarCommand,
    },

    /// Integrated pipeline: lex a source file, run it through the symbol
    /// table, then parse the resulting tokens with an SLR grammar.
    Compile(CompileArgs),

    /// Generate a shell completion script on stdout.
    GenerateCompletions {
        /// Target shell (bash, zsh, fish, …).
        shell: Shell,
    },
}

/// Subcommands of `lex-automata grammar` (the part-2 parser generator).
#[derive(Debug, Subcommand)]
pub enum GrammarCommand {
    /// Compile a grammar file into an SLR parse table (design interface).
    Build(GrammarBuildArgs),

    /// Parse a token list against a built parse table (execution interface).
    Parse(GrammarParseArgs),

    /// Visualize the LR(0) automaton or the SLR parse table.
    Viz {
        #[command(subcommand)]
        target: GrammarVizTarget,
    },
}

/// `lex-automata grammar build <GRAMMAR> [--out <TABLE>] [--format <FMT>]`.
#[derive(Debug, Args)]
pub struct GrammarBuildArgs {
    /// Path to the grammar file (see reference/grammar-format.md).
    pub grammar: PathBuf,

    /// Where to write the compiled SLR parse table. Defaults to stdout.
    #[arg(short, long)]
    pub out: Option<PathBuf>,

    /// On-disk table format.
    #[arg(long, value_enum, default_value_t = TableFormat::Json)]
    pub format: TableFormat,
}

/// `lex-automata grammar parse <TABLE> <TOKENS> [--out <TRACE>]`.
#[derive(Debug, Args)]
pub struct GrammarParseArgs {
    /// Path to the compiled SLR parse table.
    pub table: PathBuf,

    /// Path to the token list (lexer `<lexeme, pattern>` output). Use `-` for
    /// stdin.
    pub tokens: PathBuf,

    /// Where to write the parse report. Defaults to stdout.
    #[arg(short, long)]
    pub out: Option<PathBuf>,
}

#[derive(Debug, Subcommand)]
pub enum GrammarVizTarget {
    /// Render the LR(0) automaton (item sets + GOTO) from a grammar file.
    Automaton(GrammarVizAutomatonArgs),
    /// Render the SLR ACTION/GOTO table from a built parse table.
    Table(GrammarVizTableArgs),
}

/// `lex-automata grammar viz automaton <GRAMMAR> [--format <FMT>]`.
#[derive(Debug, Args)]
pub struct GrammarVizAutomatonArgs {
    /// Path to the grammar file.
    pub grammar: PathBuf,

    /// Output format.
    #[arg(short, long, value_enum, default_value_t = VizFormat::Ascii)]
    pub format: VizFormat,
}

/// `lex-automata grammar viz table <TABLE> [--format <FMT>]`.
#[derive(Debug, Args)]
pub struct GrammarVizTableArgs {
    /// Path to the compiled SLR parse table.
    pub table: PathBuf,

    /// Output format.
    #[arg(short, long, value_enum, default_value_t = VizFormat::Ascii)]
    pub format: VizFormat,
}

/// `lex-automata compile --defs <REGEX> --grammar <GRAMMAR> [--reserved <FILE>] <SOURCE>`.
#[derive(Debug, Args)]
pub struct CompileArgs {
    /// Path to the regex-defs file (the lexer's input).
    #[arg(long)]
    pub defs: PathBuf,

    /// Path to the grammar file (the parser's input).
    #[arg(long)]
    pub grammar: PathBuf,

    /// Optional reserved-words file: each word is seeded into the symbol
    /// table with category `PR`.
    #[arg(long)]
    pub reserved: Option<PathBuf>,

    /// Path to the source program. Use `-` for stdin.
    pub source: PathBuf,

    /// Lexer whitespace policy for splitting lexemes.
    #[arg(long, value_enum, default_value_t = SeparatorArg::Any)]
    pub separator: SeparatorArg,

    /// Lexical-category names that the symbol table interns as identifiers
    /// (repeatable). Defaults to `id` when omitted.
    #[arg(long)]
    pub open_class: Vec<String>,

    /// Where to write the report. Defaults to stdout.
    #[arg(short, long)]
    pub out: Option<PathBuf>,
}

/// `lex-automata build <DEFS> [--out <TABLE>] [--format <FMT>]`.
#[derive(Debug, Args)]
pub struct BuildArgs {
    /// Path to the regex-defs file (see reference/input-format.md).
    pub defs: PathBuf,

    /// Where to write the compiled table. Defaults to stdout.
    #[arg(short, long)]
    pub out: Option<PathBuf>,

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
