#!/usr/bin/env bash
# Build and publish a GitHub release with the complete set of files.
#
# The set is checked before anything touches the network: a release with a
# file missing is exactly how the PKGBUILD got left out of 1.1.0, so this
# script would rather fail than publish half a release. The release is made as
# a draft and published only once every file is attached, so nobody sees it
# incomplete. A version with a "-" (1.3.0-alpha.1) is marked as a prerelease.
#
#   scripts/publish-release.sh <release-notes.md>           publish
#   DRAFT=1 scripts/publish-release.sh <release-notes.md>   stop at the draft
#
# Needs a signed-in `gh` (or GH_TOKEN in the environment, never on a command
# line), Docker (the binaries are built in containers) and android/keystore.properties.
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION="$(sed -n 's/^VERSION = //p' Makefile)"
REPO="harshp2008/UScreen-Pro"
# The date that goes on the website and in CITATION.cff. Today unless the
# release was dated in advance.
RELEASE_DATE="${RELEASE_DATE:-$(date +%F)}"

NOTES="${1:-}"
[ -n "$NOTES" ] && [ -f "$NOTES" ] || { echo "usage: $0 <release-notes.md>  (tag v$VERSION must exist on origin)"; exit 1; }
NOTES="$(realpath "$NOTES")"
gh auth status >/dev/null 2>&1 || { echo "!! gh is not signed in (gh auth login, or set GH_TOKEN)"; exit 1; }

# Every place that repeats the version has to agree with the Makefile before
# anything is built, so the public page never advertises the previous release.
./scripts/update-release-metadata.sh --check "$VERSION" "$RELEASE_DATE" \
  || { echo "!! version or date is stale — run 'scripts/update-release-metadata.sh $VERSION $RELEASE_DATE', commit, then publish again"; exit 1; }
grep -qF "## $VERSION — $RELEASE_DATE" CHANGELOG.md \
  || { echo "!! CHANGELOG.md has no '## $VERSION — $RELEASE_DATE' entry (set RELEASE_DATE=YYYY-MM-DD if the release is dated differently)"; exit 1; }
[ -z "$(git status --porcelain)" ] || { echo "!! uncommitted changes — commit first"; exit 1; }
git ls-remote --exit-code --tags origin "refs/tags/v$VERSION" >/dev/null \
  || { echo "!! tag v$VERSION is not on origin — create and push it first"; exit 1; }

./scripts/build-release.sh
./packaging/build-packages.sh

# The complete set. Add here when a release gains a file; the check below
# keeps every future release honest about it.
NAMES=(
  "uscreen-pro-$VERSION-linux-x86_64.tar.gz"
  "uscreen-pro_${VERSION}_amd64.deb"
  "uscreen-pro-$VERSION-1.x86_64.rpm"
  "uscreen-pro-$VERSION-PKGBUILD.tar.gz"
  "uscreen-pro-$VERSION.apk"
)
for n in "${NAMES[@]}"; do
  [ -f "dist/$n" ] || { echo "!! missing: dist/$n — not publishing an incomplete release"; exit 1; }
done
echo "All $(( ${#NAMES[@]} )) files present."

# Checksums for everything above, published alongside.
( cd dist && sha256sum "${NAMES[@]}" > SHA256SUMS )
NAMES+=("SHA256SUMS")

PRERELEASE=()
case "$VERSION" in *-*) PRERELEASE=(--prerelease) ;; esac
# The release title is what shows up in feeds and search results, so it says
# what the project is rather than just the tag.
( cd dist && gh release create "v$VERSION" --repo "$REPO" --verify-tag --draft "${PRERELEASE[@]}" \
    --title "UScreen Pro $VERSION — USB second monitor for Linux" \
    --notes-file "$NOTES" "${NAMES[@]}" )

# Every file must be attached, whole, before anyone can see the release.
attached="$(gh release view "v$VERSION" --repo "$REPO" --json assets --jq '.assets[] | "\(.name) \(.size)"')"
for n in "${NAMES[@]}"; do
  grep -qxF "$n $(stat -c %s "dist/$n")" <<<"$attached" \
    || { echo "!! $n is not attached whole; the release stays a draft"; exit 1; }
done

if [ "${DRAFT:-0}" = 1 ]; then
  echo "✓ Draft ready. Publish it with: gh release edit v$VERSION --repo $REPO --draft=false"
else
  gh release edit "v$VERSION" --repo "$REPO" --draft=false
  echo "✓ https://github.com/$REPO/releases/tag/v$VERSION"
fi
