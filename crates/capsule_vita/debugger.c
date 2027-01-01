// Development builds only. The local debug-pc.txt selects the permitted PC.
#include <psp2/net/net.h>
#include <psp2/net/net_syscalls.h>
#include <psp2/net/netctl.h>
#include <psp2/sysmodule.h>
#include <psp2/kernel/processmgr.h>
#include <psp2/kernel/threadmgr.h>
#include <psp2/power.h>
#include <uvdb.h>
#include <vitaprofiler_stream.h>
#include <stdio.h>
#include <string.h>
#include <stdatomic.h>

static unsigned char net_pool[1024 * 1024] __attribute__((aligned(64)));
static int module_up, net_up, ctl_up, gdb_started;
static atomic_int logging;
static SceNetInAddr allowed;

// The upstream GDB server listens on every interface. Reject unexpected
// clients before any RSP traffic. An IP filter still requires a trusted LAN.
extern int __real_sceNetSyscallAccept(int, void *, void *);
int __wrap_sceNetSyscallAccept(int socket, void *addr, void *len) {
    (void)addr;
    (void)len;
    SceNetSockaddrIn peer = {0};
    unsigned int size = sizeof(peer);
    int client = __real_sceNetSyscallAccept(socket, &peer, &size);
    if (client >= 0 && (size < 8 || peer.sin_family != SCE_NET_AF_INET ||
        !allowed.s_addr || peer.sin_addr.s_addr != allowed.s_addr)) {
        sceNetSyscallClose(client);
        return -1;
    }
    return client;
}

void capsule_live_log(const char *data, size_t length) {
    if (!atomic_load(&logging)) return;
    char line[960];
    if (length >= sizeof(line)) length = sizeof(line) - 1;
    memcpy(line, data, length);
    line[length] = '\0';
    uvdb_debugnet_write(UVDB_LOG_INFO, line);
}

// Owned by Remote for the life of the application. Opening an outgoing
// game socket must never change the permitted debugger address.
int capsule_net_init(void) {
    if (!module_up) {
        int rc = sceSysmoduleLoadModule(SCE_SYSMODULE_NET);
        if (rc < 0) return rc;
        module_up = 1;
    }
    if (!net_up) {
        SceNetInitParam init = {.memory=net_pool, .size=sizeof(net_pool)};
        int rc = sceNetInit(&init);
        if (rc < 0) return rc;
        net_up = 1;
    }
    return 0;
}

// May be retried while waiting for Wi-Fi. host is a validated private IPv4.
int capsule_network(const char *host, char *ip, int wait) {
    if (gdb_started || atomic_load(&logging)) return -1;
    int result = capsule_net_init();
    if (result < 0) return result;
    if (!ctl_up) {
        int rc = sceNetCtlInit();
        if (rc < 0) return rc;
        ctl_up = 1;
    }
    int state = 0;
    SceNetCtlInfo info = {0};
    for (int i = 0; i < 50; i++) {
        if (sceNetCtlInetGetState(&state) == 0 && state == SCE_NETCTL_STATE_CONNECTED) break;
        if (!wait) return 1;
        sceKernelDelayThread(100000);
    }
    if (state != SCE_NETCTL_STATE_CONNECTED ||
        sceNetCtlInetGetInfo(SCE_NETCTL_INFO_GET_IP_ADDRESS, &info) < 0) return 1;
    if (sceNetInetPton(SCE_NET_AF_INET, host, &allowed) != 1) return -1;
    memcpy(ip, info.ip_address, 15);
    ip[15] = '\0';
    return 0;
}

int capsule_remote_start(const char *host, int debug) {
    if (debug) {
        struct uvdb_config config = {.port=1234, .max_packet_buffer=256*1024};
        if (uvdb_configure(&config) != 0 || uvdb_register_thread("Capsule game") != 0)
            return -1;
        if (uvdb_start_server() != 0) {
            uvdb_unregister_thread();
            uvdb_shutdown();
            return -2;
        }
        gdb_started = 1;
        // Wait only for local initialization, never for a network client.
        for (int i = 0; i < 100; ++i) {
            enum uvdb_state state = uvdb_get_state();
            if (state == UVDB_STATE_CONNECTED || state == UVDB_STATE_LISTENING) break;
            if (state == UVDB_STATE_ERROR || i == 99) {
                if (uvdb_stop_server() == 0) {
                    uvdb_unregister_thread();
                    uvdb_shutdown();
                    gdb_started = 0;
                }
                return -3;
            }
            sceKernelDelayThread(10000);
        }
    } else {
        struct uvdb_debugnet_config config = {
            .server_ip=host, .port=18194, .level=UVDB_LOG_INFO
        };
        if (uvdb_debugnet_start(&config) != 0) {
            uvdb_debugnet_stop();
            return -4;
        }
        atomic_store(&logging, 1);
    }
    return 0;
}

void capsule_remote_stop(void) {
    if (atomic_exchange(&logging, 0) && uvdb_debugnet_stop() != 0) return;
    if (gdb_started) {
        if (uvdb_stop_server() != 0) return;
        uvdb_unregister_thread();
        uvdb_shutdown();
        gdb_started = 0;
    }
    if (ctl_up) { sceNetCtlTerm(); ctl_up = 0; }
    if (net_up && sceNetTerm() < 0) return;
    net_up = 0;
    if (module_up) { sceSysmoduleUnloadModule(SCE_SYSMODULE_NET); module_up = 0; }
}

// Record a bounded sequence in memory. Flush only after pausing or leaving
// battle, never on the render path. No network or KuBridge needed for this.
enum { FRAME, WAIT, ASSETS, DRAW, PRESENT, UNITS, PREP, THINK, MOVE, RESOLVE,
       TICKS, STATIONARY, STEERING, FROZEN, CPU_MHZ,
       SHOTS, PIECES, FX_VERTICES, FX_DRAWS, FX_OMITTED, FX_US, HITS, WORKERS, COUNT };
static const char *const labels[COUNT] = {
    "Frame", "Frame wait", "Asset loading", "Draw", "Present", "Active units",
    "Prepare us per tick", "AI us per tick", "Move us per tick", "Resolve us per tick",
    "Ticks", "Stationary AI", "Steering AI", "Battle stopped", "CPU MHz",
    "Projectiles", "Visual pieces", "FX vertices", "FX draws", "Omitted FX", "FX us",
    "Hit reports", "Simulation workers"
};
static struct vp_context profiler;
static struct vp_slot slots[32768];
static struct vp_name_dictionary names;
static struct vp_name_entry entries[32];
static char text[1024];
static uint32_t ids[COUNT];
static uint64_t start;
// Read before and after a live transfer to detect a switch to another
// battle. Keep this out of the already full 20-second profiler stream.
static volatile uint64_t trace_info[3]; // process time, source, simulation seed
static struct vp_zone_scope zone;
static int capturing, in_zone;

// Keep worker diagnostics beside the profiler: the frame ring already
// holds 32,400 events at 60 Hz. Only the display thread touches this table.
// Columns: decisions, workers, busiest worker us, time before/after jobs
// in the AI phase, display thread preemptions during Draw (or UINT32_MAX),
// fighter draw us, rigid mesh draws, CPU vertices, HUD draw us, arrivals,
// then five subintervals of Resolve (launch, units, shots, stage, hits).
enum { JOB_FRAMES = 1216 };
enum { JOB_COLUMNS = 16 };
static volatile uint32_t job_stats[JOB_FRAMES][JOB_COLUMNS];
static uint32_t job_frame, draw_preemptions;

static uint32_t preemptions(void) {
    SceKernelThreadInfo info = { .size = sizeof(info) };
    if (sceKernelGetThreadInfo(sceKernelGetThreadId(), &info) < 0) return UINT32_MAX;
    return info.threadPreemptCount;
}

void capsule_trace_jobs(const uint32_t *values) {
    if (capturing != 1 || job_frame >= JOB_FRAMES) return;
    for (unsigned i = 0; i < 5; ++i) job_stats[job_frame][i] = values[i];
    job_stats[job_frame][5] = UINT32_MAX;
}

// This short history survives both the 20-second profiler window and
// subsequent fights. Only the display thread writes it. Read when paused.
static volatile uint64_t slow_frames[32][9];
static volatile uint32_t slow_count;

void capsule_trace_slow(const uint64_t *values) {
    uint32_t n = slow_count;
    for (int i = 0; i < 9; ++i) slow_frames[n % 32][i] = values[i];
    slow_count = n + 1;
}

// Workers may finish at the same time. Drop a contended sample instead
// of waiting for the other core. GDB reads these only while stopped.
static volatile struct {
    uint64_t start, tick, elapsed, unit, action_tick;
    char borg[24], body[24], action[24], role[24];
} slow_moves[64];
static volatile uint32_t move_count;
static atomic_flag move_writer = ATOMIC_FLAG_INIT;

void capsule_trace_move(const uint64_t *values, const unsigned char *labels) {
    if (atomic_flag_test_and_set(&move_writer)) return;
    uint32_t n = move_count;
    _Static_assert(sizeof slow_moves[0] == 5 * sizeof(uint64_t) + 96, "movement trace layout");
    volatile unsigned char *row = (volatile unsigned char *)&slow_moves[n % 64];
    const unsigned char *numbers = (const unsigned char *)values;
    for (unsigned i = 0; i < 40; ++i) row[i] = numbers[i];
    for (unsigned i = 0; i < 96; ++i) row[40 + i] = labels[i];
    move_count = n + 1;
    atomic_flag_clear(&move_writer);
}

// One writer, the simulation thread. Keep the snapshot from the projectile
// phase itself: the displayed frame can already contain a different volley.
struct volley_sample {
    uint64_t start, tick, elapsed;
    uint32_t count, other;
    struct {
        uint32_t owner, count;
        char fighter[8], shot[24], behaviour[24];
    } groups[8];
};
_Static_assert(sizeof(struct volley_sample) == 544, "volley layout");
static volatile struct volley_sample slow_volleys[64];
static volatile uint32_t volley_count;

void capsule_trace_volley(const struct volley_sample *sample) {
    uint32_t n = volley_count;
    slow_volleys[n % 64] = *sample;
    volley_count = n + 1;
}

// Keep these two independent rings running after the opening trace fills.
// The simulation writes contacts, the display writes long frames. Match
// them by tick (including skipped snapshots) within the current trace_info.
struct contact_sample {
    uint64_t start, tick, response_us, flags;
    float hp_before, hp_after, recoil, point[3];
    char fighter[8], target[8], shot[24];
};
_Static_assert(sizeof(struct contact_sample) == 96, "contact layout");
static volatile struct contact_sample shot_contacts[256];
static volatile uint32_t contact_count;
static volatile uint64_t long_frames[256][16];
static volatile uint32_t long_count;

void capsule_trace_contact(const struct contact_sample *sample) {
    uint32_t n = contact_count;
    shot_contacts[n % 256] = *sample;
    contact_count = n + 1;
}

void capsule_trace_long_frame(const uint64_t *values) {
    uint32_t n = long_count;
    for (int i = 0; i < 16; ++i) long_frames[n % 256][i] = values[i];
    long_count = n + 1;
}

void capsule_trace_start(int source, uint64_t seed) {
    trace_info[0] = 0;
    struct vp_name_dictionary_config cfg = {
        .entries=entries, .entry_capacity=32, .text=text, .text_capacity=sizeof(text)
    };
    if (vp_vita_init(&profiler,slots,sizeof(slots)/sizeof(slots[0])) != VP_RESULT_OK) return;
    if (vp_name_dictionary_init(&names,&cfg) != VP_RESULT_OK) {
        vp_deinit(&profiler);
        return;
    }
    for (int i=0;i<COUNT;i++) {
        if (vp_name_dictionary_register(&names,labels[i],&ids[i]) != VP_RESULT_OK) goto fail;
    }
    if (vp_name_dictionary_seal(&names) != VP_RESULT_OK) goto fail;
    start = sceKernelGetProcessTimeWide();
    job_frame = 0;
    trace_info[1] = (uint64_t)source;
    trace_info[2] = seed;
    trace_info[0] = start;
    capturing = 1;
    return;
fail:
    vp_name_dictionary_deinit(&names);
    vp_deinit(&profiler);
}

void capsule_trace_step(int section, int active) {
    if (capturing != 1) return;
    // Sample every eighth frame so the status calls don't dominate a
    // short draw. runClocks has no verified time unit on this target.
    if (job_frame < JOB_FRAMES && job_frame % 8 == 0) {
        if (section == DRAW) draw_preemptions = preemptions();
        if (section == PRESENT && draw_preemptions != UINT32_MAX) {
            uint32_t after = preemptions();
            if (after != UINT32_MAX)
                job_stats[job_frame][5] = after - draw_preemptions;
        }
    }
    if (section == FRAME && in_zone) ++job_frame;
    if (in_zone) vp_zone_end(&profiler,&zone);
    in_zone = 0;
    if (section == WAIT) {
        if (sceKernelGetProcessTimeWide() - start >= 20000000) {
            capturing = 2;
            return;
        }
        vp_frame_mark(&profiler,ids[FRAME]);
    }
    if (section == ASSETS) vp_counter(&profiler,ids[UNITS],active);
    if (section >= WAIT && section <= PRESENT)
        in_zone = vp_zone_begin(&profiler,ids[section],&zone) == VP_RESULT_OK;
}

void capsule_trace_sample(const uint64_t *phases, uint64_t ticks, int stationary, int steering, int frozen) {
    if (capturing != 1 || !ticks) return;
    for (int i = 0; i < 4; i++) vp_counter(&profiler, ids[PREP+i], phases[i]/ticks);
    if (job_frame < JOB_FRAMES) {
        for (unsigned i = 0; i < 5; ++i)
            job_stats[job_frame][11+i] = (uint32_t)(phases[4+i]/ticks);
    }
    vp_counter(&profiler, ids[TICKS], ticks);
    vp_counter(&profiler, ids[STATIONARY], stationary);
    vp_counter(&profiler, ids[STEERING], steering);
    vp_counter(&profiler, ids[FROZEN], frozen);
    vp_counter(&profiler, ids[CPU_MHZ], scePowerGetArmClockFrequency());
}

void capsule_trace_graphics(const uint32_t *values) {
    if (capturing != 1) return;
    if (job_frame < JOB_FRAMES) {
        for (unsigned i = 0; i < 5; ++i)
            job_stats[job_frame][6 + i] = values[COUNT - SHOTS + i];
    }
    for (int i = SHOTS; i < COUNT; i++)
        vp_counter(&profiler, ids[i], values[i - SHOTS]);
}

static int write_trace(void *file, const uint8_t *bytes, size_t len) {
    return fwrite(bytes, 1, len, file) == len ? 0 : -1;
}

int capsule_trace_save(int source) {
    if (!capturing) return 0;
    capsule_trace_step(0,0);
    capturing = 0;
    static uint8_t dictionary[4096];
    struct vp_stream_writer writer = {0};
    const char *path = source == 2 ? "ux0:data/capsule/demo.vptrace" :
                       source == 1 ? "ux0:data/capsule/room.vptrace" :
                                     "ux0:data/capsule/battle.vptrace";
    FILE *file = fopen(path,"wb");
    int result = -1;
    if (file) {
        struct vp_stream_writer_config config = {
            .context=&profiler, .names=&names, .write=write_trace, .write_user=file,
            .dictionary_buffer=dictionary, .dictionary_buffer_capacity=sizeof(dictionary)
        };
        if (vp_stream_writer_init(&writer,&config) == VP_RESULT_OK &&
            vp_stream_writer_begin(&writer,start) == VP_RESULT_OK) {
            size_t drained = 0;
            int rc;
            do { rc = vp_stream_writer_drain(&writer,256,&drained); }
            while (rc == VP_RESULT_OK && drained != 0);
            if (rc == VP_RESULT_OK && vp_stream_writer_close(&writer) == VP_RESULT_OK) result = 1;
        }
        if (fclose(file)) result = -1;
    }
    vp_name_dictionary_deinit(&names);
    vp_deinit(&profiler);
    return result;
}
