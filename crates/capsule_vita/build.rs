fn main() {
    // The executable-only update can use older v3 caches. Embed just the
    // campaign reader's schema, never the game-specific data it decodes.
    let source = "../../content/import.toml";
    println!("cargo:rerun-if-changed={source}");
    let text = std::fs::read_to_string(source).unwrap();
    let mut campaign = String::new();
    let mut include = false;
    for line in text.lines() {
        if line.starts_with('[') {
            include = matches!(line, "[campaign]" | "[audio]")
                || line.starts_with("[campaign.")
                || line.starts_with("[audio.");
        }
        if include {
            campaign.push_str(line);
            campaign.push('\n');
        }
    }
    let output = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(output.join("campaign.toml"), campaign).unwrap();
    let vita = std::env::var("CARGO_CFG_TARGET_OS").unwrap() == "vita";
    println!("cargo:rustc-check-cfg=cfg(vita_debugger)");
    println!("cargo:rerun-if-env-changed=VITADEBUGGER_DIR");
    println!("cargo:rerun-if-env-changed=CAPSULE_PASSIVE_CLOCKS");
    println!("cargo:rerun-if-env-changed=CAPSULE_VITAGL_DIR");
    if !vita && !cfg!(feature = "preview") {
        return;
    }
    println!("cargo:rerun-if-changed=platform.c");
    let mut build = cc::Build::new();
    build.file("platform.c");
    if vita {
        build.define("VITA", None);
        println!("cargo:rerun-if-changed=movie.c");
        build.file("movie.c");
        if std::env::var("CAPSULE_PASSIVE_CLOCKS").as_deref() == Ok("1") {
            build.define("CAPSULE_PASSIVE_CLOCKS", None);
        }
        println!("cargo:rustc-link-arg=-Wl,--defsym=__sce_headroom=0x10000");
        if let Some(root) = std::env::var_os("VITADEBUGGER_DIR") {
            let root = std::path::PathBuf::from(root)
                .canonicalize()
                .expect("VITADEBUGGER_DIR");
            let profiler = root.join("profiler/build/vita");
            for path in [
                root.join("libuvdb.a"),
                profiler.join("libvitaprofiler.a"),
                root.join("uvdb.h"),
                root.join("profiler/include"),
            ] {
                println!("cargo:rerun-if-changed={}", path.display());
            }
            println!("cargo:rerun-if-changed=debugger.c");
            println!("cargo:rustc-cfg=vita_debugger");
            println!("cargo:rustc-link-search=native={}", root.display());
            println!("cargo:rustc-link-search=native={}", profiler.display());
            println!("cargo:rustc-link-arg=-Wl,--wrap=sceNetSyscallAccept");
            build
                .define("CAPSULE_DEBUGGER", None)
                .include(&root)
                .include(root.join("profiler/include"))
                .file("debugger.c");
        }
    }
    build.compile("platform");
    if vita && std::env::var_os("VITADEBUGGER_DIR").is_some() {
        for library in [
            "uvdb",
            "vitaprofiler",
            "kubridge_stub_weak",
            "SceNet_stub",
            "SceNetPs_stub",
            "SceNetCtl_stub",
            "SceKernelModulemgr_stub",
            "SceProcessmgr_stub",
            "pthread",
        ] {
            println!("cargo:rustc-link-lib={library}");
        }
    }
    let libraries = if vita {
        if let Some(directory) = std::env::var_os("CAPSULE_VITAGL_DIR") {
            let path = std::path::PathBuf::from(directory)
                .canonicalize()
                .expect("CAPSULE_VITAGL_DIR");
            let archive = path.join("libcapsule_vgl.a");
            assert!(archive.is_file(), "Missing {}", archive.display());
            println!("cargo:rerun-if-changed={}", archive.display());
            println!("cargo:rustc-link-search=native={}", path.display());
            println!("cargo:rustc-link-lib=static=capsule_vgl");
        } else {
            println!("cargo:rustc-link-lib=static=vitaGL");
        }
        "stdc++ SceAvPlayer_stub SceLibKernel_stub SceAppMgr_stub SceAppUtil_stub mathneon c \
         SceCommonDialog_stub m SceGxm_stub SceDisplay_stub SceSysmodule_stub \
         zip z vitashark SceShaccCgExt taihen_stub SceShaccCg_stub SceKernelDmacMgr_stub \
         SceCtrl_stub SceTouch_stub ScePower_stub SceAudio_stub SceIofilemgr_stub SceSysmem_stub SceKernelThreadMgr_stub"
    } else {
        "SDL2 GL"
    };
    for library in libraries.split_whitespace() {
        println!("cargo:rustc-link-lib={library}");
    }
}
