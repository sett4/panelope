#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

fail() {
    printf '%s\n' "$*" >&2
    exit 1
}

if [[ $# != 2 ]]; then
    fail "Usage: $0 {prepare|publish} VERSION (for example, 0.2.0)"
fi

action=$1
version=$2
if [[ ! $version =~ ^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$ ]]; then
    fail "Expected a stable version such as 0.2.0, without the v prefix."
fi

tag="v$version"
current_version=$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -n 1)

case "$action" in
    prepare)
        if [[ $current_version != "$version" ]]; then
            sed -i "0,/^version = \"[^\"]*\"$/s//version = \"$version\"/" Cargo.toml
        fi
        cargo update --workspace
        cargo fmt --all -- --check
        cargo test --locked
        printf 'Prepared %s. Review Cargo.toml and Cargo.lock, then merge the version change into main.\n' "$tag"
        ;;
    publish)
        [[ $(git branch --show-current) == main ]] || fail "Switch to main before publishing."
        [[ -z $(git status --porcelain) ]] || fail "Commit or stash working tree changes before publishing."
        [[ $current_version == "$version" ]] || fail "Cargo.toml contains $current_version. Prepare and merge $version first."

        git fetch origin main
        commit=$(git rev-parse HEAD)
        [[ $commit == "$(git rev-parse FETCH_HEAD)" ]] || fail "Local main must match origin/main. Run git pull --ff-only."

        # Resolve both lightweight and annotated tags without changing local tags.
        remote_tags=$(git ls-remote --tags origin "refs/tags/$tag" "refs/tags/$tag^{}")
        if [[ -n $remote_tags ]]; then
            remote_commit=$(printf '%s\n' "$remote_tags" | awk '
                /\^\{\}$/ { peeled = $1; next }
                { tag = $1 }
                END { print peeled ? peeled : tag }
            ')
            if [[ $remote_commit == "$commit" ]]; then
                printf '%s already points to this commit on origin.\n' "$tag"
                exit 0
            fi
            fail "$tag already exists on origin at a different commit. Choose a new version or resolve the existing release."
        fi

        if git show-ref --verify --quiet "refs/tags/$tag"; then
            [[ $(git rev-parse "$tag^{commit}") == "$commit" ]] || fail "Local tag $tag points to another commit."
        fi

        cargo fmt --all -- --check
        cargo test --locked
        if ! git show-ref --verify --quiet "refs/tags/$tag"; then
            git tag -a "$tag" -m "Release $tag" "$commit"
        fi
        git push origin "refs/tags/$tag"
        printf 'Pushed %s. GitHub Actions will build and publish the release.\n' "$tag"
        ;;
    *)
        fail "Unknown action: $action"
        ;;
esac
