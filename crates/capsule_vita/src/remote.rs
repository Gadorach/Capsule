//! Opt-in application debugger and local frame capture for developer VPKs.
use anyhow::{Context, Result, ensure};
use std::{ffi::CString, net::Ipv4Addr};
use std::{sync::mpsc, thread, time::Duration};

unsafe extern "C" {
    fn capsule_network(peer: *const std::ffi::c_char, ip: *mut u8, wait: i32) -> i32;
    fn capsule_remote_start(peer: *const std::ffi::c_char, debug: i32) -> i32;
    fn capsule_remote_stop();
    fn capsule_demo_seed(automatic: u64) -> u64;
    fn capsule_challenge_seed(automatic: u64) -> u64;
    fn capsule_editor_sample() -> i32;
    #[cfg(feature = "server-test")]
    fn capsule_test_server(out: *mut u8) -> i32;
    fn capsule_trace_start(source: i32, seed: u64) -> i32;
    fn capsule_trace_step(section: i32, units: i32);
    fn capsule_trace_graphics(values: *const u32);
    fn capsule_trace_jobs(values: *const u32);
    fn capsule_trace_slow(values: *const u64);
    fn capsule_trace_move(values: *const u64, labels: *const u8);
    fn capsule_trace_volley(sample: *const crate::diagnostics::volley::Volley);
    fn capsule_trace_contact(sample: *const crate::diagnostics::volley::Contact);
    fn capsule_trace_long_frame(values: *const u64);
    fn capsule_trace_sample(
        phases: *const u64,
        tick: u64,
        ticks: u64,
        stationary: i32,
        steering: i32,
        frozen: i32,
    );
    fn capsule_trace_boundary();
    fn capsule_trace_pump(source: i32, action: i32) -> i32;
    fn capsule_trace_stop();
}

pub fn demo_seed(automatic: u64) -> u64 {
    unsafe { capsule_demo_seed(automatic) }
}

pub fn challenge_seed(automatic: u64) -> u64 {
    unsafe { capsule_challenge_seed(automatic) }
}

pub fn editor_sample() -> bool {
    unsafe { capsule_editor_sample() != 0 }
}

#[cfg(feature = "server-test")]
pub fn test_server_available() -> bool {
    unsafe { capsule_test_server(std::ptr::null_mut()) == 1 }
}
#[cfg(feature = "server-test")]
pub fn take_test_server() -> Result<Option<String>> {
    let mut bytes = [0; 96];
    let n = usize::try_from(unsafe { capsule_test_server(bytes.as_mut_ptr()) })?;
    Ok(if n == 0 {
        None
    } else {
        Some(std::str::from_utf8(&bytes[..n])?.to_owned())
    })
}

pub fn contact(sample: &crate::diagnostics::volley::Contact) {
    unsafe { capsule_trace_contact(sample) }
}

/// Sample long individual moves even after the frame capture has ended.
/// Fixed-width fields keep the worker path free of allocation and I/O.
pub fn movement(
    start: u64,
    tick: u64,
    id: capsule_simulation::unit::UnitId,
    unit: &capsule_simulation::battle::BattleUnit,
) {
    let elapsed = crate::diagnostics::micros().saturating_sub(start);
    if elapsed < 8000 {
        return;
    }
    let state = unit.state();
    let layer = state.upper.as_ref().unwrap_or(&state.body);
    let values = [start, tick, elapsed, id.index() as u64, layer.ticks as u64];
    let mut labels = [0u8; 96];
    let names = [
        unit.profile().id.as_str(),
        state.body.action.as_str(),
        layer.action.as_str(),
        layer.role.as_str(),
    ];
    for (slot, text) in labels.chunks_exact_mut(24).zip(names) {
        let n = text.len().min(slot.len() - 1);
        slot[..n].copy_from_slice(&text.as_bytes()[..n]);
    }
    unsafe { capsule_trace_move(values.as_ptr(), labels.as_ptr()) }
}

pub fn volley(start: u64, tick: u64, elapsed: u64, shots: &[capsule_simulation::battle::Projectile]) {
    let mut sample = crate::diagnostics::volley::Volley::default();
    sample.start = start;
    sample.tick = tick;
    sample.elapsed = elapsed;
    for shot in shots {
        let behaviour = shot
            .definition()
            .and_then(|d| d.behaviour.as_ref())
            .map_or("", |id| id.as_str());
        sample.add(
            shot.owner.index() as u32,
            shot.profile().id.as_str(),
            shot.name.as_str(),
            behaviour,
        );
    }
    // The simulation thread owns this table. C copies the row synchronously.
    unsafe { capsule_trace_volley(&sample) }
}

/// Lifetime of the menu and all its battles.
#[derive(Default)]
pub struct Remote {
    pub status: Option<String>,
}

impl Remote {
    pub fn peer() -> Result<Ipv4Addr> {
        let text =
            std::fs::read_to_string("ux0:data/capsule/debug-pc.txt").context("Missing debug-pc.txt")?;
        let peer: Ipv4Addr = text.trim().parse()?;
        ensure!(peer.is_private(), "Use a private IPv4 address for the PC");
        Ok(peer)
    }

    pub fn automatic(&mut self) {
        if let Err(error) = Self::peer().and_then(|peer| self.start(peer, true, false)) {
            checkpoint!("VitaDebugger offline: {error:#}");
        }
    }

    pub fn start(&mut self, peer: Ipv4Addr, gdb: bool, wait: bool) -> Result<()> {
        ensure!(
            self.status.is_none() && peer.is_private(),
            "Invalid debug session"
        );
        let host = CString::new(peer.to_string())?;
        let mut ip = [0u8; 16];
        // The bridge accepts one IPv4 string and writes at most 16 bytes.
        let rc = unsafe { capsule_network(host.as_ptr(), ip.as_mut_ptr(), i32::from(wait)) };
        ensure!(rc == 0, "Wi-Fi unavailable (0x{rc:08x}). Connect and retry.");
        let end = ip.iter().position(|b| *b == 0).context("Invalid address")?;
        let local: Ipv4Addr = std::str::from_utf8(&ip[..end])?.parse()?;
        ensure!(
            local.is_private() && local != peer,
            "Check Vita and PC LAN addresses"
        );
        checkpoint!("VitaDebugger: Vita {local}, PC {peer}, GDB={gdb}");
        let rc = unsafe { capsule_remote_start(host.as_ptr(), i32::from(gdb)) };
        ensure!(
            rc == 0,
            "VitaDebugger error {rc}. Check KuBridge for GDB. Restart Capsule Debug to retry."
        );
        let status = if gdb {
            format!("GDB   {local}:1234")
        } else {
            format!("Logs   {local}  >  {peer}")
        };
        checkpoint!("VitaDebugger active: {status}");
        self.status = Some(status);
        Ok(())
    }
}

impl Drop for Remote {
    fn drop(&mut self) {
        // The menu exits only after the audio worker has joined.
        unsafe { capsule_remote_stop() }
    }
}

#[derive(Clone, Copy)]
#[repr(i32)]
enum Source {
    Battle,
    Room,
    Demo,
}
pub struct Trace {
    source: Source,
    worker: Option<(mpsc::SyncSender<()>, thread::JoinHandle<i32>)>,
    active: bool,
}
impl Trace {
    pub fn long_frame(
        &self,
        frame: &crate::pipeline::Frame,
        previous: crate::diagnostics::Simulation,
        [start, simulated, loaded, drawn, done]: [u64; 5],
        fx: u64,
    ) {
        if done - start < 22_000 {
            return;
        }
        let delta = frame.timing.since(previous);
        let [prep, ai, movement, resolve, _, _, shots, _, strikes] = delta.phases();
        let values = [
            start,
            frame.timing.ticks,
            delta.ticks,
            frame.units.len() as u64,
            frame.shots as u64,
            simulated - start,
            loaded - simulated,
            drawn - loaded,
            done - drawn,
            fx,
            prep,
            ai,
            movement,
            resolve,
            shots,
            strikes,
        ];
        unsafe { capsule_trace_long_frame(values.as_ptr()) }
    }

    pub fn slow_frame(&self, values: [u64; 9]) {
        // The C side copies all nine fields synchronously, even after pause.
        unsafe { capsule_trace_slow(values.as_ptr()) }
    }
    pub fn graphics(&self, frame: &crate::pipeline::Frame, world: &crate::render::World, workers: usize) {
        let values = [
            frame.shots,
            frame.visuals.pieces.len(),
            world.stats.vertices,
            world.stats.draws,
            world.stats.omitted,
            world.stats.us as usize,
            frame.hits,
            workers,
            world.fighters.us as usize,
            world.fighters.rigid_draws,
            world.fighters.cpu_vertices,
            world.hud_us as usize,
            frame.arrivals,
        ];
        let values = values.map(|v| v as u32);
        // Read synchronously by the display thread's trace writer.
        unsafe { capsule_trace_graphics(values.as_ptr()) }
    }
    pub fn sample(&self, frame: &crate::pipeline::Frame, previous: crate::diagnostics::Simulation) {
        let delta = frame.timing.since(previous);
        let phases = delta.phases();
        // Four totals, then five intervals within Resolve.
        unsafe {
            capsule_trace_jobs(frame.decisions.as_ptr());
            capsule_trace_sample(
                phases.as_ptr(),
                frame.timing.ticks,
                delta.ticks,
                frame.idle_ai as i32,
                frame.steering_ai as i32,
                i32::from(frame.frozen),
            )
        }
    }
    fn begin(source: Source, seed: u64) -> Self {
        let active = unsafe { capsule_trace_start(source as i32, seed) } != 0;
        let mut trace = Self {
            source,
            worker: None,
            active,
        };
        if !active {
            checkpoint!("Could not initialize VitaProfiler");
            return trace;
        }
        // One consumer for the whole fight. A queued flush covers any
        // subsequent pause too. Disconnect requests the final drain.
        let (send, receive) = mpsc::sync_channel(1);
        match thread::Builder::new().stack_size(256 * 1024).spawn(move || {
            loop {
                let action = match receive.recv_timeout(Duration::from_millis(200)) {
                    Err(mpsc::RecvTimeoutError::Timeout) => 0,
                    Ok(()) => 1,
                    Err(mpsc::RecvTimeoutError::Disconnected) => 2,
                };
                let rc = unsafe { capsule_trace_pump(source as i32, action) };
                if rc != 0 || action == 2 {
                    return rc;
                }
            }
        }) {
            Ok(worker) => trace.worker = Some((send, worker)),
            Err(e) => checkpoint!("Trace worker unavailable, limited to profiler buffer: {e}"),
        }
        trace
    }
    pub fn start(seed: u64) -> Self {
        Self::begin(Source::Battle, seed)
    }
    pub fn room() -> Self {
        Self::begin(Source::Room, crate::room::SEED)
    }
    pub fn demo(seed: u64) -> Self {
        Self::begin(Source::Demo, seed)
    }
    pub fn step(&self, section: i32, units: usize) {
        unsafe { capsule_trace_step(section, units as i32) }
    }
    pub fn flush(&self) {
        unsafe { capsule_trace_boundary() }
        if let Some((send, _)) = &self.worker {
            let _ = send.try_send(());
        }
    }
}
impl Drop for Trace {
    fn drop(&mut self) {
        if !self.active {
            return;
        }
        unsafe { capsule_trace_boundary() }
        let result = if let Some((send, worker)) = self.worker.take() {
            drop(send);
            worker.join().unwrap_or(-1)
        } else {
            unsafe { capsule_trace_pump(self.source as i32, 2) }
        };
        unsafe { capsule_trace_stop() }
        let name = match self.source {
            Source::Battle => "battle",
            Source::Room => "room",
            Source::Demo => "demo",
        };
        match result {
            0 => checkpoint!("Saved {name}.vptrace"),
            1 => checkpoint!("Incomplete {name}.vptrace: profiler queue overflowed"),
            _ => checkpoint!("Could not finish {name}.vptrace"),
        }
    }
}
