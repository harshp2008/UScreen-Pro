#!/usr/bin/env bash
# Set — or, with --check, verify — the release version and date everywhere the
# repository repeats them:
#
#   Makefile, the Cargo.toml files, the desktop app's tauri.conf.json and
#   package.json, the tablet app's build.gradle.kts, CITATION.cff (version and
#   date), and packaging/ (PKGBUILD, deb control file, rpm spec)
#
# A version is X.Y.Z, or a prerelease X.Y.Z-alpha.N (also beta.N, rc.N). The
# package formats spell a prerelease so that it sorts below X.Y.Z:
#   deb and rpm   X.Y.Z~alpha.N
#   Arch          X.Y.ZalphaN, with the tag's own spelling kept in _tagver
#
# Every pattern must match, so a rewrite of one of those files that drops a
# marker makes this script fail instead of silently leaving an old version on
# the public page. publish-release.sh runs the --check form before it publishes
# anything.
#
#   scripts/update-release-metadata.sh 1.3.0-alpha.1 2026-12-25
#   scripts/update-release-metadata.sh --check 1.3.0-alpha.1 2026-12-25
set -euo pipefail
cd "$(dirname "$0")/.."

# Prints the usage line and exits with status 2.
usage() { echo "usage: $0 [--check] <version> <YYYY-MM-DD>" >&2; exit 2; }
CHECK=0
if [ "${1:-}" = "--check" ]; then CHECK=1; shift; fi
[ $# -eq 2 ] || usage
VERSION="$1"; DATE="$2"
[[ "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-(alpha|beta|rc)\.[0-9]+)?$ ]] \
  || { echo "!! version must look like 1.2.3 or 1.2.3-alpha.1, got '$VERSION'" >&2; exit 2; }
[[ "$DATE" =~ ^[0-9]{4}-[0-9]{2}-[0-9]{2}$ ]] && date -d "$DATE" >/dev/null 2>&1 \
  || { echo "!! date must be a real YYYY-MM-DD, got '$DATE'" >&2; exit 2; }

python3 - "$CHECK" "$VERSION" "$DATE" <<'PY'
import re, sys

check, version, date = sys.argv[1] == "1", sys.argv[2], sys.argv[3]
NUM = r"[0-9]+\.[0-9]+\.[0-9]+"
SEMVER = NUM + r"(?:-(?:alpha|beta|rc)\.[0-9]+)?"
TILDE = NUM + r"(?:~(?:alpha|beta|rc)\.[0-9]+)?"
ARCH = NUM + r"(?:(?:alpha|beta|rc)[0-9]+)?"
DAY = r"[0-9]{4}-[0-9]{2}-[0-9]{2}"

tilde = version.replace("-", "~")
arch = re.sub(r"-(alpha|beta|rc)\.", r"\1", version)


def first(prefix, value=version, suffix='"', pattern=SEMVER):
    """A rule for the first `<prefix><version><suffix>` in a file."""
    return (rf"^({prefix}){pattern}({suffix})", rf"\g<1>{value}\g<2>")


# file -> [(pattern, replacement)]; every pattern must hit; only the first hit is rewritten
RULES = {
    "Makefile": [first(r"VERSION = ", suffix="$")],
    "host/Cargo.toml": [first(r'version = "')],
    "menu/Cargo.toml": [first(r'version = "')],
    "uscreen-pro-gui/src-tauri/Cargo.toml": [first(r'version = "')],
    "uscreen-pro-gui/src-tauri/tauri.conf.json": [first(r'\s*"version": "')],
    "uscreen-pro-gui/package.json": [first(r'\s*"version": "')],
    "android/app/build.gradle.kts": [first(r'val releaseVersion = "')],
    # Patched again at build time; kept current here so a PKGBUILD taken
    # straight from the repository builds the release too (#21).
    "packaging/arch/PKGBUILD": [
        first(r"pkgver=", arch, "$", ARCH),
        first(r"_tagver=", suffix="$"),
    ],
    "packaging/deb/control": [first(r"Version: ", tilde, "$", TILDE)],
    "packaging/rpm/uscreen.spec": [
        first(r"Version:\s+", tilde, "$", TILDE),
        first(r"%global tagver\s+", suffix="$"),
    ],
    "CITATION.cff": [
        first(r'version: "'),
        (rf'^date-released: "{DAY}"', f'date-released: "{date}"'),
    ],
}

stale, broken = [], []
for path, rules in RULES.items():
    with open(path, encoding="utf-8") as f:
        original = f.read()
    text = original
    for pattern, repl in rules:
        text, n = re.subn(pattern, repl, text, count=1, flags=re.M)
        if n == 0:
            broken.append(f"{path}: no match for /{pattern}/")
    if text != original:
        stale.append(path)
        if not check:
            with open(path, "w", encoding="utf-8") as f:
                f.write(text)
            print(f"updated {path}")

if broken:
    print("!! metadata markers missing:", file=sys.stderr)
    for b in broken:
        print("   " + b, file=sys.stderr)
    sys.exit(1)
if check:
    if stale:
        print(f"!! release metadata is not {version} / {date} in: " + ", ".join(stale), file=sys.stderr)
        print(f"   run: scripts/update-release-metadata.sh {version} {date}", file=sys.stderr)
        sys.exit(1)
    print(f"release metadata is {version} / {date} everywhere.")
elif not stale:
    print(f"already {version} / {date} everywhere; nothing to do.")
PY
