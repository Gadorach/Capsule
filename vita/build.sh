#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
if (( $# > 1 )) || [[ $# == 1 && $1 != --eboot-only ]]; then
  echo "Usage: bash vita/build.sh [--eboot-only]" >&2
  exit 2
fi
: "${VITASDK:?Set VITASDK to your VitaSDK installation}"
export PATH="$VITASDK/bin:$PATH"
export CC_armv7_sony_vita_newlibeabihf=arm-vita-eabi-gcc
export AR_armv7_sony_vita_newlibeabihf=arm-vita-eabi-ar
export RUSTC_WRAPPER="$PWD/vita/rustc.sh"
export CAPSULE_BUILD="${CAPSULE_BUILD:-$(git rev-parse --short HEAD 2>/dev/null || echo local)}"
target=armv7-sony-vita-newlibeabihf
out="${CARGO_TARGET_DIR:-target}/$target/release"
title=Capsule
id=CAPS00001
package=Capsule.vpk
features=()
if [[ -n "${VITADEBUGGER_DIR:-}" ]]; then
  title="Capsule Debug"
  id=CAPSDBG01
  package=Capsule-Debug.vpk
  features=(--features server-test)
  out="$out/debugger"
  mkdir -p "$out"
else
  unset VITADEBUGGER_DIR
fi
# With nightly 2026-12-30 at opt-level 3, ARM code for noq-proto 1.7's
# PacketMap::iter_range selected packet 4 for an ACK of 2..4 in Vita3K.
# Keep only the transport at level 1; verify with a full two-player run
# before removing this setting. A handshake alone won't catch the stall.
cargo build --locked --release -Zbuild-std=std,panic_abort --target "$target" -p capsule_vita "${features[@]}" \
  --config 'profile.release.package.noq-proto.opt-level=1' \
  --config 'profile.release.package.capsule_vita.debug=1'
elf="${CARGO_TARGET_DIR:-target}/$target/release/capsule_vita.elf"
symbols=$(arm-vita-eabi-nm "$elf")
if [[ "${CAPSULE_PASSIVE_CLOCKS:-0}" == 1 ]]; then
  if grep -E 'scePowerSet.*ClockFrequency' <<<"$symbols"; then
    echo "Passive clock build unexpectedly links a clock setter" >&2
    exit 1
  fi
  echo "Passive clocks: no clock setters linked"
elif ! grep -q 'scePowerSetArmClockFrequency' <<<"$symbols"; then
  echo "Missing Vita CPU clock request" >&2
  exit 1
fi
if [[ "$id" == CAPSDBG01 ]]; then cp "$elf" "$out/capsule_vita.elf"; fi
vita-elf-create "$out/capsule_vita.elf" "$out/capsule.velf"
vita-make-fself -s "$out/capsule.velf" "$out/eboot.bin"
if [[ ${1:-} == --eboot-only ]]; then
  echo "$id: $out/eboot.bin"
  exit 0
fi
vita-mksfoex -s TITLE_ID="$id" "$title" "$out/param.sfo"
vita-pack-vpk -s "$out/param.sfo" -b "$out/eboot.bin" \
  -a LICENSE=LICENSE \
  -a vita/licenses=licenses \
  -a content/regions=content/regions \
  -a content/assets/boogaloo_license.txt=content/assets/boogaloo_license.txt \
  -a vita/sce_sys/icon0.png=sce_sys/icon0.png \
  -a vita/sce_sys/livearea=sce_sys/livearea \
  "$out/$package"
echo "$out/$package"
