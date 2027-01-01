// Hardware playback of local progressive H.264 movies on Vita. Keep the GL
// texture's own tiny allocation intact; only its GXM descriptor borrows the
// decoder's output, and only until the last draw has completed.
#include <vitaGL.h>
#include <psp2/avplayer.h>
#include <psp2/sysmodule.h>
#include <malloc.h>
#include <stdint.h>
#include <string.h>

static void *cpu_alloc(void *unused, uint32_t alignment, uint32_t size) {
    (void)unused;
    return memalign(alignment < 8 ? 8 : alignment, size);
}
static void cpu_free(void *unused, void *ptr) { (void)unused; free(ptr); }

// vitaGL already owns and maps the physically contiguous pool. Borrow its
// space for this movie only, so battles keep their normal memory budget.
static void *video_alloc(void *unused, uint32_t alignment, uint32_t size) {
    (void)unused;
    if (alignment < 256) alignment = 256;
    if (alignment > (1u << 20) || (alignment & (alignment - 1)) ||
        size > UINT32_MAX - alignment - sizeof(void *)) return NULL;
    void *base = vglAlloc(size + alignment + sizeof(void *), VGL_MEM_PHYCONT);
    if (!base) return NULL;
    uintptr_t address = ((uintptr_t)base + sizeof(void *) + alignment - 1) & ~(uintptr_t)(alignment - 1);
    ((void **)address)[-1] = base;
    return (void *)address;
}
static void video_free(void *unused, void *ptr) {
    (void)unused;
    if (ptr) vglFree(((void **)ptr)[-1]);
}

static SceAvPlayerHandle player = -1;
static SceGxmTexture *descriptor;
static SceGxmTexture original;
static int loaded;

void movie_close(void) {
    if (player >= 0) {
        glFinish();
        if (descriptor) *descriptor = original;
        descriptor = NULL;
        sceAvPlayerStop(player);
        sceAvPlayerClose(player);
        player = -1;
    }
    if (loaded) sceSysmoduleUnloadModule(SCE_SYSMODULE_AVPLAYER);
    loaded = 0;
}

int movie_open(const char *path, GLuint texture) {
    if (player >= 0) return -1;
    if (sceSysmoduleIsLoaded(SCE_SYSMODULE_AVPLAYER) != 0) {
        int status = sceSysmoduleLoadModule(SCE_SYSMODULE_AVPLAYER);
        if (status < 0) return status;
        loaded = 1;
    }
    SceAvPlayerInitData init = {0};
    init.memoryReplacement.allocate = cpu_alloc;
    init.memoryReplacement.deallocate = cpu_free;
    init.memoryReplacement.allocateTexture = video_alloc;
    init.memoryReplacement.deallocateTexture = video_free;
    init.basePriority = 0xa0;
    init.numOutputVideoFrameBuffers = 5;
    init.autoStart = 1;
    player = sceAvPlayerInit(&init);
    int status = player < 0 ? player : sceAvPlayerAddSource(player, path);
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
