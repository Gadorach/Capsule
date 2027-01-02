#include <stdint.h>
#include <stddef.h>

#ifdef VITA
#include <vitaGL.h>
#include <psp2/ctrl.h>
#include <psp2/touch.h>
#include <psp2/io/fcntl.h>
#include <psp2/io/stat.h>
#include <psp2/kernel/cpu.h>
#include <psp2/kernel/processmgr.h>
#include <psp2/kernel/threadmgr.h>
#include <stdio.h>
#include <string.h>
#include <stdlib.h>
#include <malloc.h>
#include <psp2/power.h>
#include <psp2/display.h>

unsigned int _newlib_heap_size_user = 192 * 1024 * 1024;

size_t graphics_free(void) {
    return vglMemFree(VGL_MEM_VRAM);
}

uint32_t heap_remaining(void) {
    size_t used = mallinfo().uordblks;
    return used < _newlib_heap_size_user ? _newlib_heap_size_user - used : 0;
}

#define LOG_FILE "ux0:data/capsule/debug.log"
#define LAST_LOG "ux0:data/capsule/previous.log"

// Each checkpoint is a separate write and close so it survives a later crash.
// The caller passes a bounded UTF-8 buffer, not necessarily NUL-terminated.
void write_checkpoint(const char *message, size_t length) {
#ifdef CAPSULE_DEBUGGER
    extern void capsule_live_log(const char *, size_t);
    capsule_live_log(message, length);
#endif
    SceUID file = sceIoOpen(LOG_FILE, SCE_O_CREAT | SCE_O_WRONLY | SCE_O_APPEND, 0666);
    if (file < 0) return;
    sceIoWrite(file, message, length);
    sceIoClose(file);
}

static void startup_message(const char *message) {
    write_checkpoint(message, strlen(message));
}

int run_on_stack(SceKernelChangeStackFunc entry) {
    sceIoMkdir("ux0:data/capsule", 0777);
    SceIoStat status;
    if (sceIoGetstat(LOG_FILE, &status) == 0) {
        sceIoRemove(LAST_LOG);
        sceIoRename(LOG_FILE, LAST_LOG);
    }
    startup_message("Capsule: process started; reserving game stack\n");
    const size_t size = 4 * 1024 * 1024;
    void *stack = malloc(size);
    if (!stack) {
        startup_message("Cannot allocate 4 MiB game stack\n");
        return -1;
    }
    int result = sceKernelCallWithChangeStack(stack, size, entry, 0);
    free(stack);
    char line[80];
    snprintf(line, sizeof(line), "Game stack returned 0x%08x\n", (unsigned)result);
    startup_message(line);
    return result;
}

uint64_t clock_us(void) { return sceKernelGetProcessTimeWide(); }

// Ask through the standard per-app power API; leave firmware limits and
// externally selected profiles in control. Wi-Fi may limit CPU requests.
int cpu_mhz(void) { return scePowerGetArmClockFrequency(); }

#ifdef CAPSULE_DEBUGGER
// Read from the matching ELF with GDB, even before a battle starts. Only the
// display thread writes samples. Keep transitions in memory to avoid card I/O.
struct clock_sample {
    uint64_t time_us;
    int cpu, bus, gpu;
    unsigned int event;
};
static volatile struct clock_sample clock_history[32];
static volatile unsigned int clock_count;
static uint64_t next_sample;

static void sample_clocks(unsigned int event) {
    uint64_t now = clock_us();
    if (!event && now < next_sample) return;
    next_sample = now + 250000;
    struct clock_sample sample = {
        now, cpu_mhz(), scePowerGetBusClockFrequency(), scePowerGetGpuClockFrequency(), event
    };
    unsigned int n = clock_count;
    if (n && !event) {
        struct clock_sample previous = clock_history[(n - 1) % 32];
        if (previous.cpu == sample.cpu && previous.bus == sample.bus && previous.gpu == sample.gpu)
            return;
    }
    clock_history[n % 32] = sample;
    clock_count = n + 1;
}
#else
#define sample_clocks(event) ((void)0)
#endif

void request_battle_clocks(void) {
    sample_clocks(1);
#ifdef CAPSULE_PASSIVE_CLOCKS
    char line[128];
    snprintf(line, sizeof(line), "Passive clocks: CPU=%d MHz bus=%d MHz GPU=%d MHz\n",
             cpu_mhz(), scePowerGetBusClockFrequency(), scePowerGetGpuClockFrequency());
#else
    int before = cpu_mhz();
    int bus = scePowerGetBusClockFrequency();
    int bus_rc = bus > 0 && bus < 222 ? scePowerSetBusClockFrequency(222) : 0;
    int rc = before < 444 ? scePowerSetArmClockFrequency(444) : 0;
    int fallback = 0;
    int current = cpu_mhz();
    if (current > 0 && current < 333)
        fallback = scePowerSetArmClockFrequency(333);
    char line[176];
    snprintf(line, sizeof(line),
             "Clock request CPU %d -> %d MHz (444 rc=%d fallback rc=%d), bus %d -> %d MHz (rc=%d)\n",
             before, cpu_mhz(), rc, fallback, bus, scePowerGetBusClockFrequency(), bus_rc);
    sample_clocks(2);
#endif
    startup_message(line);
}

void log_simulation_cpu(int worker) {
    char line[128];
    snprintf(line, sizeof(line),
             "Simulation worker %d: core=%d affinity=0x%x CPU=%d MHz bus=%d MHz GPU=%d MHz\n",
             worker, sceKernelGetCpuId(),
             (unsigned)sceKernelGetThreadCpuAffinityMask(sceKernelGetThreadId()),
             scePowerGetArmClockFrequency(), scePowerGetBusClockFrequency(), scePowerGetGpuClockFrequency());
    startup_message(line);
}

uint32_t poll_pad(uint8_t *axes) {
    sample_clocks(0);
    SceCtrlData pad = {0};
    if (sceCtrlPeekBufferPositive(0, &pad, 1) < 1) return 0;
    axes[0] = pad.lx;
    axes[1] = pad.ly;
    axes[2] = pad.rx;
    axes[3] = pad.ry;
    return pad.buttons;
}

static SceTouchPanelInfo panel;
int menu_pointer(float *xy) {
    SceTouchData sample = {0};
    if (sceTouchPeek(SCE_TOUCH_PORT_FRONT, &sample, 1) < 1 || !sample.reportNum) return 0;
    xy[0] = (sample.report[0].x - panel.minAaX) * 960.f / (1 + panel.maxAaX - panel.minAaX);
    xy[1] = (sample.report[0].y - panel.minAaY) * 544.f / (1 + panel.maxAaY - panel.minAaY);
    return 1;
}

int open_screen(void) {
    request_battle_clocks();
    if (sceTouchGetPanelInfo(SCE_TOUCH_PORT_FRONT, &panel) == 0)
        sceTouchSetSamplingState(SCE_TOUCH_PORT_FRONT, SCE_TOUCH_SAMPLING_STATE_START);
    sceCtrlSetSamplingMode(SCE_CTRL_MODE_ANALOG);
#ifdef CAPSULE_VITA3K
    // Vita3K has no installed PSM shader compiler and stubs the budget and
    // mspace queries. The private emulator build uses vitaGL2's own compiler
    // and fixed pools; hardware continues to use the OS memory thresholds.
    startup_message("Starting vitaGL2 with vita-shaderc (Vita3K)\n");
    vglInitWithCustomSizes(0, 960, 544, 32 * 1024 * 1024, 80 * 1024 * 1024,
        0, 0, SCE_GXM_MULTISAMPLE_NONE);
#else
    SceIoStat info;
    if (sceIoGetstat("ur0:data/libshacccg.suprx", &info) == 0 ||
        sceIoGetstat("ur0:data/external/libshacccg.suprx", &info) == 0)
        startup_message("Shader compiler file found\n");
    else
        startup_message("Shader compiler file missing or inaccessible\n");
    startup_message("Starting vitaGL\n");
    // Leave physically contiguous memory available for SceAvPlayer. The
    // other thresholds are those of our previous vglInitExtended call.
    vglInitWithCustomThreshold(0, 960, 544, 16 * 1024 * 1024, 0,
        32 * 1024 * 1024, 0x8c6000, SCE_GXM_MULTISAMPLE_NONE);
#endif
    sample_clocks(3);
    vglWaitVblankStart(GL_TRUE);
    char line[96];
    snprintf(line, sizeof(line), "vitaGL initialized; free VRAM %u KiB, GL RAM %u KiB\n",
             (unsigned)(vglMemFree(VGL_MEM_VRAM) / 1024), (unsigned)(vglMemFree(VGL_MEM_RAM) / 1024));
    startup_message(line);
    return 1;
}

void present(void) {
    vglSwapBuffers(GL_FALSE);
}
#else
#include <SDL2/SDL.h>
#define GL_GLEXT_PROTOTYPES 1
#include <GL/gl.h>
static SDL_Window *window;

uint64_t clock_us(void) {
    return (uint64_t)(SDL_GetPerformanceCounter() * 1e6 / SDL_GetPerformanceFrequency());
}

uint32_t poll_pad(uint8_t *axes) {
    SDL_Event event;
    while (SDL_PollEvent(&event))
        if (event.type == SDL_QUIT) return 0x80000000;
    const Uint8 *keys = SDL_GetKeyboardState(NULL);
    axes[0] = 128 + 127 * (keys[SDL_SCANCODE_D] - keys[SDL_SCANCODE_A]);
    axes[1] = 128 + 127 * (keys[SDL_SCANCODE_S] - keys[SDL_SCANCODE_W]);
    axes[2] = 128 + 127 * (keys[SDL_SCANCODE_L] - keys[SDL_SCANCODE_H]);
    axes[3] = 128 + 127 * (keys[SDL_SCANCODE_M] - keys[SDL_SCANCODE_I]);
    return keys[SDL_SCANCODE_BACKSPACE] | keys[SDL_SCANCODE_ESCAPE] << 3 |
           keys[SDL_SCANCODE_UP] << 4 | keys[SDL_SCANCODE_RIGHT] << 5 |
           keys[SDL_SCANCODE_DOWN] << 6 | keys[SDL_SCANCODE_LEFT] << 7 |
           keys[SDL_SCANCODE_Q] << 8 | keys[SDL_SCANCODE_E] << 9 |
           keys[SDL_SCANCODE_U] << 12 | keys[SDL_SCANCODE_K] << 13 |
           (keys[SDL_SCANCODE_SPACE] || keys[SDL_SCANCODE_RETURN]) << 14 |
           keys[SDL_SCANCODE_J] << 15;
}

int menu_pointer(float *xy) {
    int x, y;
    uint32_t buttons = SDL_GetMouseState(&x, &y);
    xy[0] = (float)x;
    xy[1] = (float)y;
    return (buttons & SDL_BUTTON_LMASK) != 0;
}

int open_screen(void) {
    if (SDL_Init(SDL_INIT_VIDEO)) return 0;
    window = SDL_CreateWindow("Capsule Vita preview", 0, 0, 960, 544, SDL_WINDOW_OPENGL);
    return window && SDL_GL_CreateContext(window);
}

void present(void) {
    SDL_GL_SwapWindow(window);
    SDL_Delay(1);
}

void capture(uint8_t *pixels) {
    glReadPixels(0, 0, 960, 544, GL_RGB, GL_UNSIGNED_BYTE, pixels);
}
#endif

// Matches Rust's #[repr(C)] Vertex. All array data is consumed in this call.
typedef struct { float x, y, z, u, v; uint8_t rgba[4]; } Vertex;

GLuint upload(int width, int height, const uint8_t *pixels) {
    GLuint texture;
    glGenTextures(1, &texture);
    glBindTexture(GL_TEXTURE_2D, texture);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
    glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, width, height, 0, GL_RGBA, GL_UNSIGNED_BYTE, pixels);
    return texture;
}

void release_texture(GLuint texture) { glDeleteTextures(1, &texture); }

void movie_frame(GLuint texture, int width, int height, const uint8_t *pixels) {
    glBindTexture(GL_TEXTURE_2D, texture);
    glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, width, height, GL_RGBA, GL_UNSIGNED_BYTE, pixels);
}

void terrain_wrap(GLuint texture, int u, int v) {
    const GLint modes[] = {GL_REPEAT, GL_CLAMP_TO_EDGE, GL_MIRRORED_REPEAT};
    glBindTexture(GL_TEXTURE_2D, texture);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, modes[u]);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, modes[v]);
}

// Late terrain surfaces include shadows lying almost on top of the floor.
// Keep the opaque depth buffer for the next layer and for the fighters.
void terrain_layer(int mode) {
    if (mode) {
        glDepthMask(GL_FALSE);
        glDepthFunc(GL_LEQUAL);
        // Room decals (4) already have a fixed bias in their projection.
        if (mode != 4) {
            glEnable(GL_POLYGON_OFFSET_FILL);
            glPolygonOffset(-1.f, -1.f);
        }
        glDisable(GL_ALPHA_TEST);
    } else {
        glDisable(GL_POLYGON_OFFSET_FILL);
        glPolygonOffset(0.f, 0.f);
        glDepthFunc(GL_LESS);
        glDepthMask(GL_TRUE);
        glEnable(GL_ALPHA_TEST);
    }
    if (mode == 2 || mode == 4) glBlendFunc(GL_DST_COLOR, GL_ZERO);
    else if (mode == 3) glBlendFunc(GL_DST_COLOR, GL_ONE_MINUS_SRC_ALPHA);
    else glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
}

// The second layer carries only opacity. Reuse the colour UV stream and
// transform it into the mask's coordinates on texture unit one.
static int mask_active;
void terrain_mask(GLuint texture, const float *matrix) {
    glActiveTexture(GL_TEXTURE1);
    glClientActiveTexture(GL_TEXTURE1);
    glMatrixMode(GL_TEXTURE);
    mask_active = texture != 0;
    if (mask_active) {
        glEnable(GL_TEXTURE_2D);
        glBindTexture(GL_TEXTURE_2D, texture);
        glLoadMatrixf(matrix);
        glEnableClientState(GL_TEXTURE_COORD_ARRAY);
    } else {
        glDisableClientState(GL_TEXTURE_COORD_ARRAY);
        glDisable(GL_TEXTURE_2D);
        glLoadIdentity();
    }
    glMatrixMode(GL_MODELVIEW);
    glClientActiveTexture(GL_TEXTURE0);
    glActiveTexture(GL_TEXTURE0);
}

static void texture_coords(const void *uv) {
    glTexCoordPointer(2, GL_FLOAT, sizeof(Vertex), uv);
    if (mask_active) {
        glClientActiveTexture(GL_TEXTURE1);
        glTexCoordPointer(2, GL_FLOAT, sizeof(Vertex), uv);
        glClientActiveTexture(GL_TEXTURE0);
    }
}

void begin_frame(void) {
    glViewport(0, 0, 960, 544);
    glClearColor(0.05f, 0.09f, 0.16f, 1.f);
    glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);
    glEnableClientState(GL_VERTEX_ARRAY);
    glEnableClientState(GL_COLOR_ARRAY);
    glEnableClientState(GL_TEXTURE_COORD_ARRAY);
    glEnable(GL_BLEND);
    glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
    glEnable(GL_ALPHA_TEST);
    glAlphaFunc(GL_GREATER, 0.08f);
}

void trade_view(int side) {
    if (side < 0) glViewport(0, 0, 960, 544);
    else glViewport(480 * side, 0, 480, 544);
}

void versus_view(int place) {
    if (place < 0) glViewport(0, 0, 960, 544);
    else glViewport((place & 1) * 480, place < 2 ? 272 : 0, 480, 272);
}

void transform(const float *matrix, int depth) {
    glMatrixMode(GL_PROJECTION);
    glLoadMatrixf(matrix);
    glMatrixMode(GL_MODELVIEW);
    glLoadIdentity();
    if (depth) glEnable(GL_DEPTH_TEST);
    else glDisable(GL_DEPTH_TEST);
}

void scene_pass(int cull, int writes) {
    glDepthMask(writes ? GL_TRUE : GL_FALSE);
    glDepthFunc(cull < 0 ? GL_LESS : GL_LEQUAL);
    glFrontFace(cull < 0 ? GL_CCW : GL_CW);
    if (cull > 0) {
        glEnable(GL_CULL_FACE);
        glCullFace(cull == 1 ? GL_BACK : GL_FRONT);
    } else glDisable(GL_CULL_FACE);
}

// Map rings and commander shadows use the disc texture with a flat tint.
void scene_colour(const float *rgba) {
    if (rgba) {
        glDisableClientState(GL_COLOR_ARRAY);
        glColor4f(rgba[0], rgba[1], rgba[2], rgba[3]);
    } else {
        glColor4f(1.f, 1.f, 1.f, 1.f);
        glEnableClientState(GL_COLOR_ARRAY);
    }
}

// The map shadow sits behind the land. Test against only the fragments
// that the covered buildings and ground have already written.
void map_shadow(int enabled) {
    glDepthMask(enabled ? GL_FALSE : GL_TRUE);
    glDepthFunc(enabled ? GL_GEQUAL : GL_LESS);
    if (enabled) {
        glDisable(GL_ALPHA_TEST);
        glBlendFunc(GL_ZERO, GL_ONE_MINUS_SRC_COLOR);
    } else {
        glEnable(GL_ALPHA_TEST);
        glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
    }
}

void clear_panel_depth(void) {
    glDepthMask(GL_TRUE);
    glClear(GL_DEPTH_BUFFER_BIT);
}

// Only the three-dimensional gauges use depth within the panel. The first
// gauge starts a fresh depth buffer without disturbing the scene colour.
void gauge_pass(int cull, int write_depth, int clear_depth) {
    if (clear_depth) clear_panel_depth();
    if (!cull) {
        glDisable(GL_DEPTH_TEST);
        glDisable(GL_CULL_FACE);
        glFrontFace(GL_CCW);
        glDepthFunc(GL_LESS);
        glDepthMask(GL_TRUE);
        return;
    }
    glEnable(GL_DEPTH_TEST);
    glDepthFunc(GL_LEQUAL);
    glDepthMask(write_depth ? GL_TRUE : GL_FALSE);
    glFrontFace(GL_CW);
    glEnable(GL_CULL_FACE);
    glCullFace(cull > 0 ? GL_BACK : GL_FRONT);
}

// Opaque, translucent, additive, sum, exclusion and darken, in effects::pass order.
// The final call restores the UI's blend, alpha test and the next depth clear.
void effect_pass(int mode) {
    glDepthMask(mode <= 0 ? GL_TRUE : GL_FALSE);
    if (mode > 0 || mode == -2) glDisable(GL_ALPHA_TEST);
    else glEnable(GL_ALPHA_TEST);
    // BlendMode::Unseen: preserve the colour under the depth mask.
    if (mode == -2) glBlendFunc(GL_ZERO, GL_ONE);
    else if (mode == 2) glBlendFunc(GL_SRC_ALPHA, GL_ONE);
    else if (mode == 3) glBlendFunc(GL_ONE, GL_ONE);
    else if (mode == 4) glBlendFunc(GL_ONE_MINUS_DST_COLOR, GL_ONE_MINUS_SRC_COLOR);
    else if (mode == 5) glBlendFunc(GL_ZERO, GL_ONE_MINUS_SRC_COLOR);
    else glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
}

// Reuse the same vertex/index buffers when the local camera sees through
// a piece. Only position is needed; the constant colour replaces its skin.
static int silhouette_active;

void silhouette(float opacity, int cull) {
    if (opacity <= 0.f) {
        silhouette_active = 0;
        glDisable(GL_CULL_FACE);
        glFrontFace(GL_CCW);
        glColor4f(1.f, 1.f, 1.f, 1.f);
        glEnableClientState(GL_COLOR_ARRAY);
        glEnableClientState(GL_TEXTURE_COORD_ARRAY);
        return;
    }
    if (!silhouette_active) {
        silhouette_active = 1;
        glDisableClientState(GL_COLOR_ARRAY);
        glDisableClientState(GL_TEXTURE_COORD_ARRAY);
        glDisable(GL_TEXTURE_2D);
        glFrontFace(GL_CW);
    }
    glColor4f(0.f, 0.f, 0.f, opacity);
    if (cull) {
        glEnable(GL_CULL_FACE);
        glCullFace(cull > 0 ? GL_BACK : GL_FRONT);
    } else {
        glDisable(GL_CULL_FACE);
    }
}

// Reuse the constant-colour path for every surface of a warping actor.
void warp_white(int enabled) {
    silhouette(enabled ? 1.f : 0.f, 0);
    if (enabled) glColor4f(1.f, 1.f, 1.f, 1.f);
}

static void select_texture(GLuint texture) {
    if (texture) {
        glEnable(GL_TEXTURE_2D);
        glBindTexture(GL_TEXTURE_2D, texture);
    } else {
        glDisable(GL_TEXTURE_2D);
    }
}

void triangles(GLuint texture, const Vertex *v, const uint16_t *indices, int count) {
    glVertexPointer(3, GL_FLOAT, sizeof(Vertex), &v->x);
    if (!silhouette_active) {
        select_texture(texture);
        texture_coords(&v->u);
        glColorPointer(4, GL_UNSIGNED_BYTE, sizeof(Vertex), v->rgba);
    }
    glDrawElements(GL_TRIANGLES, count, GL_UNSIGNED_SHORT, indices);
}

// White times (1 - destination) inverts RGB in place. Keep the existing
// depth buffer and the rest of the framebuffer outside this viewport.
void negative_world(void) {
    static const Vertex cover[] = {
        {-1, -1, 0, 0, 0, {255,255,255,255}},
        { 1, -1, 0, 0, 0, {255,255,255,255}},
        { 1,  1, 0, 0, 0, {255,255,255,255}},
        {-1,  1, 0, 0, 0, {255,255,255,255}}
    };
    static const uint16_t indices[] = {0,1,2,0,2,3};
    glMatrixMode(GL_PROJECTION);
    glLoadIdentity();
    glMatrixMode(GL_MODELVIEW);
    glLoadIdentity();
    glDisable(GL_DEPTH_TEST);
    glBlendFuncSeparate(GL_ONE_MINUS_DST_COLOR, GL_ZERO, GL_ONE, GL_ZERO);
    triangles(0, cover, indices, 6);
    glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
}

// Stage and rigid fighter meshes keep their local geometry. GPU buffers
// avoid a maximum-index scan and two array copies per draw in vitaGL.
int upload_static(GLuint *ids, const Vertex *vertices, int n, const uint16_t *indices, int count) {
    glGenBuffers(2, ids);
    glBindBuffer(GL_ARRAY_BUFFER, ids[0]);
    glBufferData(GL_ARRAY_BUFFER, n * sizeof(Vertex), vertices, GL_STATIC_DRAW);
    glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, ids[1]);
    glBufferData(GL_ELEMENT_ARRAY_BUFFER, count * sizeof(uint16_t), indices, GL_STATIC_DRAW);
    glBindBuffer(GL_ARRAY_BUFFER, 0);
    glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, 0);
    if (glGetError() != GL_NO_ERROR || !ids[0] || !ids[1]) {
        glDeleteBuffers(2, ids);
        return 0;
    }
    return 1;
}

void release_static(GLuint *ids) { glDeleteBuffers(2, ids); }

void draw_static(GLuint texture, const GLuint *ids, int count) {
    glBindBuffer(GL_ARRAY_BUFFER, ids[0]);
    glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, ids[1]);
    glVertexPointer(3, GL_FLOAT, sizeof(Vertex), (void *)offsetof(Vertex, x));
    if (!silhouette_active) {
        select_texture(texture);
        texture_coords((void *)offsetof(Vertex, u));
        glColorPointer(4, GL_UNSIGNED_BYTE, sizeof(Vertex), (void *)offsetof(Vertex, rgba));
    }
    glDrawElements(GL_TRIANGLES, count, GL_UNSIGNED_SHORT, NULL);
    glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, 0);
    glBindBuffer(GL_ARRAY_BUFFER, 0);
}
