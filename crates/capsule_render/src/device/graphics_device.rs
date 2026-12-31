use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use tracing::{error, info};
use wgpu::{
    Adapter, Backends, Device, DeviceDescriptor, DeviceLostReason, Features, Instance, InstanceDescriptor,
    PollType, PowerPreference, Queue, RequestAdapterOptions, Surface, SurfaceTarget, TextureFormat,
    TextureFormatFeatureFlags,
};

use super::{DisplaySurface, GraphicsError};
use crate::pipeline::{DEPTH_FORMAT, PixelFormat};

/// Numbers of samples per pixel that some graphics card has.
const SAMPLES: [u32; 4] = [1, 2, 4, 8];
/// Drivers that are tried first.
const USUAL_DRIVERS: Backends = Backends::VULKAN.union(Backends::METAL);
/// Drivers to try one after the other when those before them have no graphics card.
///
/// Each can take seconds to start, even next to another that works.
const OTHER_DRIVERS: [Backends; 2] = [Backends::DX12, Backends::GL];

/// Time between two looks at the graphics card while it works.
const GLANCE: Duration = Duration::from_micros(500);

/// The graphics card.
#[derive(Debug, Clone)]
pub struct GraphicsDevice {
    /// The card.
    pub device: Device,
    /// Where its orders are sent.
    pub queue: Queue,
    adapter: Adapter,
    /// What has failed first.
    failure: Arc<Mutex<Option<String>>>,
}

impl GraphicsDevice {
    /// Starts the graphics card, to draw pictures without any window.
    ///
    /// # Errors
    /// Fails when no graphics card can be used.
    pub async fn new() -> Result<Self, GraphicsError> {
        with_drivers(async |instance| Self::open(instance, None).await).await
    }

    /// Starts the graphics card that draws on a window of `size` pixels.
    ///
    /// # Errors
    /// Fails when no graphics card can draw on the window.
    pub async fn with_window(
        window: impl Into<SurfaceTarget<'static>> + Clone,
        size: [u32; 2],
    ) -> Result<(Self, DisplaySurface), GraphicsError> {
        with_drivers(async |instance| {
            let surface = instance.create_surface(window.clone())?;
            let graphics = Self::open(instance, Some(&surface)).await?;
            let surface = DisplaySurface::new(&graphics, surface, size)?;
            Ok((graphics, surface))
        })
        .await
    }

    async fn open(instance: &Instance, surface: Option<&Surface<'_>>) -> Result<Self, GraphicsError> {
        let adapter = instance
            .request_adapter(&RequestAdapterOptions {
                power_preference: PowerPreference::HighPerformance,
                compatible_surface: surface,
                ..RequestAdapterOptions::default()
            })
            .await?;
        let (device, queue) = adapter
            .request_device(&DeviceDescriptor {
                label: Some("capsule"),
                // Gives the numbers of samples that are not on every graphics card.
                required_features: adapter.features() & Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES,
                ..DeviceDescriptor::default()
            })
            .await?;
        let description = adapter.get_info();
        info!(name = description.name, backend = %description.backend, "graphics card started");
        let failure = watch(&device);
        Ok(Self {
            device,
            queue,
            adapter,
            failure,
        })
    }

    /// Waits until the card has done what it has been asked for.
    ///
    /// Waiting inside the graphics library would keep the other threads from showing pictures.
    ///
    /// # Errors
    /// Fails when the card does not answer.
    pub fn finish_work(&self) -> Result<(), GraphicsError> {
        let is_done = Arc::new(AtomicBool::new(false));
        let done = Arc::clone(&is_done);
        self.queue
            .on_submitted_work_done(move || done.store(true, Ordering::Release));
        while !is_done.load(Ordering::Acquire) {
            thread::sleep(GLANCE);
            self.device.poll(PollType::Poll)?;
        }
        Ok(())
    }

    /// Tells whether the graphics card has failed.
    ///
    /// # Errors
    /// Gives the first failure since the start.
    pub fn check(&self) -> Result<(), GraphicsError> {
        let failure = self.failure.lock().unwrap_or_else(PoisonError::into_inner);
        failure.as_ref().map_or(Ok(()), |reason| {
            Err(GraphicsError::Failed {
                reason: reason.clone(),
            })
        })
    }

    /// Numbers of samples per pixel a picture whose colours are stored in a format can have.
    #[must_use]
    pub fn sample_counts(&self, colour: TextureFormat) -> Vec<u32> {
        let formats = [colour, DEPTH_FORMAT].map(|format| self.sample_flags(format));
        let is_supported = |samples: &u32| formats.iter().all(|flags| flags.sample_count_supported(*samples));
        SAMPLES.into_iter().filter(is_supported).collect()
    }

    /// The closest format the graphics card has, with at most the samples of the one asked for.
    pub(crate) fn supported(&self, format: PixelFormat) -> PixelFormat {
        let counts = self.sample_counts(format.colour);
        let samples = counts.into_iter().rfind(|samples| *samples <= format.samples);
        PixelFormat {
            samples: samples.unwrap_or(1),
            ..format
        }
    }

    /// What the device can do with a format, which is what every graphics card can unless it says more.
    fn sample_flags(&self, format: TextureFormat) -> TextureFormatFeatureFlags {
        let features = self.device.features();
        if features.contains(Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES) {
            self.adapter.get_texture_format_features(format).flags
        } else {
            format.guaranteed_format_features(features).flags
        }
    }

    pub(super) const fn adapter(&self) -> &Adapter {
        &self.adapter
    }
}

/// Keeps the first failure of a device, which goes on without telling it to those who draw.
fn watch(device: &Device) -> Arc<Mutex<Option<String>>> {
    let failure = Arc::new(Mutex::new(None));
    let keep = |failure: &Mutex<Option<String>>, reason: String| {
        error!("the graphics card has failed: {reason}");
        let mut failure = failure.lock().unwrap_or_else(PoisonError::into_inner);
        failure.get_or_insert(reason);
    };
    let kept = Arc::clone(&failure);
    device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
        keep(&kept, error.to_string());
    }));
    let kept = Arc::clone(&failure);
    device.set_device_lost_callback(move |reason, message| {
        if reason != DeviceLostReason::Destroyed {
            keep(&kept, message);
        }
    });
    failure
}

/// Opens something with the first drivers that have a graphics card for it.
async fn with_drivers<T>(
    open: impl AsyncFn(&Instance) -> Result<T, GraphicsError>,
) -> Result<T, GraphicsError> {
    let mut outcome = open(&instance(USUAL_DRIVERS)).await;
    for drivers in OTHER_DRIVERS {
        if !matches!(
            outcome,
            Err(GraphicsError::Adapter(_) | GraphicsError::Surface(_))
        ) {
            break;
        }
        outcome = open(&instance(drivers)).await;
    }
    outcome
}

fn instance(drivers: Backends) -> Instance {
    Instance::new(InstanceDescriptor {
        backends: drivers,
        ..InstanceDescriptor::new_without_display_handle()
    })
}
