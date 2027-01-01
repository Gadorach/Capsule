//! Local diagnostics for hardware testing. No network or system plugins.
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

#[derive(Default, Clone, Copy)]
pub struct Simulation {
    pub ticks: u64,
    phases: [u64; 4],
}

impl Simulation {
    #[cfg(not(target_os = "vita"))]
    pub fn add_tick(&mut self, current: Self, previous: Self) {
        self.ticks += current.ticks - previous.ticks;
        for i in 0..4 {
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
    pub fn phases(&self) -> [u64; 4] {
        self.phases
    }

    pub fn record(&mut self, phase: capsule_simulation::battle::BattlePhase, duration: u64) {
        self.phases[phase as usize] += duration;
    }
}

impl std::fmt::Display for Simulation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let n = self.ticks.max(1);
        let [prep, ai, movement, resolve] = self.phases.map(|t| t / n);
        let total = self.phases.iter().sum::<u64>() / n;
        write!(
            f,
            "{} ticks us/tick: total={total} prep={prep} ai={ai} move={movement} resolve={resolve}",
            self.ticks
        )
    }
}
