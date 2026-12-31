use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Instant;

use capsule_model::enlargement::EnlargingNetwork;
use capsule_model::texture::TextureImage;
use tracing::debug;
use wgpu::{CommandEncoder, CommandEncoderDescriptor, Texture};

use super::network_passes::{NetworkStep, PaintedPart};
use super::{
    EnlargementError, NetworkPasses, PictureSource, PictureStretcher, SeenPicture, WaitingPicture, WorkPace,
};
use crate::device::GraphicsDevice;
use crate::queue::WorkQueue;

/// Name of the thread that makes the pictures larger.
const ENLARGER: &str = "enlarger";

/// Makes the pictures that have been seen larger, in a thread of its own.
#[derive(Debug)]
pub(crate) struct PictureEnlarger {
    queue: Arc<WorkQueue<SeenPicture>>,
    stretcher: PictureStretcher,
    thread: Option<JoinHandle<()>>,
}

impl PictureEnlarger {
    /// Starts to wait for pictures.
    pub(crate) fn new(
        graphics: &GraphicsDevice,
        network: &EnlargingNetwork,
    ) -> Result<Self, EnlargementError> {
        let queue = Arc::new(WorkQueue::default());
        let mut work = EnlargingWork {
            passes: NetworkPasses::new(graphics, network)?,
            graphics: graphics.clone(),
            queue: Arc::clone(&queue),
            pace: WorkPace::default(),
        };
        let thread = thread::Builder::new()
            .name(ENLARGER.to_owned())
            .spawn(move || work.run())
            .map_err(EnlargementError::NoThread)?;
        Ok(Self {
            queue,
            stretcher: PictureStretcher::new(graphics),
            thread: Some(thread),
        })
    }

    /// A picture whose larger one goes in a texture once it has been seen.
    ///
    /// The texture, whose second version is the picture, shows it until then.
    pub(crate) fn wait_for(&self, image: &TextureImage, texture: Texture) -> Arc<WaitingPicture> {
        self.stretcher.stretch(&texture);
        Arc::new(WaitingPicture::new(
            Arc::clone(&self.queue),
            image.clone(),
            texture,
        ))
    }

    /// Waits until every picture that has been seen is larger.
    pub(crate) fn finish(&self) {
        self.queue.finish();
    }
}

impl Drop for PictureEnlarger {
    fn drop(&mut self) {
        self.queue.close();
        if let Some(thread) = self.thread.take() {
            // A thread that has failed has already told why.
            let _ = thread.join();
        }
    }
}

/// The work of the thread.
struct EnlargingWork {
    graphics: GraphicsDevice,
    passes: NetworkPasses,
    queue: Arc<WorkQueue<SeenPicture>>,
    pace: WorkPace,
}

/// Nobody asks for the pictures any more.
struct Abandoned;

impl Drop for EnlargingWork {
    fn drop(&mut self) {
        // Whoever waits for the pictures would wait for ever.
        self.queue.close();
    }
}

impl EnlargingWork {
    /// Makes the pictures larger until nobody asks for them any more.
    fn run(&mut self) {
        while let Some(SeenPicture { picture, shown }) = self.queue.next() {
            let Some(picture) = picture.upgrade() else {
                continue;
            };
            let Some(image) = picture.take() else {
                continue;
            };
            let beginning = Instant::now();
            let Some(source) = PictureSource::new(&image, shown, self.passes.reach) else {
                continue;
            };
            if self.enlarge(&source, &picture).is_err() {
                return;
            }
            let (width, height) = (image.width, image.height);
            debug!(width, height, elapsed = ?beginning.elapsed(), "picture enlarged");
        }
    }

    fn enlarge(&mut self, source: &PictureSource, picture: &WaitingPicture) -> Result<(), Abandoned> {
        let reach = self.passes.reach;
        for tile in source.tiles() {
            let colours = source.tile(&source.colours, tile, reach);
            let steps = self.passes.begin(tile, &colours, PaintedPart::Colours);
            self.do_steps(&steps)?;
            if let Some(alphas) = &source.alphas {
                let alphas = source.tile(alphas, tile, reach);
                let steps = self.passes.begin(tile, &alphas, PaintedPart::Alpha);
                self.do_steps(&steps)?;
            }
            let mut encoder = self.encoder();
            self.passes.deliver(&mut encoder, tile, &picture.texture);
            self.graphics.queue.submit([encoder.finish()]);
        }
        Ok(())
    }

    /// Does some steps, a few at a time, so that the graphics card can draw what the player sees between them.
    fn do_steps(&mut self, mut steps: &[NetworkStep]) -> Result<(), Abandoned> {
        while !steps.is_empty() {
            if self.queue.is_closed() {
                return Err(Abandoned);
            }
            let (now, later) = steps.split_at(self.pace.steps(steps.iter().map(NetworkStep::groups)));
            let mut encoder = self.encoder();
            self.passes.advance(&mut encoder, now);
            let beginning = Instant::now();
            self.graphics.queue.submit([encoder.finish()]);
            self.graphics.finish_work().map_err(|_| Abandoned)?;
            let groups = now.iter().map(NetworkStep::groups).sum();
            self.pace.learn(groups, beginning.elapsed());
            steps = later;
        }
        Ok(())
    }

    fn encoder(&self) -> CommandEncoder {
        self.graphics
            .device
            .create_command_encoder(&CommandEncoderDescriptor {
                label: Some("enlargement"),
            })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::LazyLock;

    use capsule_model::enlargement::Convolution;
    use capsule_model::texture::TextureWrap;
    use wgpu::{
        Extent3d, Origin3d, TexelCopyBufferLayout, TexelCopyTextureInfo, TextureAspect, TextureDescriptor,
        TextureDimension, TextureFormat, TextureUsages,
    };

    use super::*;
    use crate::device::PictureTarget;
    use crate::enlargement::PictureUse;

    /// The card that the tests share, as some drivers refuse now and then to start it several times at once.
    static GRAPHICS: LazyLock<GraphicsDevice> =
        LazyLock::new(|| pollster::block_on(GraphicsDevice::new()).expect("a graphics card"));

    const SIZE: [u32; 2] = [130, 5];
    /// Position of the pixel on the right of a pixel, among those a layer reads.
    const RIGHT: usize = 5;
    /// Share of the red on the right that goes to a corner and leaves the opposite one.
    const SHARE: f32 = 0.25;
    /// What goes from a corner on the left to the one on the right above it.
    const STEP: f32 = 0.125;

    const CHANNELS: usize = 3;
    const CORNERS: usize = 4;
    const PIXELS_READ: usize = Convolution::SIDE * Convolution::SIDE;

    /// A network of a single layer, from the shares of what it reads and from what it always adds.
    fn single_layer(weights: Vec<f32>, biases: Vec<f32>) -> EnlargingNetwork {
        let layer = Convolution {
            inputs: CHANNELS,
            outputs: CHANNELS * CORNERS,
            weights,
            biases,
            slopes: None,
        };
        EnlargingNetwork {
            layers: vec![layer],
            scale: 2,
        }
    }

    fn no_weights() -> Vec<f32> {
        vec![0.0; CHANNELS * CHANNELS * CORNERS * PIXELS_READ]
    }

    /// A network that keeps the picture, but for the red of the corners.
    fn network() -> EnlargingNetwork {
        let mut weights = no_weights();
        let mut biases = vec![0.0; CHANNELS * CORNERS];
        weights[RIGHT] = SHARE;
        weights[(CORNERS - 1) * CHANNELS * PIXELS_READ + RIGHT] = -SHARE;
        biases[1] = STEP;
        biases[2] = -STEP;
        single_layer(weights, biases)
    }

    /// A network that takes away half of the colours.
    fn darkening_network() -> EnlargingNetwork {
        let mut weights = no_weights();
        for output in 0..CHANNELS * CORNERS {
            let channel = output / CORNERS;
            weights[(output * CHANNELS + channel) * PIXELS_READ + PIXELS_READ / 2] = -0.5;
        }
        single_layer(weights, vec![0.0; CHANNELS * CORNERS])
    }

    /// Shades that are far enough from black and from white for nothing to be cut.
    fn shade(place: [u32; 2]) -> [u8; 4] {
        let [x, y] = place.map(|place| place as u8);
        [100 + x % 32, 90 + y, 160, 180 + x % 16]
    }

    /// The pixel a corner of one of the picture should have.
    fn expected(place: [u32; 2], corner: [u32; 2]) -> [f32; 4] {
        let [width, _] = SIZE;
        let [red, green, blue, alpha] = shade(place).map(f32::from);
        let [right, _, _, right_alpha] = shade([(place[0] + 1) % width, place[1]]).map(f32::from);
        let moved = |right: f32| match corner {
            [0, 0] => right * SHARE,
            [1, 0] => STEP * 255.0,
            [0, 1] => -STEP * 255.0,
            _ => -right * SHARE,
        };
        // The alpha goes through the network as a shade of grey.
        [red + moved(right), green, blue, alpha + moved(right_alpha) / 3.0]
    }

    /// The pixels of a picture before it is seen, then once it has gone through a network.
    fn enlarged(network: &EnlargingNetwork, shade: fn([u32; 2]) -> [u8; 4]) -> [Vec<[u8; 4]>; 2] {
        let graphics = &*GRAPHICS;
        let [width, height] = SIZE;
        let texture = graphics.device.create_texture(&TextureDescriptor {
            label: None,
            size: Extent3d {
                width: width * 2,
                height: height * 2,
                depth_or_array_layers: 1,
            },
            mip_level_count: 2,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::COPY_DST
                | TextureUsages::COPY_SRC
                | TextureUsages::RENDER_ATTACHMENT
                | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let pixels = (0..height).flat_map(|y| (0..width).flat_map(move |x| shade([x, y])));
        let image = TextureImage::new(width, height, pixels.collect());
        graphics.queue.write_texture(
            TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 1,
                origin: Origin3d::ZERO,
                aspect: TextureAspect::All,
            },
            &image.pixels,
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: None,
            },
            Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        let enlarger = PictureEnlarger::new(graphics, network).expect("a network");
        let picture = enlarger.wait_for(&image, texture.clone());
        enlarger.finish();
        let read = || {
            let larger = PictureTarget::from(texture.clone()).read(graphics);
            let larger = larger.expect("a picture");
            larger.pixels.as_chunks().0.to_vec()
        };
        let before = read();
        picture.see(PictureUse {
            wrap: [TextureWrap::Repeat, TextureWrap::Clamp],
            has_holes: true,
        });
        enlarger.finish();
        let after = read();
        graphics.check().expect("no failure");
        [before, after]
    }

    #[test]
    fn a_picture_that_is_seen_goes_through_the_network() {
        let width = SIZE[0] * 2;
        let [_, after] = enlarged(&network(), shade);
        for (position, pixel) in after.iter().enumerate() {
            let [x, y] = [position as u32 % width, position as u32 / width];
            let expected = expected([x / 2, y / 2], [x % 2, y % 2]);
            for (value, expected) in pixel.iter().zip(expected) {
                let gap = (f32::from(*value) - expected).abs();
                assert!(gap <= 1.0, "{pixel:?} instead of {expected:?} at {x}, {y}");
            }
        }
    }

    #[test]
    fn a_picture_that_waits_shows_the_same_thing() {
        let [before, _] = enlarged(&network(), |[x, _]| [x.min(1) as u8 * 100, 0, 0, 255]);
        let reds: Vec<_> = before[..6].iter().map(|pixel| pixel[0]).collect();
        assert_eq!(reds, [0, 25, 75, 100, 100, 100]);
    }

    #[test]
    fn what_a_surface_is_made_of_is_given_back() {
        const DARK: u8 = 60;
        const LIGHT: u8 = 180;
        let stripes = |[x, _]: [u32; 2]| {
            let shade = if x % 4 < 2 { DARK } else { LIGHT };
            [shade, shade, shade, u8::MAX]
        };
        let [_, pixels] = enlarged(&darkening_network(), stripes);
        // A dark stripe and the light one that follows it, far from the sides.
        let means = [40, 44].map(|first| {
            let shades = pixels[first..first + 4].iter().map(|pixel| f32::from(pixel[0]));
            shades.sum::<f32>() / 4.0
        });
        assert!((means[0] - f32::from(DARK)).abs() < 8.0, "{means:?}");
        assert!((means[1] - f32::from(LIGHT)).abs() < 8.0, "{means:?}");
    }

    #[test]
    fn a_network_that_does_not_suit_the_pictures_is_refused() {
        let graphics = &*GRAPHICS;
        let odd = EnlargingNetwork {
            scale: 3,
            ..network()
        };
        let odd = PictureEnlarger::new(graphics, &odd);
        assert!(matches!(odd, Err(EnlargementError::UnsuitableScale { scale: 3 })));
        let mut large = network();
        large.layers[0].outputs = 65;
        let large = PictureEnlarger::new(graphics, &large);
        assert!(matches!(
            large,
            Err(EnlargementError::TooManyFeatures { features: 65, .. })
        ));
    }
}
