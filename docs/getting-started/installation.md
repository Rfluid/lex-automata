# Installation

## Prerequisites

- **Rust toolchain** — pinned to `1.94.0` (matches CI). Install via
  [rustup](https://rustup.rs):
    ```bash
    rustup install 1.94.0
    rustup default 1.94.0
    rustup component add rustfmt clippy
    ```
- **Linux or macOS** — both are exercised in CI. Windows is not officially
  supported, but the codebase has no platform-specific dependencies, so it
  should build.

### Optional development tools

- [`gitleaks`](https://github.com/gitleaks/gitleaks) — secret scanning. The
  pre-PR scripts skip the gitleaks step when it is not installed.
- `cargo-audit` — dependency vulnerability scanner. The pre-PR scripts
  auto-install it on first run, but you can pre-install it with
  `cargo install cargo-audit --locked`.
- [Graphviz](https://graphviz.org/) (`dot`) — required only if you want to
  render the DOT output of `lex-automata viz dfa --format dot` to an image.

## Build from source

```bash
git clone https://github.com/<owner>/lex-automata.git
cd lex-automata
cargo build --workspace --release
```

The binary lands at `target/release/lex-automata`.

## Install the binary

```bash
cargo install --path crates/lex-automata-cli
```

This places `lex-automata` on `$PATH` (typically `~/.cargo/bin`).

Alternatively, copy the release binary into a system path:

```bash
sudo install -Dm755 target/release/lex-automata /usr/local/bin/lex-automata
```

## Verify

```bash
lex-automata --version
lex-automata --help
```

## Pre-built archives

Tagged releases on GitHub publish pre-built archives for Linux x86_64 (musl,
fully static), macOS x86_64, and macOS aarch64. Download the asset matching
your host, verify the SHA-256, and extract:

```bash
TAG=v0.1.0
TARGET=x86_64-unknown-linux-musl
curl -fL -O "https://github.com/Rfluid/lex-automata/releases/download/${TAG}/lex-automata-${TAG}-${TARGET}.tar.gz"
curl -fL -O "https://github.com/Rfluid/lex-automata/releases/download/${TAG}/lex-automata-${TAG}-${TARGET}.sha256"
sha256sum -c "lex-automata-${TAG}-${TARGET}.sha256"
tar -xzf "lex-automata-${TAG}-${TARGET}.tar.gz"
sudo install -Dm755 "lex-automata-${TAG}-${TARGET}/lex-automata" /usr/local/bin/lex-automata
```

## Next steps

- Run through [usage.md](usage.md) for an end-to-end walkthrough.
- Reproduce the assignment exercises in [examples.md](examples.md).
