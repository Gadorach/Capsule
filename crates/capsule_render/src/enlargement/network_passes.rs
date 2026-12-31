use std::mem::size_of;

use capsule_model::enlargement::EnlargingNetwork;
use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindGroupLayoutDescriptor,
    BindGroupLayoutEntry, BindingResource, BindingType, Buffer, BufferAddress, BufferBinding,
    BufferBindingType, BufferDescriptor, BufferSize, BufferUsages, COPY_BYTES_PER_ROW_ALIGNMENT,
    CommandEncoder, ComputePassDescriptor, ComputePipeline, ComputePipelineDescriptor, Device, Extent3d,
    Origin3d, PipelineCompilationOptions, PipelineLayout, PipelineLayoutDescriptor, ShaderModule,
    ShaderStages, TexelCopyBufferInfo, TexelCopyBufferLayout, TexelCopyTextureInfo, Texture, TextureAspect,
    include_wgsl,
};

use super::layer_numbers::LayerNumbers;
use super::network_area::NetworkArea;
use super::picture_source::NetworkPixel;
use super::{ENLARGEMENT, EnlargementError, PictureTile};
use crate::device::GraphicsDevice;

const BUFFERS_GROUP: u32 = 0;
const AREA_GROUP: u32 = 1;
const BYTES_PER_PIXEL: u32 = 4;
/// Passes after those of the layers, which have a single area each.
const LAST_PASSES: usize = 3;
/// Largest number of pixels between two rows of the painted picture that a texture is copied from.
const ROW_ALIGNMENT: u32 = COPY_BYTES_PER_ROW_ALIGNMENT / BYTES_PER_PIXEL;

/// Pixels around one whose colours tell what the network has taken from it.
///
/// It is large enough for the edges, which the network moves on purpose, to stay where they are.
const CORRECTION_REACH: usize = 3;
/// Pixels around one that the curve between the corrections goes through.
const CURVE_REACH: usize = 2;

/// What is painted from what the network gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PaintedPart {
    /// The colours, everything being opaque.
    Colours,
    /// The alpha of the colours that are already painted.
    Alpha,
}

/// A part of the work on a part of a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct NetworkStep {
    pass: PassKind,
    /// Position of its pixels among the areas.
    area: usize,
    workgroups: [u32; 2],
}

impl NetworkStep {
    /// Number of groups of pixels it goes through.
    pub(super) const fn groups(&self) -> u32 {
        self.workgroups[0] * self.workgroups[1]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PassKind {
    /// Goes through some pixels of a layer, given by its position.
    Layer(usize),
    /// Measures what the network has taken from the colours.
    Compare,
    /// Chooses what is given back to the colours.
    Correct,
    Paint(PaintedPart),
}

/// A network in the graphics card, with the memory it needs for the largest part of a picture.
#[derive(Debug)]
pub(super) struct NetworkPasses {
    graphics: GraphicsDevice,
    /// Goes from a layer to the next one, for each of them.
    layers: Vec<(ComputePipeline, BindGroup)>,
    /// Measures what the network has taken from the colours.
    comparison: (ComputePipeline, BindGroup),
    /// Chooses what is given back to the colours.
    correction: (ComputePipeline, BindGroup),
    colours: ComputePipeline,
    alpha: ComputePipeline,
    painting: BindGroup,
    /// Pixels around a part of a picture that change what the network makes of it.
    network_reach: usize,
    /// The part of the picture that is made larger, as the network reads it.
    source: Buffer,
    painted: Buffer,
    areas: Buffer,
    area: BindGroup,
    /// Bytes between two areas.
    area_stride: usize,
    /// Pixels around a part of a picture that change what is made of it.
    pub(super) reach: usize,
}

impl NetworkPasses {
    /// Stores a network.
    pub(super) fn new(
        graphics: &GraphicsDevice,
        network: &EnlargingNetwork,
    ) -> Result<Self, EnlargementError> {
        if !(network.scale as u32).is_multiple_of(ENLARGEMENT) {
            return Err(EnlargementError::UnsuitableScale { scale: network.scale });
        }
        let most = LayerNumbers::MOST_FEATURES;
        if let Some(layer) = network.layers.iter().find(|layer| layer.outputs > most) {
            let features = layer.outputs;
            return Err(EnlargementError::TooManyFeatures { features, most });
        }
        let mut input_groups = 1;
        let layers = network.layers.iter().map(|layer| {
            let numbers = LayerNumbers::new(layer, input_groups);
            input_groups = numbers.output_groups();
            numbers
        });
        let layers: Vec<_> = layers.collect();
        let device = &graphics.device;
        let reach = network.reach() + CORRECTION_REACH + CURVE_REACH;
        let longest = PictureTile::longest_side(reach);
        let pixels = longest * longest;
        let source = buffer(
            device,
            "picture to enlarge",
            pixels * size_of::<NetworkPixel>(),
            BufferUsages::STORAGE | BufferUsages::COPY_DST,
        );
        let groups = layers.iter().map(LayerNumbers::output_groups).max();
        let features = pixels * groups.unwrap_or_default() * size_of::<NetworkPixel>();
        let features = [(); 2].map(|()| buffer(device, "features", features, BufferUsages::STORAGE));
        let [losses, corrections] = ["lost colours", "corrections"].map(|label| {
            buffer(
                device,
                label,
                pixels * size_of::<NetworkPixel>(),
                BufferUsages::STORAGE,
            )
        });
        let longest_row = row_stride(longest) as usize;
        let painted = buffer(
            device,
            "enlarged picture",
            longest_row * longest * ENLARGEMENT as usize * BYTES_PER_PIXEL as usize,
            BufferUsages::STORAGE | BufferUsages::COPY_SRC,
        );
        let programs = NetworkPrograms::new(device, network.scale);
        let mut before = &source;
        let mut stored = Vec::with_capacity(layers.len());
        for (position, layer) in layers.iter().enumerate() {
            let after = &features[position % features.len()];
            let weights = numbers(device, "weights", bytemuck::cast_slice(&layer.weights));
            let bends = numbers(device, "bends", bytemuck::cast_slice(&layer.bends));
            let buffers = [before, after, &weights, &bends];
            let group = bind(device, &programs.layer_buffers, &buffers);
            stored.push((programs.layer(layer), group));
            before = after;
        }
        let blocks = layers.last().map_or(1, |layer| layer.output_blocks);
        let area_stride = size_of::<NetworkArea>()
            .next_multiple_of(device.limits().min_uniform_buffer_offset_alignment as usize);
        let most_areas = layers.len() * NetworkArea::most(longest) + LAST_PASSES;
        let areas = buffer(
            device,
            "areas",
            most_areas * area_stride,
            BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        );
        Ok(Self {
            graphics: graphics.clone(),
            layers: stored,
            comparison: (
                programs.comparison(blocks),
                bind(device, &programs.colour_buffers, &[before, &losses, &source]),
            ),
            correction: (
                programs.correction(),
                bind(
                    device,
                    &programs.colour_buffers,
                    &[&losses, &corrections, &source],
                ),
            ),
            colours: programs.painting(blocks, PaintedPart::Colours),
            alpha: programs.painting(blocks, PaintedPart::Alpha),
            painting: bind(
                device,
                &programs.painting_buffers,
                &[before, &painted, &source, &corrections],
            ),
            network_reach: network.reach(),
            area: device.create_bind_group(&BindGroupDescriptor {
                label: Some("area"),
                layout: &programs.area,
                entries: &[BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::Buffer(BufferBinding {
                        buffer: &areas,
                        offset: 0,
                        size: BufferSize::new(size_of::<NetworkArea>() as BufferAddress),
                    }),
                }],
            }),
            source,
            painted,
            areas,
            area_stride,
            reach,
        })
    }

    /// Takes the pixels of a part of a picture and tells what there is to do, one step after the other, to paint what
    /// is inside it.
    pub(super) fn begin(
        &self,
        tile: PictureTile,
        pixels: &[NetworkPixel],
        part: PaintedPart,
    ) -> Vec<NetworkStep> {
        let size = tile.surrounded(self.reach);
        let layers = (0..self.layers.len()).flat_map(|layer| {
            // The pixels next to the sides of each layer have not all those they need around them.
            let areas = NetworkArea::rows(size, layer + 1);
            areas.map(move |area| (PassKind::Layer(layer), area))
        });
        let stride = row_stride(tile.size[0]);
        let last = [
            (
                PassKind::Compare,
                NetworkArea::inside(size, self.network_reach, stride),
            ),
            (
                PassKind::Correct,
                NetworkArea::inside(size, self.network_reach + CORRECTION_REACH, stride),
            ),
            (
                PassKind::Paint(part),
                NetworkArea::inside(size, self.reach, stride),
            ),
        ];
        let parts: Vec<_> = layers.chain(last).collect();
        let mut areas = vec![0; parts.len() * self.area_stride];
        for (bytes, (_, area)) in areas.chunks_exact_mut(self.area_stride).zip(&parts) {
            bytes[..size_of::<NetworkArea>()].copy_from_slice(bytemuck::bytes_of(area));
        }
        let queue = &self.graphics.queue;
        queue.write_buffer(&self.areas, 0, &areas);
        queue.write_buffer(&self.source, 0, bytemuck::cast_slice(pixels));
        let step = |(position, (pass, area)): (usize, &(PassKind, NetworkArea))| NetworkStep {
            pass: *pass,
            area: position,
            workgroups: area.workgroups(),
        };
        parts.iter().enumerate().map(step).collect()
    }

    /// Does some steps, which come after those that are already done.
    pub(super) fn advance(&self, encoder: &mut CommandEncoder, steps: &[NetworkStep]) {
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("enlargement"),
            timestamp_writes: None,
        });
        for step in steps {
            let (pipeline, buffers) = match step.pass {
                PassKind::Layer(layer) => {
                    let (pipeline, buffers) = &self.layers[layer];
                    (pipeline, buffers)
                }
                PassKind::Compare => {
                    let (pipeline, buffers) = &self.comparison;
                    (pipeline, buffers)
                }
                PassKind::Correct => {
                    let (pipeline, buffers) = &self.correction;
                    (pipeline, buffers)
                }
                PassKind::Paint(PaintedPart::Colours) => (&self.colours, &self.painting),
                PassKind::Paint(PaintedPart::Alpha) => (&self.alpha, &self.painting),
            };
            pass.set_pipeline(pipeline);
            pass.set_bind_group(BUFFERS_GROUP, buffers, &[]);
            pass.set_bind_group(AREA_GROUP, &self.area, &[(step.area * self.area_stride) as u32]);
            let [columns, rows] = step.workgroups;
            pass.dispatch_workgroups(columns, rows, 1);
        }
    }

    /// Puts what has been painted at its place on the larger picture.
    pub(super) fn deliver(&self, encoder: &mut CommandEncoder, tile: PictureTile, texture: &Texture) {
        let [x, y] = tile.larger_corner();
        let [width, height] = tile.size.map(|length| length as u32 * ENLARGEMENT);
        let painted = TexelCopyBufferInfo {
            buffer: &self.painted,
            layout: TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row_stride(tile.size[0]) * BYTES_PER_PIXEL),
                rows_per_image: None,
            },
        };
        let place = TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: Origin3d { x, y, z: 0 },
            aspect: TextureAspect::All,
        };
        let size = Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        encoder.copy_buffer_to_texture(painted, place, size);
    }
}

/// Pixels between two rows of the painted picture of a part whose width is `width` pixels.
fn row_stride(width: usize) -> u32 {
    (width as u32 * ENLARGEMENT).next_multiple_of(ROW_ALIGNMENT)
}

/// What makes the programs of the layers.
struct NetworkPrograms<'a> {
    device: &'a Device,
    module: ShaderModule,
    layer_buffers: BindGroupLayout,
    colour_buffers: BindGroupLayout,
    painting_buffers: BindGroupLayout,
    area: BindGroupLayout,
    /// Pixels the network gives for each one, on each axis.
    scale: usize,
}

impl<'a> NetworkPrograms<'a> {
    fn new(device: &'a Device, scale: usize) -> Self {
        Self {
            device,
            module: device.create_shader_module(include_wgsl!("enlarge.wgsl")),
            layer_buffers: storage_layout(device, &[true, false, true, true]),
            colour_buffers: storage_layout(device, &[true, false, true]),
            painting_buffers: storage_layout(device, &[true, false, true, true]),
            area: device.create_bind_group_layout(&BindGroupLayoutDescriptor {
                label: Some("area"),
                entries: &[layout_entry(0, BufferBindingType::Uniform)],
            }),
            scale,
        }
    }

    fn layer(&self, layer: &LayerNumbers) -> ComputePipeline {
        let constants = [
            ("INPUT_GROUPS", layer.input_groups as f64),
            ("OUTPUT_BLOCKS", layer.output_blocks as f64),
        ];
        self.pipeline("convolve", &self.layer_buffers, &constants)
    }

    fn comparison(&self, blocks: usize) -> ComputePipeline {
        let constants = [
            ("OUTPUT_BLOCKS", blocks as f64),
            ("SCALE", self.scale as f64),
            ("ENLARGEMENT", f64::from(ENLARGEMENT)),
        ];
        self.pipeline("compare", &self.colour_buffers, &constants)
    }

    fn correction(&self) -> ComputePipeline {
        let constants = [("CORRECTION_REACH", CORRECTION_REACH as f64)];
        self.pipeline("correct", &self.colour_buffers, &constants)
    }

    fn painting(&self, blocks: usize, part: PaintedPart) -> ComputePipeline {
        let constants = [
            ("OUTPUT_BLOCKS", blocks as f64),
            ("SCALE", self.scale as f64),
            ("ENLARGEMENT", f64::from(ENLARGEMENT)),
            ("PAINTS_ALPHA", f64::from(u8::from(part == PaintedPart::Alpha))),
        ];
        self.pipeline("paint", &self.painting_buffers, &constants)
    }

    fn pipeline(
        &self,
        program: &str,
        buffers: &BindGroupLayout,
        constants: &[(&str, f64)],
    ) -> ComputePipeline {
        let layout: PipelineLayout = self.device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("enlargement"),
            bind_group_layouts: &[Some(buffers), Some(&self.area)],
            ..PipelineLayoutDescriptor::default()
        });
        self.device.create_compute_pipeline(&ComputePipelineDescriptor {
            label: Some(program),
            layout: Some(&layout),
            module: &self.module,
            entry_point: Some(program),
            compilation_options: PipelineCompilationOptions {
                constants,
                ..PipelineCompilationOptions::default()
            },
            cache: None,
        })
    }
}

/// The layout of buffers that follow each other, each being only read or not.
fn storage_layout(device: &Device, are_read_only: &[bool]) -> BindGroupLayout {
    let entries = are_read_only.iter().enumerate().map(|(position, &read_only)| {
        layout_entry(position as u32, BufferBindingType::Storage { read_only })
    });
    device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some("enlargement"),
        entries: &entries.collect::<Vec<_>>(),
    })
}

fn layout_entry(binding: u32, ty: BufferBindingType) -> BindGroupLayoutEntry {
    BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::COMPUTE,
        ty: BindingType::Buffer {
            ty,
            // Each step has an area of its own.
            has_dynamic_offset: ty == BufferBindingType::Uniform,
            min_binding_size: None,
        },
        count: None,
    }
}

fn bind(device: &Device, layout: &BindGroupLayout, buffers: &[&Buffer]) -> BindGroup {
    let entries = buffers
        .iter()
        .enumerate()
        .map(|(position, buffer)| BindGroupEntry {
            binding: position as u32,
            resource: buffer.as_entire_binding(),
        });
    device.create_bind_group(&BindGroupDescriptor {
        label: Some("enlargement"),
        layout,
        entries: &entries.collect::<Vec<_>>(),
    })
}

fn buffer(device: &Device, label: &str, size: usize, usage: BufferUsages) -> Buffer {
    device.create_buffer(&BufferDescriptor {
        label: Some(label),
        size: size as BufferAddress,
        usage,
        mapped_at_creation: false,
    })
}

fn numbers(device: &Device, label: &str, contents: &[u8]) -> Buffer {
    device.create_buffer_init(&BufferInitDescriptor {
        label: Some(label),
        contents,
        usage: BufferUsages::STORAGE,
    })
}
