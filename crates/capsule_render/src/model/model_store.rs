use std::sync::Arc;

use capsule_model::enlargement::EnlargingNetwork;
use capsule_model::material::Material;
use capsule_model::mesh::Mesh;
use capsule_model::model::Model;
use capsule_model::texture::TextureImage;
use wgpu::{BindGroupLayout, BindingResource, CommandBuffer};

use super::{MaterialBinder, ModelResource, SamplerSet, StoredMaterial, StoredPicture};
use crate::device::GraphicsDevice;
use crate::enlargement::{EnlargementError, PictureEnlarger};
use crate::pipeline::BindingLayouts;

const WHITE_PIXEL: [u8; 4] = [255; 4];

/// Stores models in the graphics card, from any thread.
#[derive(Debug, Clone)]
pub struct ModelStore {
    pub(super) graphics: GraphicsDevice,
    layout: BindGroupLayout,
    samplers: Arc<SamplerSet>,
    /// Picture of the layers a material does not have.
    blank: StoredPicture,
    /// What makes the pictures larger once they have been seen, if something does.
    enlarger: Option<Arc<PictureEnlarger>>,
}

impl ModelStore {
    pub(crate) fn new(graphics: &GraphicsDevice, layouts: &BindingLayouts) -> Self {
        let white = TextureImage::new(1, 1, WHITE_PIXEL.to_vec());
        Self {
            graphics: graphics.clone(),
            layout: layouts.material.clone(),
            samplers: Arc::new(SamplerSet::new(graphics)),
            blank: StoredPicture::new(graphics, &white, None),
            enlarger: None,
        }
    }

    /// The same store, where a network makes the pictures of the next models larger once they have been seen.
    ///
    /// # Errors
    /// Fails when the network cannot be used.
    pub fn enlarging(self, network: &EnlargingNetwork) -> Result<Self, EnlargementError> {
        let enlarger = PictureEnlarger::new(&self.graphics, network)?;
        Ok(Self {
            enlarger: Some(Arc::new(enlarger)),
            ..self
        })
    }

    /// The graphics card the models are in.
    #[must_use]
    pub const fn graphics(&self) -> &GraphicsDevice {
        &self.graphics
    }

    /// Waits until every picture that has been seen is as large as it can be.
    pub fn finish_pictures(&self) {
        if let Some(enlarger) = &self.enlarger {
            enlarger.finish();
        }
    }

    /// Stores a picture of a model.
    pub(super) fn store_picture(&self, image: &TextureImage) -> StoredPicture {
        StoredPicture::new(&self.graphics, image, self.enlarger.as_deref())
    }

    /// Stores a model.
    ///
    /// Its copy to the graphics card starts at once, so that the next picture does not wait for it.
    #[must_use]
    pub fn store(&self, model: &Model) -> ModelResource {
        let resource = ModelResource::new(self, model);
        self.graphics.queue.submit(std::iter::empty::<CommandBuffer>());
        resource
    }

    /// Stores other meshes for a model whose materials and images are those of one that is already stored.
    ///
    /// Those that are nothing are not drawn, the others keeping their positions.
    #[must_use]
    pub fn store_meshes<'a>(
        &self,
        meshes: impl IntoIterator<Item = Option<&'a Mesh>>,
        materials: &[Material],
        like: &ModelResource,
    ) -> ModelResource {
        ModelResource {
            materials: like.materials.clone(),
            pictures: like.pictures.clone(),
            ..ModelResource::with_meshes(&self.graphics, meshes, materials)
        }
    }

    /// Stores the materials of a model again, whose meshes are those of one that is already stored.
    ///
    /// Images that are nothing are those the model already has at the same positions.
    #[must_use]
    pub fn store_look(
        &self,
        materials: &[Material],
        images: &[Option<&TextureImage>],
        like: &ModelResource,
    ) -> ModelResource {
        let pictures = images.iter().enumerate().map(|(position, image)| match image {
            Some(image) => self.store_picture(image),
            None => like.pictures.get(position).unwrap_or(&self.blank).clone(),
        });
        let pictures: Vec<_> = pictures.collect();
        ModelResource {
            vertices: like.vertices.clone(),
            indices: like.indices.clone(),
            materials: ModelResource::bind_materials(self, materials, &pictures),
            pictures,
            draws: like.draws.clone(),
        }
    }

    /// Binds a material, whose numbers are in `uniform`, to the pictures of its model.
    pub(crate) fn bind(
        &self,
        material: &Material,
        uniform: BindingResource<'_>,
        pictures: &[StoredPicture],
    ) -> StoredMaterial {
        let binder = MaterialBinder {
            device: &self.graphics.device,
            layout: &self.layout,
            samplers: &self.samplers,
            blank: &self.blank,
        };
        binder.bind(material, uniform, pictures)
    }
}
