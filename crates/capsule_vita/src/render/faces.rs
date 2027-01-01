//! Only load speakers whose portraits are requested by this mission.
//! GL resources stay here while the mixer publishes a pair of small poses.
use super::*;
use crate::audio::waves::Face;
use capsule_content::definition::battle::{BattlePlan, WaveAct};
use screen::Pieces;

#[derive(Default)]
pub(super) struct Faces(BTreeMap<usize, (Pieces, usize)>);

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
            if self.faces.0.contains_key(&(n as usize)) {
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
            self.faces.0.insert(n as usize, (art, frames));
        }
    }
}
impl Faces {
    pub(super) fn draw(&self, faces: &[Option<Face>; 2]) {
        for (channel, face) in faces.iter().enumerate() {
            let Some(face) = face else { continue };
            let Some((art, frames)) = self.0.get(&face.speaker) else {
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
