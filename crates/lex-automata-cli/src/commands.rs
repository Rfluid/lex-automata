//! Implementations of the four subcommands, plus logging setup.
//!
//! Each command returns the process exit code it wants. The mapping follows
//! [`docs/reference/cli.md`]:
//!
//! - `build`: `0` ok · `2` parse error · `3` internal · `4` I/O.
//! - `run`:   `0` ok · `1` an `erro!` token was emitted · `4` I/O.
//!
//! [`docs/reference/cli.md`]: ../../../docs/reference/cli.md

use std::collections::BTreeSet;
use std::fs;
use std::io::{self, IsTerminal, Read};
use std::path::Path;

use clap::CommandFactory;
use clap_complete::Shell;
use tracing::info;

use lex_automata_core::lex::{ErrorMode, Separator};
use lex_automata_core::slr::viz::{
    automaton_to_ascii, automaton_to_dot, table_to_ascii as slr_table_to_ascii,
    table_to_dot as slr_table_to_dot,
};
use lex_automata_core::viz::{dfa_to_ascii, dfa_to_dot, table_to_ascii, table_to_dot};
use lex_automata_core::{
    Artifacts, LexTable, Lexer, SlrTable, SymbolTable, Token, compile_with_artifacts,
    dfa_from_regex, minimize, parse_definitions, parse_grammar, parse_tokens,
};

use crate::cli::{
    BuildArgs, Cli, ColorMode, CompileArgs, DfaStage, ErrorModeArg, GlobalOpts, GrammarBuildArgs,
    GrammarParseArgs, GrammarVizAutomatonArgs, GrammarVizTableArgs, RunArgs, SeparatorArg,
    TableFormat, VizDfaArgs, VizFormat, VizTableArgs,
};

/// Table written successfully / all lexemes recognised.
pub const EXIT_OK: i32 = 0;
/// `run` emitted at least one `<_, erro!>` token.
pub const EXIT_ERROR_TOKEN: i32 = 1;
/// Parse error in the regex-defs file.
pub const EXIT_PARSE: i32 = 2;
/// Internal pipeline error (should not happen).
pub const EXIT_INTERNAL: i32 = 3;
/// I/O error reading inputs or writing outputs.
pub const EXIT_IO: i32 = 4;
/// Grammar is not SLR(1): table construction hit a conflict.
pub const EXIT_CONFLICT: i32 = 5;

/// Initialize the `tracing` subscriber from the global options and
/// `RUST_LOG`. Verbosity floor: `-q` → errors, default → warnings, `-v` →
/// info, `-vv` → debug, `-vvv+` → trace. `RUST_LOG`, when set, overrides.
pub fn init_logging(opts: &GlobalOpts) {
    use tracing_subscriber::{EnvFilter, fmt};

    let default_level = if opts.quiet {
        "error"
    } else {
        match opts.verbose {
            0 => "warn",
            1 => "info",
            2 => "debug",
            _ => "trace",
        }
    };

    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(default_level));

    let use_color = match opts.color {
        ColorMode::Always => true,
        ColorMode::Never => false,
        ColorMode::Auto => io::stderr().is_terminal(),
    };

    let _ = fmt()
        .with_env_filter(filter)
        .with_writer(io::stderr)
        .with_ansi(use_color)
        .without_time()
        .try_init();
}

/// `lex-automata build` — compile a regex-defs file into a lex table.
pub fn build(args: &BuildArgs) -> i32 {
    let source = match fs::read_to_string(&args.defs) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("error: cannot read {}: {error}", args.defs.display());
            return EXIT_IO;
        }
    };

    let definitions = match parse_definitions(&source) {
        Ok(definitions) => definitions,
        Err(error) => {
            // RegexError renders as `line:column: message`; prefix the path.
            eprintln!("error: {}:{error}", args.defs.display());
            return EXIT_PARSE;
        }
    };

    let artifacts = compile_with_artifacts(&definitions);

    let serialized = match args.format {
        TableFormat::Json => {
            serde_json::to_string_pretty(&artifacts.table).map_err(|e| e.to_string())
        }
        TableFormat::Toml => toml::to_string(&artifacts.table).map_err(|e| e.to_string()),
    };
    let serialized = match serialized {
        Ok(text) => text,
        Err(error) => {
            eprintln!("error: failed to serialize lex table: {error}");
            return EXIT_INTERNAL;
        }
    };

    if let Err(error) = fs::write(&args.out, format!("{serialized}\n")) {
        eprintln!("error: cannot write {}: {error}", args.out.display());
        return EXIT_IO;
    }

    if let Some(dir) = &args.keep_intermediate
        && let Err(code) = write_intermediates(dir, &artifacts)
    {
        return code;
    }

    info!(
        states = artifacts.table.state_count(),
        "wrote lex table to {}",
        args.out.display()
    );
    EXIT_OK
}

/// Write the per-definition DFAs and the union NFA into `dir`.
fn write_intermediates(dir: &Path, artifacts: &Artifacts) -> Result<(), i32> {
    if let Err(error) = fs::create_dir_all(dir) {
        eprintln!("error: cannot create {}: {error}", dir.display());
        return Err(EXIT_IO);
    }

    for (name, dfa) in &artifacts.per_definition {
        let path = dir.join(format!("dfa-{name}.txt"));
        if let Err(error) = fs::write(&path, dfa.to_string()) {
            eprintln!("error: cannot write {}: {error}", path.display());
            return Err(EXIT_IO);
        }
    }

    let nfa_path = dir.join("union-nfa.txt");
    if let Err(error) = fs::write(&nfa_path, artifacts.union.to_string()) {
        eprintln!("error: cannot write {}: {error}", nfa_path.display());
        return Err(EXIT_IO);
    }

    info!("wrote intermediates to {}", dir.display());
    Ok(())
}

/// `lex-automata run` — tokenize a source text against a built table.
pub fn run(args: &RunArgs) -> i32 {
    let table = match load_table(&args.table) {
        Ok(table) => table,
        Err(code) => return code,
    };

    let input = match read_input(&args.input) {
        Ok(input) => input,
        Err(code) => return code,
    };

    let lexer = Lexer::from_table(&table);
    let tokens = lexer.tokenize(
        &input,
        separator(args.separator),
        error_mode(args.error_mode),
    );

    let mut rendered = String::new();
    for token in &tokens {
        rendered.push_str(&token.to_string());
        rendered.push('\n');
    }

    match &args.out {
        Some(path) => {
            if let Err(error) = fs::write(path, &rendered) {
                eprintln!("error: cannot write {}: {error}", path.display());
                return EXIT_IO;
            }
        }
        None => print!("{rendered}"),
    }

    if tokens.iter().any(Token::is_error) {
        EXIT_ERROR_TOKEN
    } else {
        EXIT_OK
    }
}

/// `lex-automata viz dfa` — render per-definition DFA(s).
pub fn viz_dfa(args: &VizDfaArgs) -> i32 {
    let source = match fs::read_to_string(&args.defs) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("error: cannot read {}: {error}", args.defs.display());
            return EXIT_IO;
        }
    };

    let definitions = match parse_definitions(&source) {
        Ok(definitions) => definitions,
        Err(error) => {
            eprintln!("error: {}:{error}", args.defs.display());
            return EXIT_PARSE;
        }
    };

    let selected: Vec<_> = match &args.name {
        Some(name) => definitions.iter().filter(|d| &d.name == name).collect(),
        None => definitions.iter().collect(),
    };

    if let Some(name) = &args.name
        && selected.is_empty()
    {
        eprintln!(
            "error: no definition named `{name}` in {}",
            args.defs.display()
        );
        return EXIT_PARSE;
    }

    let mut output = String::new();
    for (index, definition) in selected.iter().enumerate() {
        if index > 0 {
            output.push('\n');
        }
        let raw = dfa_from_regex(&definition.regex);
        let dfa = match args.stage {
            DfaStage::Min => minimize(&raw),
            DfaStage::Aho => raw,
        };
        match args.format {
            VizFormat::Ascii => {
                output.push_str(&format!("# {}\n", definition.name));
                output.push_str(&dfa_to_ascii(&dfa));
            }
            VizFormat::Dot => output.push_str(&dfa_to_dot(&dfa)),
        }
    }
    print!("{output}");
    EXIT_OK
}

/// `lex-automata viz table` — render the final lex table.
pub fn viz_table(args: &VizTableArgs) -> i32 {
    let table = match load_table(&args.table) {
        Ok(table) => table,
        Err(code) => return code,
    };

    let output = match args.format {
        VizFormat::Ascii => table_to_ascii(&table),
        VizFormat::Dot => table_to_dot(&table),
    };
    print!("{output}");
    EXIT_OK
}

/// `lex-automata generate-completions` — emit a completion script on stdout.
pub fn generate_completions(shell: Shell) -> i32 {
    let mut command = Cli::command();
    clap_complete::generate(shell, &mut command, "lex-automata", &mut io::stdout());
    EXIT_OK
}

/// Load a lex table from disk, trying JSON first then TOML. A read or parse
/// failure maps to [`EXIT_IO`] (the only error code `run`/`viz table` expose
/// for table problems).
fn load_table(path: &Path) -> Result<LexTable, i32> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("error: cannot read {}: {error}", path.display());
            return Err(EXIT_IO);
        }
    };

    if let Ok(table) = serde_json::from_str::<LexTable>(&text) {
        return Ok(table);
    }
    match toml::from_str::<LexTable>(&text) {
        Ok(table) => Ok(table),
        Err(error) => {
            eprintln!("error: cannot parse lex table {}: {error}", path.display());
            Err(EXIT_IO)
        }
    }
}

/// Read the source text from a file, or from stdin when `path` is `-`.
fn read_input(path: &Path) -> Result<String, i32> {
    if path.as_os_str() == "-" {
        let mut buffer = String::new();
        return match io::stdin().read_to_string(&mut buffer) {
            Ok(_) => Ok(buffer),
            Err(error) => {
                eprintln!("error: cannot read stdin: {error}");
                Err(EXIT_IO)
            }
        };
    }
    match fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(error) => {
            eprintln!("error: cannot read {}: {error}", path.display());
            Err(EXIT_IO)
        }
    }
}

fn separator(arg: SeparatorArg) -> Separator {
    match arg {
        SeparatorArg::Any => Separator::Any,
        SeparatorArg::Newline => Separator::Newline,
    }
}

fn error_mode(arg: ErrorModeArg) -> ErrorMode {
    match arg {
        ErrorModeArg::Stop => ErrorMode::Stop,
        ErrorModeArg::Continue => ErrorMode::Continue,
    }
}

// ============================================================================
// Part 2 — SLR parser generator
// ============================================================================

/// `lex-automata grammar build` — compile a grammar file into an SLR table.
pub fn grammar_build(args: &GrammarBuildArgs) -> i32 {
    let source = match fs::read_to_string(&args.grammar) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("error: cannot read {}: {error}", args.grammar.display());
            return EXIT_IO;
        }
    };

    let grammar = match parse_grammar(&source) {
        Ok(grammar) => grammar,
        Err(error) => {
            // GrammarError renders as `line: message`; prefix the path.
            eprintln!("error: {}:{error}", args.grammar.display());
            return EXIT_PARSE;
        }
    };

    let table = match SlrTable::build(&grammar) {
        Ok(table) => table,
        Err(error) => {
            eprintln!("error: {}: {error}", args.grammar.display());
            return EXIT_CONFLICT;
        }
    };

    let serialized = match args.format {
        TableFormat::Json => serde_json::to_string_pretty(&table).map_err(|e| e.to_string()),
        TableFormat::Toml => toml::to_string(&table).map_err(|e| e.to_string()),
    };
    let serialized = match serialized {
        Ok(text) => text,
        Err(error) => {
            eprintln!("error: failed to serialize parse table: {error}");
            return EXIT_INTERNAL;
        }
    };

    if let Err(error) = fs::write(&args.out, format!("{serialized}\n")) {
        eprintln!("error: cannot write {}: {error}", args.out.display());
        return EXIT_IO;
    }

    info!(
        states = table.state_count(),
        "wrote SLR parse table to {}",
        args.out.display()
    );
    EXIT_OK
}

/// `lex-automata grammar parse` — parse a token list against a built table.
pub fn grammar_parse(args: &GrammarParseArgs) -> i32 {
    let table = match load_parse_table(&args.table) {
        Ok(table) => table,
        Err(code) => return code,
    };

    let tokens_text = match read_input(&args.tokens) {
        Ok(text) => text,
        Err(code) => return code,
    };

    let tokens = parse_token_file(&tokens_text);
    let outcome = parse_tokens(&table, &tokens);
    let report = outcome.report(&table);

    if let Err(code) = emit(&args.out, &report) {
        return code;
    }
    if outcome.is_accept() {
        EXIT_OK
    } else {
        EXIT_ERROR_TOKEN
    }
}

/// `lex-automata grammar viz automaton` — render the LR(0) automaton.
pub fn grammar_viz_automaton(args: &GrammarVizAutomatonArgs) -> i32 {
    let source = match fs::read_to_string(&args.grammar) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("error: cannot read {}: {error}", args.grammar.display());
            return EXIT_IO;
        }
    };
    let grammar = match parse_grammar(&source) {
        Ok(grammar) => grammar,
        Err(error) => {
            eprintln!("error: {}:{error}", args.grammar.display());
            return EXIT_PARSE;
        }
    };
    let output = match args.format {
        VizFormat::Ascii => automaton_to_ascii(&grammar),
        VizFormat::Dot => automaton_to_dot(&grammar),
    };
    print!("{output}");
    EXIT_OK
}

/// `lex-automata grammar viz table` — render the SLR ACTION/GOTO table.
pub fn grammar_viz_table(args: &GrammarVizTableArgs) -> i32 {
    let table = match load_parse_table(&args.table) {
        Ok(table) => table,
        Err(code) => return code,
    };
    let output = match args.format {
        VizFormat::Ascii => slr_table_to_ascii(&table),
        VizFormat::Dot => slr_table_to_dot(&table),
    };
    print!("{output}");
    EXIT_OK
}

/// `lex-automata compile` — lex a source, run it through the symbol table,
/// then parse the resulting tokens with an SLR grammar.
pub fn compile(args: &CompileArgs) -> i32 {
    // 1. Build the lexer from the regex defs.
    let defs_source = match fs::read_to_string(&args.defs) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("error: cannot read {}: {error}", args.defs.display());
            return EXIT_IO;
        }
    };
    let definitions = match parse_definitions(&defs_source) {
        Ok(definitions) => definitions,
        Err(error) => {
            eprintln!("error: {}:{error}", args.defs.display());
            return EXIT_PARSE;
        }
    };
    let lex_table = compile_with_artifacts(&definitions).table;

    // 2. Build the SLR parse table from the grammar.
    let grammar_source = match fs::read_to_string(&args.grammar) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("error: cannot read {}: {error}", args.grammar.display());
            return EXIT_IO;
        }
    };
    let grammar = match parse_grammar(&grammar_source) {
        Ok(grammar) => grammar,
        Err(error) => {
            eprintln!("error: {}:{error}", args.grammar.display());
            return EXIT_PARSE;
        }
    };
    let parse_table = match SlrTable::build(&grammar) {
        Ok(table) => table,
        Err(error) => {
            eprintln!("error: {}: {error}", args.grammar.display());
            return EXIT_CONFLICT;
        }
    };

    // 3. Seed the symbol table with the reserved words.
    let reserved = match &args.reserved {
        Some(path) => match fs::read_to_string(path) {
            Ok(text) => read_word_list(&text),
            Err(error) => {
                eprintln!("error: cannot read {}: {error}", path.display());
                return EXIT_IO;
            }
        },
        None => Vec::new(),
    };
    let mut symbols = SymbolTable::with_reserved(reserved);

    // Open classes interned as identifiers (default {"id"}).
    let open_classes: BTreeSet<String> = if args.open_class.is_empty() {
        BTreeSet::from(["id".to_string()])
    } else {
        args.open_class.iter().cloned().collect()
    };

    // 4. Lex the source, then reclassify each token through the symbol table.
    let source = match read_input(&args.source) {
        Ok(text) => text,
        Err(code) => return code,
    };
    let lexer = Lexer::from_table(&lex_table);
    let raw = lexer.tokenize(&source, separator(args.separator), ErrorMode::Continue);
    let lex_failed = raw.iter().any(Token::is_error);
    let tokens: Vec<Token> = raw
        .iter()
        .map(|token| symbols.classify(token, &open_classes))
        .collect();

    // 5. Parse the classified tokens.
    let outcome = parse_tokens(&parse_table, &tokens);

    // 6. Report: token stream, symbol table, parse result.
    let mut report = String::from("tokens:\n");
    for token in &tokens {
        report.push_str(&token.to_string());
        report.push('\n');
    }
    report.push_str("\nsymbol table:\n");
    report.push_str(&symbols.to_string());
    report.push_str("\nparse:\n");
    report.push_str(&outcome.report(&parse_table));

    if let Err(code) = emit(&args.out, &report) {
        return code;
    }
    if lex_failed || !outcome.is_accept() {
        EXIT_ERROR_TOKEN
    } else {
        EXIT_OK
    }
}

/// Load an SLR parse table from disk, trying JSON first then TOML.
fn load_parse_table(path: &Path) -> Result<SlrTable, i32> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("error: cannot read {}: {error}", path.display());
            return Err(EXIT_IO);
        }
    };
    if let Ok(table) = serde_json::from_str::<SlrTable>(&text) {
        return Ok(table);
    }
    match toml::from_str::<SlrTable>(&text) {
        Ok(table) => Ok(table),
        Err(error) => {
            eprintln!(
                "error: cannot parse parse table {}: {error}",
                path.display()
            );
            Err(EXIT_IO)
        }
    }
}

/// Parse a lexer token-list file (`<lexeme, pattern>` per line) into tokens.
/// Blank lines and `#` comments are ignored; a `erro!` pattern becomes an
/// error token (`pattern = None`). Unparseable lines are skipped leniently.
fn parse_token_file(text: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let inner = trimmed
            .strip_prefix('<')
            .and_then(|s| s.strip_suffix('>'))
            .unwrap_or(trimmed);
        if let Some((lexeme, pattern)) = inner.rsplit_once(", ") {
            let lexeme = lexeme.trim().to_string();
            let pattern = pattern.trim();
            tokens.push(Token {
                lexeme,
                pattern: if pattern == "erro!" {
                    None
                } else {
                    Some(pattern.to_string())
                },
            });
        }
    }
    tokens
}

/// Read a reserved-words / word-list file: one word per line, blank lines and
/// `#` comments ignored.
fn read_word_list(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_string)
        .collect()
}

/// Write `content` to `path`, or to stdout when `path` is `None`.
fn emit(path: &Option<std::path::PathBuf>, content: &str) -> Result<(), i32> {
    match path {
        Some(path) => fs::write(path, content).map_err(|error| {
            eprintln!("error: cannot write {}: {error}", path.display());
            EXIT_IO
        }),
        None => {
            print!("{content}");
            Ok(())
        }
    }
}
