# Capsule Debug in Vita3K

Use a separate emulator profile and copies of the game image and cache.
Keep the emulator's saves, executable and symbols separate from the Vita's.
Vita3K can check loading and rendering; use a physical console for performance.

The standard firmware packages do not include the PlayStation Mobile
shader compiler used by the hardware build. The experimental Debug build
uses [vitaGL2](https://github.com/nas-t/vitaGL2) (`8f9c84f1`) with
[vita-shaderc](https://github.com/nas-t/vita-shaderc) (`744725de`).
It uses fixed graphics pools and vitaGL2's custom heap because Vita3K
stubs some memory queries. Leave the SDK's installed vitaGL in place.

1. Follow `vita/README.md` in vita-shaderc to build `libvita_shaderc.a`
   with VitaSDK and the pinned Khronos dependencies.
2. In a clean vitaGL2 checkout beside vita-shaderc, run:

   ```sh
   make NO_SPLASHSCREEN=1 HAVE_VITA3K_SUPPORT=1 HAVE_CUSTOM_HEAP=1 \
        HAVE_SHADER_CACHE=1 LOG_ERRORS=2 VITA_SHADERC_DIR="$PWD/../vita-shaderc"
   ```

3. Copy `source/vitaGL.h`, `libvitaGL.a` and the compiler archive to
   one private directory. With `VITADEBUGGER_DIR` set as in the
   [developer build instructions](README.md#optional-capsule-debug-build),
   run from the Capsule repository root:

   ```sh
   unset CAPSULE_VITAGL_DIR
   CAPSULE_VITA3K_DIR=/path/to/private/directory CAPSULE_PASSIVE_CLOCKS=1 \
       bash vita/build.sh --eboot-only
   ```

4. Use the resulting `debugger/eboot.bin` only in the emulator's
   `ux0:app/CAPSDBG01/` installation. Leave `debug-pc.txt` out of the
   profile for offline testing. Check `ux0:data/capsule/debug.log` for
   `Starting vitaGL2 with vita-shaderc` and the startup checkpoints.

The build command writes into the usual Debug output directory. Archive
the emulator files separately and rebuild without `CAPSULE_VITA3K_DIR`
before updating the handheld.
