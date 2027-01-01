//! Local diagnostics for hardware testing. No network or system plugins.
#[cfg(target_os = "vita")]
unsafe extern "C" {
    fn write_checkpoint(message: *const u8, length: usize);
    fn clock_us() -> u64;
    fn heap_remaining() -> u32;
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
