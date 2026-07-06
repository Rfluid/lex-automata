#!/usr/bin/env bash
# lex-automata installation script — Linux + macOS. Two modes:
#
#   * source   — run from a cloned repo: builds with cargo, then installs.
#   * release  — run via `curl | bash`: downloads the latest GitHub release
#                archive for the host, verifies its checksum, then installs.
#
# lex-automata is an ordinary CLI: the installer simply drops the
# `lex-automata` binary into ~/.local/bin (no service, autostart, or desktop
# entry). Override detection with LEX_INSTALL_MODE=source|release or --mode.
# Build a branch with LEX_BRANCH=name or --branch name; pin a release with
# LEX_VERSION=v1.2.3 or --version v1.2.3.

set -euo pipefail

BIN_NAME="lex-automata"
BIN_DIR="${HOME}/.local/bin"
RELEASE_BASE_URL="https://github.com/Rfluid/lex-automata/releases"

OS="$(uname -s)"
ARCH="$(uname -m)"

# Redirect Windows shells to the PowerShell installer.
case "$OS" in
    MINGW*|MSYS*|CYGWIN*)
        cat >&2 <<'EOF'
error: this script is for Linux/macOS only.

Run the PowerShell installer instead (from PowerShell, not Git Bash):
    powershell -ExecutionPolicy Bypass -File .\scripts\install.ps1
EOF
        exit 1
        ;;
esac

# Resolve the script dir when invoked from a file; tolerate `curl | bash`.
if [ -n "${BASH_SOURCE[0]:-}" ] && [ -f "${BASH_SOURCE[0]}" ]; then
    ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
else
    ROOT=""
fi

INSTALL_MODE="${LEX_INSTALL_MODE:-}"
LEX_BRANCH="${LEX_BRANCH:-}"
LEX_VERSION="${LEX_VERSION:-}"

usage() {
    cat <<'EOF'
Usage: install.sh [options]

Options:
  --mode source|release   Override install mode detection.
  --branch <name>         In source mode, switch to and update this git branch.
  --version <tag>         In release mode, install this release tag (e.g. v1.2.3).
  -h, --help              Show this help.

Environment equivalents:
  LEX_INSTALL_MODE=source|release
  LEX_BRANCH=<name>
  LEX_VERSION=v1.2.3
EOF
}

while [ "$#" -gt 0 ]; do
    case "$1" in
        --mode)
            [ "$#" -ge 2 ] || { echo "error: --mode requires a value" >&2; exit 1; }
            INSTALL_MODE="$2"; shift 2 ;;
        --branch)
            [ "$#" -ge 2 ] || { echo "error: --branch requires a value" >&2; exit 1; }
            LEX_BRANCH="$2"; shift 2 ;;
        --version|-v)
            [ "$#" -ge 2 ] || { echo "error: $1 requires a value" >&2; exit 1; }
            LEX_VERSION="$2"; shift 2 ;;
        -h|--help) usage; exit 0 ;;
        *) echo "error: unknown option: $1" >&2; usage >&2; exit 1 ;;
    esac
done

case "$INSTALL_MODE" in
    ""|source|release) ;;
    *) echo "error: --mode must be 'source' or 'release'" >&2; exit 1 ;;
esac

if [ -z "$INSTALL_MODE" ]; then
    if [ -n "$LEX_BRANCH" ] && [ -n "$LEX_VERSION" ]; then
        echo "error: --branch is for source installs and --version is for release installs; pass --mode to disambiguate" >&2
        exit 1
    elif [ -n "$LEX_BRANCH" ]; then
        INSTALL_MODE="source"
    elif [ -n "$LEX_VERSION" ]; then
        INSTALL_MODE="release"
    fi
fi

if [ "$INSTALL_MODE" = "release" ] && [ -n "$LEX_BRANCH" ]; then
    echo "error: --branch is only supported with --mode source" >&2; exit 1
fi
if [ "$INSTALL_MODE" = "source" ] && [ -n "$LEX_VERSION" ]; then
    echo "error: --version is only supported with --mode release" >&2; exit 1
fi

if [ -z "$INSTALL_MODE" ]; then
    if [ -n "$ROOT" ] && [ -f "$ROOT/Cargo.toml" ] && command -v cargo >/dev/null 2>&1; then
        INSTALL_MODE="source"
    else
        INSTALL_MODE="release"
    fi
fi

# ── Helpers ───────────────────────────────────────────────────────────────────

asset_name_for_host() {
    local version="$1"
    case "$OS-$ARCH" in
        Linux-x86_64)  printf '%s-%s-x86_64-unknown-linux-musl\n' "$BIN_NAME" "$version" ;;
        Darwin-x86_64) printf '%s-%s-x86_64-apple-darwin\n'        "$BIN_NAME" "$version" ;;
        Darwin-arm64)  printf '%s-%s-aarch64-apple-darwin\n'       "$BIN_NAME" "$version" ;;
        *) return 1 ;;
    esac
}

resolve_latest_version() {
    curl -fsSLI -o /dev/null -w '%{url_effective}' \
        "${RELEASE_BASE_URL}/latest" | sed 's:.*/::'
}

verify_checksum() {
    local asset="$1"
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum -c "${asset}.sha256"
    else
        shasum -a 256 -c "${asset}.sha256"
    fi
}

prepare_source_branch() {
    [ -n "$LEX_BRANCH" ] || return 0
    [ -n "$ROOT" ] && [ -d "$ROOT/.git" ] || {
        echo "error: --branch requires source mode from a git checkout" >&2; exit 1
    }
    command -v git >/dev/null 2>&1 || { echo "error: git not found — required by --branch" >&2; exit 1; }

    echo "▸ Switching source checkout to ${LEX_BRANCH}…"
    git -C "$ROOT" fetch --prune origin "$LEX_BRANCH" >/dev/null 2>&1 || true
    if git -C "$ROOT" rev-parse --verify --quiet "$LEX_BRANCH" >/dev/null; then
        git -C "$ROOT" switch "$LEX_BRANCH"
    elif git -C "$ROOT" rev-parse --verify --quiet "origin/$LEX_BRANCH" >/dev/null; then
        git -C "$ROOT" switch --track "origin/$LEX_BRANCH"
    else
        echo "error: branch '$LEX_BRANCH' was not found locally or on origin" >&2; exit 1
    fi
    if git -C "$ROOT" rev-parse --abbrev-ref --symbolic-full-name '@{upstream}' >/dev/null 2>&1; then
        git -C "$ROOT" pull --ff-only
    fi
}

# ── Stage the binary ──────────────────────────────────────────────────────────

if [ "$INSTALL_MODE" = "source" ]; then
    command -v cargo >/dev/null 2>&1 || {
        echo "error: cargo not found. Install Rust from https://rustup.rs" >&2; exit 1
    }
    prepare_source_branch
    echo "▸ Building ${BIN_NAME} (release)…"
    (cd "$ROOT" && cargo build --release --workspace --locked)
    STAGED_BIN="$ROOT/target/release/$BIN_NAME"
else
    command -v curl >/dev/null 2>&1 || { echo "error: curl not found" >&2; exit 1; }
    command -v tar  >/dev/null 2>&1 || { echo "error: tar not found"  >&2; exit 1; }

    if [ -z "$LEX_VERSION" ]; then
        echo "▸ Resolving latest release…"
        LEX_VERSION="$(resolve_latest_version)"
        [ -n "$LEX_VERSION" ] || { echo "error: failed to determine the latest GitHub release" >&2; exit 1; }
    fi

    ASSET="$(asset_name_for_host "$LEX_VERSION")" || {
        echo "error: no published release artifact for ${OS}-${ARCH}" >&2
        echo "       build from source instead: install.sh --mode source" >&2
        exit 1
    }

    echo "▸ Installing ${LEX_VERSION} (${ASSET})"
    DL_DIR="$(mktemp -d)"
    trap 'rm -rf "$DL_DIR"' EXIT
    (
        cd "$DL_DIR"
        curl -fsSL -O "${RELEASE_BASE_URL}/download/${LEX_VERSION}/${ASSET}.tar.gz"
        curl -fsSL -O "${RELEASE_BASE_URL}/download/${LEX_VERSION}/${ASSET}.sha256"
        verify_checksum "$ASSET"
        tar -xzf "${ASSET}.tar.gz"
    )
    STAGED_BIN="$DL_DIR/$ASSET/$BIN_NAME"
fi

# ── Install ───────────────────────────────────────────────────────────────────

[ -f "$STAGED_BIN" ] || { echo "error: built binary not found at $STAGED_BIN" >&2; exit 1; }
mkdir -p "$BIN_DIR"
install -m 755 "$STAGED_BIN" "$BIN_DIR/$BIN_NAME"
echo "▸ Installed ${BIN_NAME} to $BIN_DIR"

# ── PATH check + completions hint ─────────────────────────────────────────────

case ":$PATH:" in
    *":$BIN_DIR:"*) ;;
    *)
        echo ""
        echo "note: $BIN_DIR is not on your PATH. Add to your shell rc:"
        echo "    export PATH=\"\$HOME/.local/bin:\$PATH\""
        ;;
esac

echo ""
echo "✔ ${BIN_NAME} installed. Try:  ${BIN_NAME} --help"
echo ""
echo "Shell completions (optional):"
echo "    ${BIN_NAME} generate-completions bash > ~/.local/share/bash-completion/completions/${BIN_NAME}"
echo "    ${BIN_NAME} generate-completions zsh  > ~/.zfunc/_${BIN_NAME}"
echo "    ${BIN_NAME} generate-completions fish > ~/.config/fish/completions/${BIN_NAME}.fish"
