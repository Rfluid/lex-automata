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
