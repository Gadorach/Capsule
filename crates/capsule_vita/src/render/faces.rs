//! Only load speakers whose portraits are requested by this mission.
//! GL resources stay here while the mixer publishes a pair of small poses.
use super::*;
use crate::audio::waves::Face;
use crate::burst::{Portrait, Show};
use capsule_content::definition::battle::{BattlePlan, WaveAct};
use screen::Pieces;

#[derive(Default)]
pub(super) struct Faces {
    speakers: BTreeMap<usize, (Pieces, usize)>,
    portraits: BTreeMap<usize, (Texture, Batch)>,
}

impl World {
    pub fn prepare_faces(
        &mut self,
        lib: &ContentLibrary,
        plan: &BattlePlan,
        battle: &capsule_simulation::battle::Battle,
    ) {
        // Use the deployed ally, which may differ from the original plan.
        let present = battle.units().filter_map(|(_, unit)| {
            let spawn = unit.spawn();
            if !plan.commanders_speak {
                return None;
            }
            match &spawn.commander {
                Some(id) => lib.look_alike(id),
                None => spawn.mind.is_none().then_some(0),
            }
        });
        let later = plan
            .teams
            .iter()
            .flat_map(|team| team.waves.iter().flatten())
            .filter_map(|step| match &step.act {
                WaveAct::Speak {
                    commander,
                    shows_face: true,
                    ..
                } => lib.look_alike(commander),
                WaveAct::Send(unit) if plan.commanders_speak => lib.look_alike(unit.commander.as_ref()?),
                _ => None,
            });
        for n in present.chain(later).filter(|n| (0..=13).contains(n)) {
            if self.faces.speakers.contains_key(&(n as usize)) {
                continue;
            }
            let mut file = match screen::scene(lib, &format!("face{n:02x}02_mdl.arc")) {
                Ok(file) => file,
                Err(e) => {
                    checkpoint!("Missing speaker portrait {n}: {e:#}");
                    continue;
                }
            };
            let frames = file
                .pieces
                .first()
                .and_then(|p| p.animations.first())
                .map_or(1, |a| a.length as usize + 1)
                .clamp(1, 16);
            // The disc also has shadow quads behind the face. This layer
            // uses painter's order so the smallest depth comes first.
            file.model.meshes.sort_by(|a, b| {
                let z = |m: &capsule_model::mesh::Mesh| m.vertices.first().map_or(0., |v| v.position.z);
                z(a).total_cmp(&z(b))
            });
            let art = Pieces::new(file, |i| if i == 0 { frames } else { 0 });
            self.faces.speakers.insert(n as usize, (art, frames));
        }
    }

    pub fn prepare_burst(
        &mut self,
        lib: &ContentLibrary,
        plan: &BattlePlan,
        battle: &capsule_simulation::battle::Battle,
        show: &Show,
    ) {
        let present = battle
            .units()
            .filter(|(_, u)| u.spawn().team == 0)
            .filter_map(|(_, u)| show.number(u.spawn().commander.as_ref()?));
        let later = plan
            .teams
            .first()
            .into_iter()
            .flat_map(|t| t.waves.iter().flatten())
            .filter_map(|step| match &step.act {
                WaveAct::Send(u) => show.number(u.commander.as_ref()?),
                _ => None,
            });
        let settings = &show.settings;
        let [x, y, w, h] = settings.area.map(|v| v as f32);
        for number in std::iter::once(settings.player).chain(present).chain(later) {
            if self.faces.portraits.contains_key(&number) {
                continue;
            }
            let pic = &settings.pictures[number];
            let Ok(file) = lib.model::<capsule_model::scene::SceneFile>(&pic.scene) else {
                checkpoint!("Missing burst portrait {number}");
                continue;
            };
            let Some(image) = file.picture_of(pic.piece) else {
                continue;
            };
            let size = image.counted_size();
            let texture = Texture::new(image.width, image.height, &image.pixels);
            let mut batch = Batch {
                texture: texture.0,
                ..Default::default()
            };
            batch.quad(
                [0., 0., w * settings.stretch, h],
                [x / size.x, y / size.y, w / size.x, h / size.y],
                [255; 4],
            );
            self.faces.portraits.insert(number, (texture, batch));
        }
    }
}
impl Faces {
    pub(super) fn draw_burst(&self, slides: &[Option<Portrait>; 2]) {
        use capsule_model::scene::{Framing, ScreenPart};
        use capsule_screen::board::FLAT_SIZE;
        for slide in slides.iter().flatten() {
            let Some((_, batch)) = self.portraits.get(&slide.number) else {
                continue;
            };
            // The flat layer keeps its centre. Only the travel stretches
            // across the extra width of the Vita screen.
            let spread = Framing::new(ScreenPart::WHOLE, screen::ASPECT).spread.x;
            let edge = FLAT_SIZE.x * (spread - 1.) * 0.5;
            let projection = opengl::orthographic(-edge, FLAT_SIZE.x + edge, FLAT_SIZE.y, 0., -1., 1.)
                * Mat4::from_translation(Vec3::X * (slide.x * spread));
            unsafe { transform(projection.to_cols_array().as_ptr(), 0) }
            batch.draw();
        }
    }

    pub(super) fn draw(&self, faces: &[Option<Face>; 2]) {
        for (channel, face) in faces.iter().enumerate() {
            let Some(face) = face else { continue };
            let Some((art, frames)) = self.speakers.get(&face.speaker) else {
                continue;
            };
            // campaign_battle.toml: two channels, held to the right edge.
            let fov = 30f32.to_radians();
            let camera = opengl::perspective(fov, screen::ASPECT, 1., 2000.);
            let edge = (screen::ASPECT - 4. / 3.) * 620. * (fov / 2.).tan();
            let place = Affine3A::from_translation(Vec3::new(170. + edge, 49. - 80. * channel as f32, -620.))
                * Affine3A::from_scale(Vec3::new(0.7, 0.175 * face.height as f32, 1.));
            art.draw(0, face.picture.min(frames - 1), place, camera, false);
        }
    }
}
