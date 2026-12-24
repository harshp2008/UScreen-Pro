#!/bin/bash
# Step checks: fmt, host and GUI tests, clippy, Android unit tests and debug APK.
# Run as: flock ~/.local/share/cc-prompts/main-build.lock nice -n 10 experiments_and_findings/128_tools/checks.sh
cd "$(dirname "$0")/../.." || exit 1
export PATH="$HOME/.cargo/bin:$PATH" JAVA_HOME=/usr/lib/jvm/java-21-openjdk-amd64 CARGO_BUILD_JOBS=4
step() { echo; echo "=== $* ($(date +%T))"; "$@"; rc=$?; echo "=== rc=$rc: $*"; }
[ -d uscreen-pro-gui/node_modules ] || step npm --prefix uscreen-pro-gui ci --no-audit --no-fund
step npm --prefix uscreen-pro-gui run build
step cargo fmt --all -- --check
step cargo test -j 4 -p uscreen
step cargo test -j 4 -p uscreen-pro-gui
step cargo clippy -j 4 --all-targets
step ./android/gradlew -p android --max-workers=4 testDebugUnitTest assembleDebug
echo "ALL DONE $(date +%T)"
