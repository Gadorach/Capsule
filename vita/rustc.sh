#!/bin/sh
# wide uses target_feature(neon) on 32-bit ARM, still gated in Rust nightly.
case " $* " in
  *" --crate-name wide "*" --target armv7-sony-vita-newlibeabihf "*)
    exec "$@" '-Zcrate-attr=feature(arm_target_feature)' ;;
  *) exec "$@" ;;
esac
