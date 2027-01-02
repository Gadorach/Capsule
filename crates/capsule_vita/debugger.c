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

// A developer can set this from GDB at the title to repeat a measured
// attract battle once. No file on the card or change to battle RNG.
static volatile uint64_t demo_seed_once;
uint64_t capsule_demo_seed(uint64_t automatic) {
    uint64_t requested = demo_seed_once;
    demo_seed_once = 0;
    return requested ? requested : automatic;
}

// Independent of title demos and never consulted by Story or a room.
static volatile uint64_t challenge_seed_once;
uint64_t capsule_challenge_seed(uint64_t automatic) {
    uint64_t requested = challenge_seed_once;
    challenge_seed_once = 0;
    return requested ? requested : automatic;
}

// Opt-in display test, consumed only at the end of the opening.
static volatile uint32_t editor_sample_once;
// Optional single-use LAN test address and public key. Set the length
// last while stopped in VitaDebugger. Never stored in a player file.
static volatile unsigned char test_server_once[96];
static volatile uint32_t test_server_length;
int capsule_test_server(unsigned char *out) {
    uint32_t n = test_server_length;
    if (!out) return n > 0 && n <= sizeof(test_server_once);
    test_server_length = 0;
    if (n > sizeof(test_server_once)) return -1;
    for (uint32_t i = 0; i < n; ++i) {
        out[i] = test_server_once[i];
        test_server_once[i] = 0;
    }
    return (int)n;
}
int capsule_editor_sample(void) {
    uint32_t requested = editor_sample_once;
    editor_sample_once = 0;
    return requested == 1;
}

// VitaProfiler's ring is the queue between the producers and the card
// writer. Its capacity limits the backlog, not the length of the match.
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
static struct vp_name_entry entries[64];
static char text[2048];
static uint32_t ids[COUNT];
static uint64_t start;
// Read before and after a live transfer to detect a switch to another battle.
static volatile uint64_t trace_info[3]; // process time, source, simulation seed
static struct vp_zone_scope zone;
static int capturing, in_zone;
static uint64_t frame_start, frame_end, frame_tick;
// GDB uses profiler.enqueue_pos while active. Preserve the final cursor
// across vp_deinit so a completed fight can still be inspected at the desk.
static volatile uint32_t trace_events;

// Keep a recent GDB view as well as the complete counters in the file.
// Columns: decisions, workers, busiest worker us, time before/after jobs
// in the AI phase, display thread preemptions during Draw (or UINT32_MAX),
// fighter draw us, rigid mesh draws, CPU vertices, HUD draw us, arrivals,
// then five subintervals of Resolve (launch, units, shots, stage, hits).
enum { JOB_FRAMES = 1216 };
enum { JOB_COLUMNS = 16 };
static volatile uint32_t job_stats[JOB_FRAMES][JOB_COLUMNS];
static uint32_t job_frame, draw_preemptions;
static const char *const extra_labels[] = {
    "AI decisions", "AI workers", "Busiest AI worker us",
    "Before AI jobs us", "After AI jobs us", "Draw preemptions",
    "Fighter draw us", "Rigid draws", "CPU vertices", "HUD draw us",
    "Arrivals", "Launch us", "Separate us", "Projectiles us", "Stage us",
    "Strikes us", "Simulation tick", "Capsule capture", "Projectile contact",
    "Fighter update", "Projectile phase", "Long frame", "Slow frame", "Capture end"
};
enum { TICK_ID = JOB_COLUMNS, CAPTURE_ID, CONTACT_ID, MOVE_ID, VOLLEY_ID,
       LONG_ID, SLOW_ID, END_ID, EXTRA_COUNT };
_Static_assert(sizeof(extra_labels)/sizeof(*extra_labels) == EXTRA_COUNT, "extra trace labels");
static uint32_t extra_ids[EXTRA_COUNT];
static atomic_uint detail_sequence;

// Store the exact GDB record as aligned eight-byte pieces. Each producer
// has its own thread ID; a unique correlation ID also separates overlapping
// records. No formatting, card access or waits on any producer.
static void detail(unsigned id, const volatile void *record, size_t bytes) {
    if (!capturing) return;
    struct vp_event event = {
        .timestamp_us = sceKernelGetProcessTimeWide(),
        .thread_id = (uint32_t)sceKernelGetThreadId(),
        .name_id = extra_ids[id],
        .correlation_id = atomic_fetch_add_explicit(&detail_sequence, 1, memory_order_relaxed),
        .flags = VP_EVENT_FLAG_RAW_VALUE
    };
    const volatile uint8_t *src = record;
    for (unsigned i = 0; i < bytes / 8; ++i) {
        event.type = VP_EVENT_CUSTOM + i;
        for (unsigned j = 0; j < 8; ++j) ((uint8_t *)&event.value)[j] = src[8*i+j];
        vp_record(&profiler, &event);
    }
}

static uint32_t preemptions(void) {
    SceKernelThreadInfo info = { .size = sizeof(info) };
    if (sceKernelGetThreadInfo(sceKernelGetThreadId(), &info) < 0) return UINT32_MAX;
    return info.threadPreemptCount;
}

void capsule_trace_jobs(const uint32_t *values) {
    if (!capturing) return;
    volatile uint32_t *row = job_stats[job_frame % JOB_FRAMES];
    for (unsigned i = 0; i < 5; ++i) row[i] = values[i];
    row[5] = UINT32_MAX;
}

// This short history survives subsequent fights. Only the display thread
// writes it. Read when paused.
static volatile uint64_t slow_frames[32][9];
static volatile uint32_t slow_count;

void capsule_trace_slow(const uint64_t *values) {
    detail(SLOW_ID, values, sizeof(slow_frames[0]));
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
    struct move_record {
        uint64_t values[5];
        unsigned char labels[96];
    } sample;
    memcpy(sample.values, values, sizeof(sample.values));
    memcpy(sample.labels, labels, sizeof(sample.labels));
    detail(MOVE_ID, &sample, sizeof(sample));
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
    detail(VOLLEY_ID, sample, sizeof(*sample));
    uint32_t n = volley_count;
    slow_volleys[n % 64] = *sample;
    volley_count = n + 1;
}

// Keep these two independent rings available for live inspection.
// The simulation writes contacts, the display writes long frames. Match
// them by tick (including skipped snapshots) within the current trace_info.
struct contact_sample {
    uint64_t start, tick, response_us, flags;
    float hp_before, hp_after, recoil, point[3];
    char fighter[8], target[8], shot[24];
    uint64_t number;
    float start_point[3], end_point[3];
};
_Static_assert(sizeof(struct contact_sample) == 128, "contact layout");
static volatile struct contact_sample shot_contacts[256];
static volatile uint32_t contact_count;
static volatile uint64_t long_frames[256][16];
static volatile uint32_t long_count;

void capsule_trace_contact(const struct contact_sample *sample) {
    detail(CONTACT_ID, sample, sizeof(*sample));
    uint32_t n = contact_count;
    shot_contacts[n % 256] = *sample;
    contact_count = n + 1;
}

void capsule_trace_long_frame(const uint64_t *values) {
    detail(LONG_ID, values, sizeof(long_frames[0]));
    uint32_t n = long_count;
    for (int i = 0; i < 16; ++i) long_frames[n % 256][i] = values[i];
    long_count = n + 1;
}

int capsule_trace_start(int source, uint64_t seed) {
    trace_info[0] = 0;
    trace_events = 0;
    struct vp_name_dictionary_config cfg = {
        .entries=entries, .entry_capacity=64, .text=text, .text_capacity=sizeof(text)
    };
    if (vp_vita_init(&profiler,slots,sizeof(slots)/sizeof(slots[0])) != VP_RESULT_OK) return 0;
    if (vp_name_dictionary_init(&names,&cfg) != VP_RESULT_OK) {
        vp_deinit(&profiler);
        return 0;
    }
    for (int i=0;i<COUNT;i++) {
        if (vp_name_dictionary_register(&names,labels[i],&ids[i]) != VP_RESULT_OK) goto fail;
    }
    for (int i=0;i<EXTRA_COUNT;i++) {
        if (vp_name_dictionary_register(&names,extra_labels[i],&extra_ids[i]) != VP_RESULT_OK) goto fail;
    }
    if (vp_name_dictionary_seal(&names) != VP_RESULT_OK) goto fail;
    start = sceKernelGetProcessTimeWide();
    job_frame = 0;
    in_zone = 0;
    frame_start = frame_end = frame_tick = 0;
    atomic_store(&detail_sequence, 0);
    trace_info[1] = (uint64_t)source;
    trace_info[2] = seed;
    trace_info[0] = start;
    capturing = 1;
    detail(CAPTURE_ID, trace_info, sizeof(trace_info));
    return 1;
fail:
    vp_name_dictionary_deinit(&names);
    vp_deinit(&profiler);
    return 0;
}

// A segment ends at its last present, even if results stay open for a
// minute. The next frame after a pause starts a fresh timing interval.
static void frame_mark(uint64_t now) {
    struct vp_event event = {
        .timestamp_us = now, .thread_id = (uint32_t)sceKernelGetThreadId(),
        .type = VP_EVENT_FRAME, .name_id = ids[FRAME], .correlation_id = job_frame,
        .flags = frame_start ? 0 : VP_EVENT_FLAG_FIRST,
        .value = frame_start ? (int64_t)(now - frame_start) : 0
    };
    vp_record(&profiler, &event);
    frame_start = now;
}

void capsule_trace_boundary(void) {
    if (!capturing || !frame_start) return;
    if (in_zone) vp_zone_end(&profiler, &zone);
    in_zone = 0;
    if (frame_end) frame_mark(frame_end);
    frame_start = frame_end = 0;
}

void capsule_trace_step(int section, int active) {
    if (!capturing) return;
    volatile uint32_t *row = job_stats[job_frame % JOB_FRAMES];
    // Sample every eighth frame so the status calls don't dominate a
    // short draw. runClocks has no verified time unit on this target.
    if (job_frame % 8 == 0) {
        if (section == DRAW) draw_preemptions = preemptions();
        if (section == PRESENT && draw_preemptions != UINT32_MAX) {
            uint32_t after = preemptions();
            if (after != UINT32_MAX)
                row[5] = after - draw_preemptions;
        }
    }
    if (in_zone) vp_zone_end(&profiler,&zone);
    in_zone = 0;
    if (section == FRAME) {
        frame_end = sceKernelGetProcessTimeWide();
        struct vp_event event = {
            .timestamp_us = frame_end, .thread_id = (uint32_t)sceKernelGetThreadId(),
            .type = VP_EVENT_COUNTER
        };
        for (unsigned i = 0; i <= TICK_ID; ++i) {
            if (i == 5 && row[i] == UINT32_MAX) continue;
            event.name_id = extra_ids[i];
            event.value = i == TICK_ID ? frame_tick : row[i];
            vp_record(&profiler, &event);
        }
        ++job_frame;
        return;
    }
    if (section == WAIT) {
        frame_mark(sceKernelGetProcessTimeWide());
        frame_end = 0; // A lesson or early exit can interrupt this frame.
    }
    if (section == ASSETS) vp_counter(&profiler,ids[UNITS],active);
    if (section >= WAIT && section <= PRESENT)
        in_zone = vp_zone_begin(&profiler,ids[section],&zone) == VP_RESULT_OK;
}

void capsule_trace_sample(const uint64_t *phases, uint64_t tick, uint64_t ticks, int stationary, int steering, int frozen) {
    if (!capturing) return;
    frame_tick = tick;
    uint64_t divisor = ticks ? ticks : 1;
    for (int i = 0; i < 4; i++) vp_counter(&profiler, ids[PREP+i], phases[i]/divisor);
    for (unsigned i = 0; i < 5; ++i)
        job_stats[job_frame % JOB_FRAMES][11+i] = (uint32_t)(phases[4+i]/divisor);
    vp_counter(&profiler, ids[TICKS], ticks);
    vp_counter(&profiler, ids[STATIONARY], stationary);
    vp_counter(&profiler, ids[STEERING], steering);
    vp_counter(&profiler, ids[FROZEN], frozen);
    vp_counter(&profiler, ids[CPU_MHZ], scePowerGetArmClockFrequency());
}

void capsule_trace_graphics(const uint32_t *values) {
    if (!capturing) return;
    for (unsigned i = 0; i < 5; ++i)
        job_stats[job_frame % JOB_FRAMES][6 + i] = values[COUNT - SHOTS + i];
    for (int i = SHOTS; i < COUNT; i++)
        vp_counter(&profiler, ids[i], values[i - SHOTS]);
}

// Single consumer. The writer calls back once per 32-byte event. Batch
// those callbacks before entering newlib or touching the card.
static struct vp_stream_writer writer;
static FILE *trace_file;
static uint8_t dictionary[4096], block[64 * 1024];
static size_t used;

static int write_block(void) {
    if (used && fwrite(block, 1, used, trace_file) != used) return -1;
    used = 0;
    return 0;
}

static int write_trace(void *unused, const uint8_t *bytes, size_t len) {
    (void)unused;
    if (len > sizeof(block)) return -1;
    if (len > sizeof(block) - used && write_block()) return -1;
    memcpy(block + used, bytes, len);
    used += len;
    return 0;
}

static int open_trace(int source) {
    const char *path = source == 2 ? "ux0:data/capsule/demo.vptrace" :
                       source == 1 ? "ux0:data/capsule/room.vptrace" :
                                     "ux0:data/capsule/battle.vptrace";
    trace_file = fopen(path, "wb");
    if (!trace_file) return -1;
    used = 0;
    struct vp_stream_writer_config config = {
        .context=&profiler, .names=&names, .write=write_trace,
        .dictionary_buffer=dictionary, .dictionary_buffer_capacity=sizeof(dictionary)
    };
    if (vp_stream_writer_init(&writer,&config) != VP_RESULT_OK ||
        vp_stream_writer_begin(&writer,start) != VP_RESULT_OK) return -1;
    return 0;
}

// action: 0 periodic drain, 1 flush at a pause, 2 final drain after
// all producers have joined. A failed sink never blocks a producer.
int capsule_trace_pump(int source, int action) {
    int rc = 0;
    if (!trace_file) rc = open_trace(source);
    size_t drained = 0;
    if (!rc) {
        do {
            if (vp_stream_writer_drain(&writer, 4096, &drained) != VP_RESULT_OK) rc = -1;
        } while (!rc && action && drained == 4096);
    }
    if (!rc && action == 2) {
        struct vp_stats stats;
        if (vp_get_stats(&profiler, &stats) != VP_RESULT_OK) rc = -1;
        else {
            uint64_t totals[] = {job_frame, stats.dropped};
            detail(END_ID, totals, sizeof(totals));
            if (vp_stream_writer_drain(&writer, 2, &drained) != VP_RESULT_OK ||
                drained != 2 ||
                vp_stream_writer_close(&writer) != VP_RESULT_OK) rc = -1;
            else if (stats.dropped) rc = 1;
        }
    }
    if (rc >= 0 && action && (write_block() || fflush(trace_file))) rc = -1;
    if (trace_file && (rc < 0 || action == 2)) {
        if (fclose(trace_file)) rc = -1;
        trace_file = NULL;
        memset(&writer, 0, sizeof(writer));
    }
    return rc;
}

void capsule_trace_stop(void) {
    capturing = 0;
    struct vp_stats stats;
    if (vp_get_stats(&profiler, &stats) == VP_RESULT_OK) trace_events = stats.accepted;
    vp_name_dictionary_deinit(&names);
    vp_deinit(&profiler);
}
