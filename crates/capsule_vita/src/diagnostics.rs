//! Local diagnostics for hardware testing. No network or system plugins.
#[cfg(any(vita_debugger, test))]
pub(crate) mod volley;
#[cfg(target_os = "vita")]
unsafe extern "C" {
    fn write_checkpoint(message: *const u8, length: usize);
    fn clock_us() -> u64;
    fn heap_remaining() -> u32;
    fn log_simulation_cpu(worker: i32);
    fn request_battle_clocks();
    fn cpu_mhz() -> i32;
}

#[cfg(target_os = "vita")]
pub fn request_clocks() {
    unsafe { request_battle_clocks() }
}

#[cfg(target_os = "vita")]
pub fn clock_mhz() -> i32 {
    unsafe { cpu_mhz() }
}

pub fn simulation_cpu(worker: usize) {
    #[cfg(target_os = "vita")]
    unsafe {
        log_simulation_cpu(worker as i32)
    }
    #[cfg(not(target_os = "vita"))]
    let _ = worker;
}

#[cfg(target_os = "vita")]
pub fn heap_mb() -> u32 {
    unsafe { heap_remaining() / (1024 * 1024) }
}

fn line(message: std::fmt::Arguments<'_>) -> String {
    #[cfg(target_os = "vita")]
    return format!("[{} ms, {} MiB free] {message}\n", micros() / 1000, heap_mb());
    #[cfg(not(target_os = "vita"))]
    format!("{message}\n")
}

#[cfg(target_os = "vita")]
fn write_line(line: &str) {
    // The platform writes the entire slice synchronously.
    unsafe { write_checkpoint(line.as_ptr(), line.len()) }
}

#[cfg(not(target_os = "vita"))]
fn write_line(line: &str) {
    if std::env::var_os("CAPSULE_TRACE").is_some() {
        eprint!("{line}");
    }
}

pub fn log(message: std::fmt::Arguments<'_>) {
    write_line(&line(message));
}

// Keep crash and loading checkpoints synchronous. While playing, a pair of
// writes to the Vita card can otherwise cost more than two display refreshes.
#[cfg(any(target_os = "vita", feature = "preview", test))]
mod battle_log {
    use std::{sync::mpsc, thread};

    pub struct BattleLog {
        sender: Option<mpsc::SyncSender<String>>,
        worker: Option<thread::JoinHandle<()>>,
    }

    impl BattleLog {
        pub fn start() -> Self {
            Self::with_writer(super::write_line)
        }

        fn with_writer(write: impl Fn(&str) + Send + 'static) -> Self {
            let (sender, receiver) = mpsc::sync_channel::<String>(8);
            let worker = thread::Builder::new()
                .stack_size(256 * 1024)
                .spawn(move || {
                    for line in receiver {
                        write(&line);
                    }
                })
                .ok();
            Self {
                sender: Some(sender),
                worker,
            }
        }

        pub fn record(&self, message: std::fmt::Arguments<'_>) {
            // Timestamp the sample on the producer. Drop excess diagnostics
            // if the card stalls; fall back to direct writes if spawning failed.
            let line = super::line(message);
            if self.worker.is_some() {
                let _ = self.sender.as_ref().unwrap().try_send(line);
            } else {
                super::write_line(&line);
            }
        }
    }

    impl Drop for BattleLog {
        fn drop(&mut self) {
            self.sender.take();
            if let Some(worker) = self.worker.take() {
                let _ = worker.join();
            }
        }
    }

    #[cfg(test)]
    #[test]
    fn slow_card_cannot_block_display_and_shutdown_drains_pending_lines() {
        use std::sync::{Arc, Mutex};
        let (start, wait) = mpsc::channel();
        let lines = Arc::new(Mutex::new(Vec::new()));
        let output = lines.clone();
        let log = BattleLog::with_writer(move |line| {
            if output.lock().unwrap().is_empty() {
                wait.recv_timeout(std::time::Duration::from_secs(3)).unwrap();
            }
            output.lock().unwrap().push(line.trim().to_string());
        });
        for n in 0..100 {
            log.record(format_args!("{n}"));
        }
        start.send(()).unwrap();
        drop(log);
        let lines = lines.lock().unwrap();
        assert!((8..=9).contains(&lines.len()));
        for (n, line) in lines.iter().enumerate() {
            assert_eq!(*line, n.to_string());
        }
    }
}

#[cfg(any(target_os = "vita", feature = "preview", test))]
pub use battle_log::BattleLog;

macro_rules! checkpoint {
    ($($arg:tt)*) => { crate::diagnostics::log(format_args!($($arg)*)) };
}

pub fn micros() -> u64 {
    #[cfg(target_os = "vita")]
    unsafe {
        clock_us()
    }
    #[cfg(not(target_os = "vita"))]
    {
        use std::{sync::OnceLock, time::Instant};
        static START: OnceLock<Instant> = OnceLock::new();
        START.get_or_init(Instant::now).elapsed().as_micros() as u64
    }
}

// The observer is empty in ordinary builds. Debug workers have separate
// cache lines and only write their own slot. The simulation reads after
// the Rayon join; elapsed time includes any preemption inside each job.
#[cfg(any(vita_debugger, test))]
mod jobs {
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

    #[derive(Default)]
    #[repr(align(64))]
    struct Worker {
        count: AtomicU32,
        first: AtomicU32,
        start: AtomicU32,
        last: AtomicU32,
        work: AtomicU32,
    }

    #[derive(Default)]
    pub struct Decisions {
        workers: [Worker; 3],
    }

    impl Decisions {
        pub fn mark(&self, entering: bool) {
            let Some(worker) = rayon::current_thread_index().and_then(|i| self.workers.get(i)) else {
                return;
            };
            worker.mark(entering, super::micros() as u32);
        }

        pub fn summary(&self, start: u64, end: u64) -> [u32; 5] {
            let mut result = [0; 5];
            for worker in &self.workers {
                let count = worker.count.load(Relaxed);
                if count == 0 {
                    continue;
                }
                let head = worker.first.load(Relaxed).wrapping_sub(start as u32);
                let tail = (end as u32).wrapping_sub(worker.last.load(Relaxed));
                if result[0] == 0 || head < result[3] {
                    result[3] = head;
                }
                if result[0] == 0 || tail < result[4] {
                    result[4] = tail;
                }
                result[0] += count;
                result[1] += 1;
                result[2] = result[2].max(worker.work.load(Relaxed));
            }
            result
        }
    }

    impl Worker {
        fn mark(&self, entering: bool, now: u32) {
            if entering {
                if self.count.load(Relaxed) == 0 {
                    self.first.store(now, Relaxed);
                }
                self.start.store(now, Relaxed);
            } else {
                let elapsed = now.wrapping_sub(self.start.load(Relaxed));
                self.last.store(now, Relaxed);
                self.work.store(self.work.load(Relaxed) + elapsed, Relaxed);
                self.count.store(self.count.load(Relaxed) + 1, Relaxed);
            }
        }
    }

    #[cfg(test)]
    #[test]
    fn overlapping_jobs_use_elapsed_time_per_worker_across_wrap() {
        let jobs = Decisions::default();
        let base = u64::from(u32::MAX) - 10;
        assert_eq!(jobs.summary(base, base + 50), [0; 5]);
        for (id, begin, end) in [(0, 2, 15), (1, 4, 35), (0, 18, 42)] {
            jobs.workers[id].mark(true, (base + begin) as u32);
            jobs.workers[id].mark(false, (base + end) as u32);
        }
        assert_eq!(jobs.summary(base, base + 50), [3, 2, 37, 2, 8]);
        let actual = Decisions::default();
        rayon::ThreadPoolBuilder::new()
            .num_threads(1)
            .build()
            .unwrap()
            .install(|| {
                actual.mark(true);
                actual.mark(false);
            });
        assert_eq!(&actual.summary(0, super::micros())[..2], &[1, 1]);
    }
}

#[cfg(vita_debugger)]
pub use jobs::Decisions;

#[derive(Default, Clone, Copy)]
pub struct Simulation {
    pub ticks: u64,
    phases: [u64; 9],
}

impl Simulation {
    #[cfg(not(target_os = "vita"))]
    pub fn add_tick(&mut self, current: Self, previous: Self) {
        self.ticks += current.ticks - previous.ticks;
        for i in 0..self.phases.len() {
            self.phases[i] += current.phases[i] - previous.phases[i];
        }
    }
    #[cfg(any(target_os = "vita", feature = "preview", test))]
    pub fn since(self, earlier: Self) -> Self {
        Self {
            ticks: self.ticks - earlier.ticks,
            phases: std::array::from_fn(|i| self.phases[i] - earlier.phases[i]),
        }
    }

    #[cfg(vita_debugger)]
    pub fn phases(&self) -> [u64; 9] {
        self.phases
    }

    pub fn record(&mut self, phase: capsule_simulation::battle::BattlePhase, duration: u64) {
        self.phases[phase as usize] += duration;
        let resolve = capsule_simulation::battle::BattlePhase::Resolve as usize;
        if phase as usize > resolve {
            self.phases[resolve] += duration;
        }
    }
}

impl std::fmt::Display for Simulation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let n = self.ticks.max(1);
        let [prep, ai, movement, resolve, launch, separate, shots, stage, hits] = self.phases.map(|t| t / n);
        let total = self.phases[..4].iter().sum::<u64>() / n;
        write!(
            f,
            "{} ticks us/tick: total={total} prep={prep} ai={ai} move={movement} resolve={resolve} (launch={launch} separate={separate} projectiles={shots} stage={stage} strikes={hits})",
            self.ticks
        )
    }
}

#[cfg(test)]
#[test]
fn resolution_breakdown_is_only_counted_once() {
    use capsule_simulation::battle::BattlePhase::*;
    let mut sim = Simulation::default();
    for phase in [
        Prepare,
        Think,
        Move,
        Launch,
        Separate,
        Projectiles,
        Stage,
        Strikes,
        Resolve,
    ] {
        sim.record(phase, 10);
    }
    sim.ticks = 1;
    assert_eq!(sim.phases, [10, 10, 10, 60, 10, 10, 10, 10, 10]);
    assert!(sim.to_string().contains("total=90 "));
}
