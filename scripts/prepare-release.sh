#!/usr/bin/env bash
# prepare-release.sh — bump the workspace version ahead of a release tag.
#
# Both crates inherit `version.workspace = true`, so there is a single source
# of truth: `[workspace.package] version` in the root Cargo.toml, mirrored by
# the `lex-automata-core` entry under `[workspace.dependencies]`. This script
# fetches the latest remote release tag, computes the next version, writes it
# into both places, and refreshes Cargo.lock. Commit, tag, and push stay
# manual.

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

REMOTE="${REMOTE:-origin}"
BUMP_KIND="${BUMP_KIND:-patch}"
DEP_CRATE="lex-automata-core"
TAG_PATTERN='v[0-9]*.[0-9]*.[0-9]*'
FETCH_TAGS=true
DRY_RUN=false

usage() {
    cat <<'EOF'
Usage: scripts/prepare-release.sh [options]

Options:
  --bump <kind>     patch|minor|major. Default: patch
  --remote <name>   Git remote to fetch tags from. Default: origin
  --no-fetch        Skip 'git fetch --tags'
  --dry-run         Show the planned version without editing files
  -h, --help        Show this help

Environment overrides: BUMP_KIND, REMOTE
EOF
}

die() { echo "error: $*" >&2; exit 1; }
require_tool() { command -v "$1" >/dev/null 2>&1 || die "required tool not found: $1"; }

is_valid_bump_kind() {
    case "$1" in patch|minor|major) return 0 ;; *) return 1 ;; esac
}

bump_version() {
    local version="$1" kind="$2" major minor patch
    IFS=. read -r major minor patch <<<"$version"
    [[ "$major" =~ ^[0-9]+$ && "$minor" =~ ^[0-9]+$ && "$patch" =~ ^[0-9]+$ ]] \
        || die "invalid semver version: $version"
    case "$kind" in
        patch) patch=$((patch + 1)) ;;
        minor) minor=$((minor + 1)); patch=0 ;;
        major) major=$((major + 1)); minor=0; patch=0 ;;
    esac
    printf '%s.%s.%s\n' "$major" "$minor" "$patch"
}

latest_release_tag() {
    git tag --list "$TAG_PATTERN" --sort=-version:refname | head -n1
}

workspace_version() {
    # The first line-anchored `version = "..."` is [workspace.package].version.
    sed -nE 's/^version[[:space:]]*=[[:space:]]*"(.*)"[[:space:]]*$/\1/p' Cargo.toml | head -n1
}

set_workspace_version() {
    local new_version="$1"
    # /e modifier dodges the \10 octal-escape bug (versions start with 0).
    perl -0pi -e 'my $v="'"$new_version"'"; s/^(version\s*=\s*")[^"]*(")/my($p,$s)=($1,$2);"$p$v$s"/me' Cargo.toml
}

set_workspace_dep_version() {
    local crate_name="$1" new_version="$2"
    perl -0pi -e 'my $v="'"$new_version"'"; s/^('"$crate_name"'\s*=\s*\{[^}]*version\s*=\s*")[^"]*(")/my($p,$s)=($1,$2);"$p$v$s"/gme' Cargo.toml
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --bump)   [[ $# -ge 2 ]] || die "--bump requires a value"; BUMP_KIND="$2"; shift 2 ;;
        --remote) [[ $# -ge 2 ]] || die "--remote requires a value"; REMOTE="$2"; shift 2 ;;
        --no-fetch) FETCH_TAGS=false; shift ;;
        --dry-run)  DRY_RUN=true; shift ;;
        -h|--help)  usage; exit 0 ;;
        *) die "unknown option: $1" ;;
    esac
done

require_tool git
require_tool perl
require_tool cargo
is_valid_bump_kind "$BUMP_KIND" || die "invalid bump kind: $BUMP_KIND"

if $FETCH_TAGS; then
    git fetch --tags "$REMOTE" || echo "warning: could not fetch tags from $REMOTE" >&2
fi

LATEST_TAG="$(latest_release_tag)"
if [[ -n "$LATEST_TAG" ]]; then
    BASE_VERSION="${LATEST_TAG#v}"
    echo "Latest release tag:    $LATEST_TAG"
else
    BASE_VERSION="$(workspace_version)"
    echo "No release tags found; basing the bump on the current manifest version."
fi

CURRENT_VERSION="$(workspace_version)"
TARGET_VERSION="$(bump_version "$BASE_VERSION" "$BUMP_KIND")"

echo "Current manifest version: $CURRENT_VERSION"
echo "Next ($BUMP_KIND) version:  $TARGET_VERSION"
echo ""

if $DRY_RUN; then
    echo "Dry run only. No files were modified."
    exit 0
fi

set_workspace_version "$TARGET_VERSION"
set_workspace_dep_version "$DEP_CRATE" "$TARGET_VERSION"
cargo update --workspace >/dev/null

echo "Updated:"
echo "  [workspace.package] version            -> $(workspace_version)"
echo "  [workspace.dependencies] $DEP_CRATE     -> $TARGET_VERSION"
echo "  Cargo.lock refreshed."
echo ""
echo "Next manual steps:"
echo "  1. Review the Cargo.toml / Cargo.lock changes."
echo "  2. Commit the version bump."
echo "  3. Tag and push:  git tag v$TARGET_VERSION && git push origin v$TARGET_VERSION"
