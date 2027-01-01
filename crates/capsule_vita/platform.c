#include <stdint.h>
#include <stddef.h>

#ifdef VITA
#include <vitaGL.h>
#include <psp2/ctrl.h>
#include <psp2/kernel/processmgr.h>
#include <psp2/kernel/threadmgr.h>
#include <stdlib.h>
#include <malloc.h>
#include <psp2/power.h>
#include <psp2/display.h>

unsigned int _newlib_heap_size_user = 192 * 1024 * 1024;

uint32_t heap_remaining(void) {
    size_t used = mallinfo().uordblks;
    return used < _newlib_heap_size_user ? _newlib_heap_size_user - used : 0;
}

int run_on_stack(SceKernelChangeStackFunc entry) {
    const size_t size = 4 * 1024 * 1024;
    void *stack = malloc(size);
    if (!stack) return -1;
    int result = sceKernelCallWithChangeStack(stack, size, entry, 0);
    free(stack);
    return result;
}

uint64_t clock_us(void) { return sceKernelGetProcessTimeWide(); }

uint32_t poll_pad(uint8_t *axes) {
    SceCtrlData pad = {0};
    if (sceCtrlPeekBufferPositive(0, &pad, 1) < 1) return 0;
    axes[0] = pad.lx;
    axes[1] = pad.ly;
    return pad.buttons;
}

int open_screen(void) {
    scePowerSetArmClockFrequency(444);
    sceCtrlSetSamplingMode(SCE_CTRL_MODE_ANALOG);
    vglInitExtended(0, 960, 544, 16 * 1024 * 1024, SCE_GXM_MULTISAMPLE_NONE);
    vglWaitVblankStart(GL_TRUE);
    return 1;
}

void present(void) {
    vglSwapBuffers(GL_FALSE);
}
#else
#include <SDL2/SDL.h>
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
    return keys[SDL_SCANCODE_BACKSPACE] | keys[SDL_SCANCODE_ESCAPE] << 3 |
           keys[SDL_SCANCODE_UP] << 4 | keys[SDL_SCANCODE_RIGHT] << 5 |
           keys[SDL_SCANCODE_DOWN] << 6 | keys[SDL_SCANCODE_LEFT] << 7 |
           keys[SDL_SCANCODE_Q] << 8 | keys[SDL_SCANCODE_E] << 9 |
           keys[SDL_SCANCODE_U] << 12 | keys[SDL_SCANCODE_K] << 13 |
           (keys[SDL_SCANCODE_SPACE] || keys[SDL_SCANCODE_RETURN]) << 14 |
           keys[SDL_SCANCODE_J] << 15;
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

void transform(const float *matrix, int depth) {
    glMatrixMode(GL_PROJECTION);
    glLoadMatrixf(matrix);
    glMatrixMode(GL_MODELVIEW);
    glLoadIdentity();
    if (depth) glEnable(GL_DEPTH_TEST);
    else glDisable(GL_DEPTH_TEST);
}

void triangles(GLuint texture, const Vertex *v, const uint16_t *indices, int count) {
    if (texture) {
        glEnable(GL_TEXTURE_2D);
        glBindTexture(GL_TEXTURE_2D, texture);
    } else {
        glDisable(GL_TEXTURE_2D);
    }
    glVertexPointer(3, GL_FLOAT, sizeof(Vertex), &v->x);
    glTexCoordPointer(2, GL_FLOAT, sizeof(Vertex), &v->u);
    glColorPointer(4, GL_UNSIGNED_BYTE, sizeof(Vertex), v->rgba);
    glDrawElements(GL_TRIANGLES, count, GL_UNSIGNED_SHORT, indices);
}
