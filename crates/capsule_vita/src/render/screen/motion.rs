//! Long disc scenes keep one pose and one set of surfaces per visible
//! piece. Pre-baking all 840 frames would exceed the Vita's heap.
use super::*;
use capsule_model::scene::{PieceMoment, PiecePose};

pub struct Motion {
    file: SceneFile,
    meshes: Vec<Vec<usize>>,
    images: Vec<Texture>,
    poses: Vec<PiecePose>,
    batches: Vec<(Mat4, effects::Surface)>,
    facing: glam::Mat3A,
}
impl Motion {
    pub fn new(mut file: SceneFile) -> Self {
        let mut meshes = vec![Vec::new(); file.pieces.len()];
        for (i, m) in file.model.meshes.iter().enumerate() {
            if let Some(list) = meshes.get_mut(m.part) {
                list.push(i);
            }
        }
        let images = file
            .model
            .textures
            .iter_mut()
            .map(|t| {
                let image = Texture::new(t.width, t.height, &t.pixels);
                t.pixels = vec![];
                image
            })
            .collect();
        Self {
            file,
            images,
            meshes,
            poses: vec![],
            batches: vec![],
            facing: glam::Mat3A::IDENTITY,
        }
    }
    pub fn sample(&mut self, t: f32) -> Result<(Mat4, f32)> {
        let moment = self
            .file
            .camera
            .as_ref()
            .context("Missing scene camera")?
            .moment(0, t);
        let view = Mat4::from_rotation_z(moment.roll) * view::look_at_mat4(moment.eye, moment.focus, Vec3::Y);
        let lens = opengl::perspective(
            moment.field_of_view.to_radians(),
            ASPECT,
            moment.near.max(4.),
            moment.far,
        );
        let camera = lens * view;
        self.facing = Affine3A::from_mat4(view).matrix3.transpose();
        self.poses.clear();
        self.batches.clear();
        for (i, piece) in self.file.pieces.iter().enumerate() {
            let mut pose = piece.pose(&PieceMoment {
                animation: piece.animations.first().map(|a| (a, t)),
                ..Default::default()
            });
            piece.face_camera(&mut pose, &Affine3A::from_mat4(view));
            if !self.meshes[i].is_empty() && pose.visible.iter().any(|&shown| shown) {
                let draw = effects::bake_pose(
                    &self.file,
                    &self.meshes,
                    |l| self.images.get(l.texture).map_or(0, |tex| tex.0),
                    Some(i),
                    [t; 3],
                    Some(&pose),
                );
                let matrix = camera * Mat4::from(pose.joints[0]);
                self.batches
                    .extend(draw.surfaces.into_iter().map(|s| (matrix, s)));
            }
            self.poses.push(pose);
        }
        Ok((camera, moment.field_of_view))
    }
    pub fn joint(&self, piece: usize, joint: usize) -> Option<Affine3A> {
        let pose = self.poses.get(piece)?;
        if !pose.visible.first().copied().unwrap_or(false) {
            return None;
        }
        pose.joints.get(joint).copied()
    }
    pub fn billboard(&self, place: Affine3A) -> Affine3A {
        Affine3A {
            matrix3: self.facing,
            translation: place.translation,
        }
    }
    /// A second copy of a hidden effect follows the head of the upgraded
    /// leader. Its own animation still drives all of its child joints.
    pub fn attach(&mut self, piece: usize, place: Affine3A, camera: Mat4, t: f32) {
        let mut pose = self.poses[piece].clone();
        pose.visible.fill(true);
        let draw = effects::bake_pose(
            &self.file,
            &self.meshes,
            |l| self.images.get(l.texture).map_or(0, |tex| tex.0),
            Some(piece),
            [t; 3],
            Some(&pose),
        );
        self.batches
            .extend(draw.surfaces.into_iter().map(|s| (camera * Mat4::from(place), s)));
    }
    pub fn draw(&self, transparent: bool) {
        for (camera, surface) in &self.batches {
            if (surface.pass != 0 || !surface.writes_depth) != transparent {
                continue;
            }
            unsafe {
                transform(camera.to_cols_array().as_ptr(), 1);
                effect_pass(surface.pass.into());
                scene_pass(culling(surface.culling), i32::from(surface.writes_depth));
                super::super::triangles(
                    surface.texture,
                    surface.vertices.as_ptr(),
                    surface.indices.as_ptr(),
                    surface.indices.len() as i32,
                );
            }
        }
        unsafe {
            effect_pass(-1);
            scene_pass(-1, 1);
        }
    }
}
