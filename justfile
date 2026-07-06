# Slim justfile for lex-automata. Mirrors what CI runs and what the
# pre-PR scripts wrap, so contributors have a single entrypoint.

# Default recipe — show the recipe list.
default:
    @just --list

# Format every Rust source (cargo fmt --all)
fmt:
    cargo fmt --all

# Verify formatting (mirrors CI)
fmt-check:
    cargo fmt --all -- --check

# Run clippy with -D warnings (mirrors CI)
lint:
    cargo clippy --workspace --all-targets --locked -- -D warnings

# Run the workspace test suite (mirrors CI)
test:
    cargo test --workspace --locked

# Run only the regex tokenizer tests
test-tokenizer:
    cargo test -p lex-automata-core --locked regex::tokenizer

# Scan dependencies for vulnerabilities (mirrors CI)
audit:
    cargo audit

# Debug build of the entire workspace
build:
    cargo build --workspace --locked

# Release build of the entire workspace
release:
    cargo build --workspace --release --locked

# Auto-fix + run all CI-mirroring checks locally
pre-pr:
    bash scripts/pre-pr.sh

# Run all CI-mirroring checks (no auto-fix)
pre-pr-check:
    bash scripts/pre-pr-check.sh

# ── Run ───────────────────────────────────────────────────────────────────────

# Run the CLI (debug) with arbitrary args, e.g. `just run -- build defs.regex --out t.json`
run *args:
    cargo run -p lex-automata-cli -- {{args}}

# ── Install / update ──────────────────────────────────────────────────────────

# Install the lex-automata CLI to ~/.local/bin (source mode by default)
install *args:
    ./install.sh {{args}}

# Windows install (run from PowerShell): lex-automata.exe + user PATH entry
install-windows *args:
    powershell -ExecutionPolicy Bypass -File scripts/install.ps1 {{args}}

# Reinstall over an existing install — fastest way to test local changes
update *args:
    just uninstall
    just install {{args}}

# Windows reinstall over an existing install
update-windows *args:
    just uninstall-windows
    just install-windows {{args}}

# ── Uninstall ─────────────────────────────────────────────────────────────────

# Remove the binary and completion files from ~/.local
uninstall:
    ./uninstall.sh

# Windows uninstall (run from PowerShell)
uninstall-windows:
    powershell -ExecutionPolicy Bypass -File scripts/uninstall.ps1

# ── Release ───────────────────────────────────────────────────────────────────

# Bump the workspace version ahead of a release tag (commit/tag/push stay manual)
prepare-release *args:
    bash scripts/prepare-release.sh {{args}}
