# Slim Makefile for lex-automata. Mirrors what CI runs and what the
# pre-PR scripts wrap, so contributors have a single entrypoint.

.PHONY: fmt fmt-check lint test audit build release pre-pr pre-pr-check help

fmt:                ## Format every Rust source (cargo fmt --all)
	cargo fmt --all

fmt-check:          ## Verify formatting (mirrors CI)
	cargo fmt --all -- --check

lint:               ## Run clippy with -D warnings (mirrors CI)
	cargo clippy --workspace --all-targets --locked -- -D warnings

test:               ## Run the workspace test suite (mirrors CI)
	cargo test --workspace --locked

audit:              ## Scan dependencies for vulnerabilities (mirrors CI)
	cargo audit

build:              ## Debug build of the entire workspace
	cargo build --workspace --locked

release:            ## Release build of the entire workspace
	cargo build --workspace --release --locked

pre-pr:             ## Auto-fix + run all CI-mirroring checks locally
	bash scripts/pre-pr.sh

pre-pr-check:       ## Run all CI-mirroring checks (no auto-fix)
	bash scripts/pre-pr-check.sh

help:               ## Show this help
	@grep -E '^[a-zA-Z_-]+:.*?##' Makefile | awk -F':.*?##' '{printf "  %-14s %s\n", $$1, $$2}'
