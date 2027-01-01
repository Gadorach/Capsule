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

pub fn simulation_cpu(worker: bool) {
    #[cfg(target_os = "vita")]
    unsafe {
        log_simulation_cpu(i32::from(worker))
    }
    #[cfg(not(target_os = "vita"))]
    let _ = worker;
}

#[cfg(target_os = "vita")]
pub fn heap_mb() -> u32 {
    unsafe { heap_remaining() / (1024 * 1024) }
}

#[cfg(target_os = "vita")]
pub fn log(message: std::fmt::Arguments<'_>) {
    let line = format!(
        "[{} ms, {} MiB free] {message}\n",
        unsafe { clock_us() } / 1000,
        heap_mb()
    );
    // The platform writes the entire slice synchronously.
    unsafe { write_checkpoint(line.as_ptr(), line.len()) }
}

#[cfg(not(target_os = "vita"))]
pub fn log(message: std::fmt::Arguments<'_>) {
    if std::env::var_os("CAPSULE_TRACE").is_some() {
        eprintln!("{message}");
    }
}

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
