#!/usr/bin/env bash
# lex-automata uninstall script — Linux + macOS.
#
# Mirrors the `just uninstall` recipe so the README can curl this file
# directly (`curl -fsSL .../uninstall.sh | bash`) without a cloned checkout.
# Removes the ~/.local/bin/lex-automata binary and any shell-completion files
# the install hint may have created. Nothing else is touched.

set -euo pipefail

BIN_NAME="lex-automata"

case "$(uname -s)" in
    MINGW*|MSYS*|CYGWIN*)
        cat >&2 <<'EOF'
error: this script is for Linux/macOS only.

Run the PowerShell uninstaller instead (from PowerShell, not Git Bash):
    iex (irm https://raw.githubusercontent.com/Rfluid/lex-automata/main/scripts/uninstall.ps1)
EOF
        exit 1
        ;;
esac

rm -f "${HOME}/.local/bin/${BIN_NAME}"
rm -f "${HOME}/.local/share/bash-completion/completions/${BIN_NAME}"
rm -f "${HOME}/.zfunc/_${BIN_NAME}"
rm -f "${HOME}/.config/fish/completions/${BIN_NAME}.fish"

echo "✔ Removed ${BIN_NAME} binary and completion files."
