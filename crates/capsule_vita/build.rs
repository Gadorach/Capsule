fn main() {
    let vita = std::env::var("CARGO_CFG_TARGET_OS").unwrap() == "vita";
    if !vita && !cfg!(feature = "preview") {
        return;
    }
    println!("cargo:rerun-if-changed=platform.c");
    let mut build = cc::Build::new();
    build.file("platform.c");
    if vita {
        build.define("VITA", None);
        println!("cargo:rustc-link-arg=-Wl,--defsym=__sce_headroom=0x10000");
    }
    build.compile("platform");
    let libraries = if vita {
        "vitaGL stdc++ SceLibKernel_stub SceAppMgr_stub SceAppUtil_stub mathneon c \
         SceCommonDialog_stub m SceGxm_stub SceDisplay_stub SceSysmodule_stub \
         zip z vitashark SceShaccCgExt taihen_stub SceShaccCg_stub SceKernelDmacMgr_stub \
         SceCtrl_stub ScePower_stub SceAudio_stub SceIofilemgr_stub SceSysmem_stub SceKernelThreadMgr_stub"
    } else {
        "SDL2 GL"
    };
    for library in libraries.split_whitespace() {
        println!("cargo:rustc-link-lib={library}");
    }
}
