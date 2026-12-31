use thiserror::Error;

/// Why the graphics card cannot be used.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum GraphicsError {
    /// The window cannot be drawn on.
    #[error("cannot draw on the window")]
    Surface(#[from] wgpu::CreateSurfaceError),
    /// No graphics card can be used.
    #[error("no graphics card can be used")]
    Adapter(#[from] wgpu::RequestAdapterError),
    /// The graphics card refuses to start.
    #[error("the graphics card cannot start")]
    Device(#[from] wgpu::RequestDeviceError),
    /// The graphics card cannot draw on the window.
    #[error("the graphics card `{adapter}` cannot draw on the window")]
    UnsupportedSurface {
        /// Name of the graphics card.
        adapter: String,
    },
    /// The graphics card does not answer.
    #[error("the graphics card does not answer")]
    Poll(#[from] wgpu::PollError),
    /// The graphics card has refused something or has stopped.
    #[error("the graphics card has failed: {reason}")]
    Failed {
        /// What it tells.
        reason: String,
    },
    /// A picture cannot be read back.
    #[error("cannot read the picture back")]
    Map(#[from] wgpu::MapRangeError),
}
