// Hardware playback of local progressive H.264 movies on Vita. Keep the GL
// texture's own tiny allocation intact; only its GXM descriptor borrows the
// decoder's output, and only until the last draw has completed.
#include <vitaGL.h>
#include <psp2/avplayer.h>
#include <psp2/kernel/sysmem.h>
#include <psp2/sysmodule.h>
#include <malloc.h>
#include <stdint.h>
#include <string.h>

static void *cpu_alloc(void *unused, uint32_t alignment, uint32_t size) {
    (void)unused;
    return memalign(alignment < 8 ? 8 : alignment, size);
}
static void cpu_free(void *unused, void *ptr) { (void)unused; free(ptr); }

// Decoder callbacks run on the player's own threads. Use the physically
// contiguous, GPU-mapped blocks required by the Vita playback sample.
static void *video_alloc(void *unused, uint32_t alignment, uint32_t size) {
    (void)unused;
    const uint32_t block = 1024 * 1024;
    if (!size || size > UINT32_MAX - block || alignment > block) return NULL;
    size = (size + block - 1) & ~(block - 1);
    SceUID id = sceKernelAllocMemBlock("capsule_movie",
        SCE_KERNEL_MEMBLOCK_TYPE_USER_MAIN_PHYCONT_NC_RW, size, NULL);
    if (id < 0) return NULL;
    void *base = NULL;
    if (sceKernelGetMemBlockBase(id, &base) < 0 || !base ||
        sceGxmMapMemory(base, size, SCE_GXM_MEMORY_ATTRIB_RW) < 0) {
        sceKernelFreeMemBlock(id);
        return NULL;
    }
    return base;
}
static void video_free(void *unused, void *ptr) {
    (void)unused;
    if (!ptr) return;
    SceUID id = sceKernelFindMemBlockByAddr(ptr, 0);
    if (id >= 0 && sceGxmUnmapMemory(ptr) >= 0) sceKernelFreeMemBlock(id);
}

// SceAvPlayerHandle is a signed int in VitaSDK, but the player returns
// an opaque address. The high bit is set on actual user-space handles.
// Keep status checks on API calls separate from handle validation.
#define PLAYER_HANDLE_OK(h) ((uint32_t)(h) != 0 && (uint32_t)(h) != UINT32_MAX && \
                            ((uint32_t)(h) & 0xff000000u) != 0x80000000u)
_Static_assert(PLAYER_HANDLE_OK(0x87872e00u), "Valid handle from the Vita movie trace");
_Static_assert(!PLAYER_HANDLE_OK(0) && !PLAYER_HANDLE_OK(-1) &&
               !PLAYER_HANDLE_OK(SCE_AVPLAYER_ERROR_INVALID_PARAM) &&
               !PLAYER_HANDLE_OK(SCE_AVPLAYER_ERROR_OUT_OF_MEMORY), "Reject init failures");

static SceAvPlayerHandle player;
static SceGxmTexture *descriptor;
static SceGxmTexture original;

void movie_close(void) {
    if (player != 0) {
        glFinish();
        if (descriptor) *descriptor = original;
        descriptor = NULL;
        sceAvPlayerStop(player);
        sceAvPlayerClose(player);
        player = 0;
    }
    // Keep the module mapped for the application's lifetime. A decoder
    // thread may still be returning through its code on a failure path.
}

int movie_open(const char *path, GLuint texture) {
    if (player != 0) return -1;
    if (sceSysmoduleIsLoaded(SCE_SYSMODULE_AVPLAYER) != 0) {
        int status = sceSysmoduleLoadModule(SCE_SYSMODULE_AVPLAYER);
        if (status < 0) return status;
    }
    SceAvPlayerInitData init = {0};
    init.memoryReplacement.allocate = cpu_alloc;
    init.memoryReplacement.deallocate = cpu_free;
    init.memoryReplacement.allocateTexture = video_alloc;
    init.memoryReplacement.deallocateTexture = video_free;
    init.basePriority = 0xa0;
    init.numOutputVideoFrameBuffers = 5;
    init.autoStart = 1;
    SceAvPlayerHandle handle = sceAvPlayerInit(&init);
    if (!PLAYER_HANDLE_OK(handle)) return handle == 0 ? -3 : handle;
    player = handle;
    int status = sceAvPlayerAddSource(player, path);
    if (status < 0) {
        movie_close();
        return status;
    }
    glBindTexture(GL_TEXTURE_2D, texture);
    descriptor = vglGetGxmTexture(GL_TEXTURE_2D);
    if (!descriptor) {
        movie_close();
        return -2;
    }
    original = *descriptor;
    return 0;
}

// 0: idle or finished, 1: waiting, 2: new picture, negative: invalid stream.
int movie_next(void) {
    if (!sceAvPlayerIsActive(player)) return 0;
    SceAvPlayerFrameInfo frame;
    if (!sceAvPlayerGetVideoData(player, &frame)) return 1;
    if (!frame.pData || frame.details.video.width != 640 || frame.details.video.height != 448) return -1;
    if (sceGxmTextureInitLinear(descriptor, frame.pData, SCE_GXM_TEXTURE_FORMAT_YVU420P2_CSC1, 640, 448, 0) < 0)
        return -2;
    sceGxmTextureSetMinFilter(descriptor, SCE_GXM_TEXTURE_FILTER_LINEAR);
    sceGxmTextureSetMagFilter(descriptor, SCE_GXM_TEXTURE_FILTER_LINEAR);
    sceGxmTextureSetUAddrMode(descriptor, SCE_GXM_TEXTURE_ADDR_CLAMP);
    sceGxmTextureSetVAddrMode(descriptor, SCE_GXM_TEXTURE_ADDR_CLAMP);
    return 2;
}

int movie_audio(int16_t *samples, uint32_t capacity) {
    SceAvPlayerFrameInfo frame;
    if (!sceAvPlayerGetAudioData(player, &frame)) return 0;
    const SceAvPlayerAudio *info = &frame.details.audio;
    if (!frame.pData || info->channelCount != 2 || info->sampleRate != 48000 ||
        info->size > capacity * sizeof(*samples) || (info->size & 3)) return -1;
    memcpy(samples, frame.pData, info->size);
    return info->size / 4;
}
