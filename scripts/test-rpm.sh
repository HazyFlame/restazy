#!/usr/bin/env bash
set -euo pipefail

die() {
  echo "error: $*" >&2
  exit 1
}

repo_root="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=scripts/workspace-version.sh
source "$repo_root/scripts/workspace-version.sh"
cd "$repo_root"

version="$(workspace_version "$repo_root/Cargo.toml")" \
  || die "failed to read the workspace version from Cargo.toml"
[[ "$(rpm_version_from_semver "0.11.0")" == "0.11.0" ]] \
  || die "stable SemVer was changed for the RPM version"
[[ "$(rpm_version_from_semver "0.11.0-beta.1")" == "0.11.0~beta.1" ]] \
  || die "prerelease SemVer was not mapped to an RPM version"
[[ "$(rpm_version_from_semver "0.11.0-rc.1-test")" == "0.11.0~rc.1~test" ]] \
  || die "a prerelease hyphen remained in the RPM version"
[[ "$(rpm_version_from_semver "0.11.0+build.1")" == "0.11.0+build.1" ]] \
  || die "build metadata was changed for the RPM version"
if rpm_version_from_semver "0.11"; then
  die "an incomplete version was accepted"
fi

command -v gcc >/dev/null 2>&1 || die "gcc is required"
command -v rpmbuild >/dev/null 2>&1 || die "rpmbuild is required"

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

cat >"$tmp/restazy-cli.c" <<'EOF'
#include <stdio.h>
#include <string.h>

int main(int argc, char **argv) {
    if (argc > 1 && strcmp(argv[1], "--help") == 0) {
#ifdef DESKTOP
        puts("restazy");
#else
        puts("restazy-cli");
#endif
        return 0;
    }
    return 0;
}
EOF
gcc -o "$tmp/restazy-cli" "$tmp/restazy-cli.c"
gcc -DDESKTOP -o "$tmp/restazy" "$tmp/restazy-cli.c"
description="$(file -b "$tmp/restazy-cli")"
case "$description" in
  *x86-64* | *x86_64*) ;;
  *)
    die "RPM packaging tests require x86_64 ELF binaries, got ${description}"
    ;;
esac

stale="$tmp/stale"
mkdir -p "$stale"
printf 'stale-cli\n' >"$stale/restazy-cli-${version}-linux-x64.rpm"
printf 'stale-desktop\n' >"$stale/restazy-desktop-${version}-linux-x64.rpm"
set +e
bash "$repo_root/scripts/build-rpm.sh" \
  --cli "$tmp/restazy-cli" \
  --desktop "$tmp/missing-restazy" \
  --output-dir "$stale" \
  >"$tmp/failed.out" 2>"$tmp/failed.err"
status=$?
set -e
[[ "$status" -ne 0 ]] || die "build with a missing desktop binary reported success"
[[ "$(cat "$stale/restazy-cli-${version}-linux-x64.rpm")" == "stale-cli" ]] \
  || die "failed build replaced a previous CLI RPM"
[[ "$(cat "$stale/restazy-desktop-${version}-linux-x64.rpm")" == "stale-desktop" ]] \
  || die "failed build replaced a previous desktop RPM"
if grep -q 'RPM packages:' "$tmp/failed.out"; then
  die "failed build reported packaged RPMs"
fi

output="$tmp/out"
mkdir -p "$output"
printf 'unrelated\n' >"$output/other-tool-1.2.3-1.x86_64.rpm"
printf 'keep\n' >"$output/notes.txt"
printf 'replace-me\n' >"$tmp/stale-restazy-cli-rpm"
cp "$tmp/stale-restazy-cli-rpm" "$output/restazy-cli-${version}-linux-x64.rpm"
bash "$repo_root/scripts/build-rpm.sh" \
  --cli "$tmp/restazy-cli" \
  --desktop "$tmp/restazy" \
  --expect-version "$version" \
  --output-dir "$output"
[[ "$(cat "$output/other-tool-1.2.3-1.x86_64.rpm")" == "unrelated" ]] \
  || die "successful build removed an unrelated RPM"
[[ "$(cat "$output/notes.txt")" == "keep" ]] \
  || die "successful build removed an unrelated file"
if cmp -s "$output/restazy-cli-${version}-linux-x64.rpm" "$tmp/stale-restazy-cli-rpm"; then
  die "successful build kept a stale restazy CLI RPM"
fi

script_bin="$tmp/not-elf-restazy-cli"
script_desktop="$tmp/not-elf-desktop"
printf '#!/bin/sh\nprintf "restazy-cli\\n"\n' >"$script_bin"
cp "$script_bin" "$script_desktop"
chmod +x "$script_bin" "$script_desktop"
set +e
bash "$repo_root/scripts/build-rpm.sh" \
  --cli "$script_bin" \
  --desktop "$script_desktop" \
  --output-dir "$tmp/arch-out" \
  >"$tmp/arch.out" 2>"$tmp/arch.err"
status=$?
set -e
[[ "$status" -ne 0 ]] || die "a non-x86_64 binary was packaged"
grep -q 'x86_64' "$tmp/arch.err" || die "unsupported architecture error did not mention x86_64"

stage_tree() {
  local dest="$1"
  local cargo_version="$2"
  mkdir -p \
    "$dest/scripts" \
    "$dest/packaging/linux" \
    "$dest/packaging/rpm" \
    "$dest/crates/desktop/assets/app-icon/linux"
  cp -p "$repo_root/scripts/build-rpm.sh" "$dest/scripts/build-rpm.sh"
  cp -p "$repo_root/scripts/verify-rpm.sh" "$dest/scripts/verify-rpm.sh"
  cp -p "$repo_root/scripts/workspace-version.sh" "$dest/scripts/workspace-version.sh"
  cp -p "$repo_root/packaging/rpm/restazy.spec" "$dest/packaging/rpm/restazy.spec"
  cp -p "$repo_root/packaging/linux/dev.restazy.desktop.desktop" \
    "$dest/packaging/linux/dev.restazy.desktop.desktop"
  cp -p "$repo_root/LICENSE" "$dest/LICENSE"
  cp -p "$repo_root/README.md" "$dest/README.md"
  cp -R "$repo_root/crates/desktop/assets/app-icon/linux/hicolor" \
    "$dest/crates/desktop/assets/app-icon/linux/hicolor"
  cat >"$dest/Cargo.toml" <<EOF
[workspace.package]
version = "${cargo_version}"
EOF
}

spaced="$tmp/checkout with spaces"
spaced_bins="$tmp/bin dir"
stage_tree "$spaced" "$version"
mkdir -p "$spaced_bins"
cp "$tmp/restazy-cli" "$spaced_bins/restazy-cli"
cp "$tmp/restazy" "$spaced_bins/restazy"
chmod +x "$spaced_bins/restazy-cli" "$spaced_bins/restazy"
bash "$spaced/scripts/build-rpm.sh" \
  --cli "$spaced_bins/restazy-cli" \
  --desktop "$spaced_bins/restazy" \
  --output-dir "$tmp/spaced-out"

prerelease="0.11.0-beta.1"
rpm_prerelease="0.11.0~beta.1"
stage_tree "$tmp/prerelease" "$prerelease"
set +e
bash "$tmp/prerelease/scripts/build-rpm.sh" \
  --cli "$tmp/restazy-cli" \
  --desktop "$tmp/restazy" \
  --expect-version "$rpm_prerelease" \
  --output-dir "$tmp/prerelease-out" \
  >"$tmp/prerelease-expect.out" 2>"$tmp/prerelease-expect.err"
status=$?
set -e
[[ "$status" -ne 0 ]] \
  || die "--expect-version accepted the converted RPM version"
grep -q 'does not match expected version' "$tmp/prerelease-expect.err" \
  || die "--expect-version did not reject the converted RPM version"
bash "$tmp/prerelease/scripts/build-rpm.sh" \
  --cli "$tmp/restazy-cli" \
  --desktop "$tmp/restazy" \
  --expect-version "$prerelease" \
  --output-dir "$tmp/prerelease-out"
packaged_rpm_version="$(
  rpm -qp --queryformat '%{VERSION}' \
    "$tmp/prerelease-out/restazy-cli-${prerelease}-linux-x64.rpm"
)"
[[ "$packaged_rpm_version" == "$rpm_prerelease" ]] \
  || die "prerelease RPM version is ${packaged_rpm_version}, expected ${rpm_prerelease}"
[[ -f "$tmp/prerelease-out/restazy-desktop-${prerelease}-linux-x64.rpm" ]] \
  || die "prerelease desktop asset did not keep the SemVer filename"

echo "RPM packaging checks passed for restazy ${version}"
