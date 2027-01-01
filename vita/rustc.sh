#!/bin/sh
# wide uses target_feature(neon) on 32-bit ARM, still gated in Rust nightly.
case " $* " in
  *" --crate-name ring "*" --target armv7-sony-vita-newlibeabihf "*)
    # ring 0.17.14 selects its ARM/ELF assembly by OS name. Vita uses
    # this ABI too. Build the crate's own pregenerated objects alongside
    # its C library without modifying the Cargo registry or vendoring them.
    set -eu
    if [ "$CARGO_PKG_VERSION" != 0.17.14 ]; then
      echo "Check the Vita ARM assembly selection for ring $CARGO_PKG_VERSION" >&2
      exit 1
    fi
    (
      cd "$OUT_DIR"
      for src in "$CARGO_MANIFEST_DIR"/pregenerated/*-linux32.S; do
        arm-vita-eabi-gcc -march=armv7-a -mfpu=neon -mfloat-abi=hard \
          -I"$CARGO_MANIFEST_DIR/include" -I"$CARGO_MANIFEST_DIR/pregenerated" \
          -c "$src" -o "$(basename "$src" .S).o"
      done
      arm-vita-eabi-ar crs libvita_ring_asm.a ./*-linux32.o
    )
    exec "$@" -L "native=$OUT_DIR" -l static=vita_ring_asm ;;
  *" --crate-name wide "*" --target armv7-sony-vita-newlibeabihf "*)
    exec "$@" '-Zcrate-attr=feature(arm_target_feature)' ;;
  *) exec "$@" ;;
esac
