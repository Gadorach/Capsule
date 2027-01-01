//! The multiplayer addition is distributed with the executable, so an
//! existing retail-only content cache can still open the Online choice.
use super::*;
use capsule_content::definition::{
    FontSource, LetteringDefinition,
    contents::{ScreenContents, ShownThing},
};
use capsule_model::{
    font::Lettering,
    scene::{PictureAnchor, SceneFile},
    source::{Decode, SourceFile},
};

#[derive(Deserialize)]
struct Extension {
    contents: ScreenContents,
}

pub(super) struct Globe {
    pub centre: Vec3,
    parts: [Pieces; 3],
    targets: [Vec<[Vec3; 3]>; 3],
    scales: [Affine3A; 3],
    tilt: Affine3A,
    turn: [f32; 2],
    near: f32,
    colour: [f32; 4],
}

impl Globe {
    pub fn prepare() -> Result<Self> {
        let extension: Extension = toml::from_str(include_str!(
            "../../../../../content/multiplayer/content/screens/title.toml"
        ))?;
        let pieces = extension.contents.pieces;
        let choice = &extension.contents.choices["online"];
        let ball = &pieces[&choice.piece];
        let ring = &pieces[choice.ring.as_ref().context("Online ring")?];
        let label = &pieces[choice.label.as_ref().context("Online label")?];
        let ShownThing::Ring(sign) = &ring.shows else {
            anyhow::bail!("Expected a ring around the globe");
        };
        let ShownThing::Text { words, .. } = &label.shows else {
            anyhow::bail!("Expected a globe caption");
        };
        // online_sign inherits menus, which inherits titles. Use the same
        // bundled font as desktop when no system fonts are installed.
        let mut style = toml::Table::new();
        for source in [
            include_str!("../../../../../content/definitions/letterings/titles.toml"),
            include_str!("../../../../../content/definitions/letterings/menus.toml"),
            include_str!("../../../../../content/multiplayer/content/letterings/online_sign.toml"),
        ] {
            style.extend(toml::from_str::<toml::Table>(source)?);
        }
        style.remove("based_on");
        let style: LetteringDefinition = toml::Value::Table(style).try_into()?;
        let font = style
            .fonts
            .iter()
            .find(|f| matches!(f.source, FontSource::File(_)))
            .context("Missing bundled menu font")?;
        let letters = Lettering::new(
            include_bytes!("../../../../../content/assets/boogaloo.ttf").to_vec(),
            0,
            style.style(font),
        )?;
        let scenes = [
            SceneFile::decode(&SourceFile::alone(include_bytes!(
                "../../../../../content/multiplayer/assets/globe.glb"
            )))?,
            SceneFile::ring(
                letters.draw(sign.words.in_languages(["en"]).context("Ring text")?),
                style.density,
                sign.shape(),
            ),
            SceneFile::from_picture(
                letters.draw(words.in_languages(["en"]).context("Globe text")?),
                style.density,
                PictureAnchor::Middle,
            ),
        ];
        let targets = scenes.each_ref().map(|scene| {
            scene
                .model
                .meshes
                .iter()
                .flat_map(|m| {
                    m.indices
                        .chunks_exact(3)
                        .map(|t| [t[0], t[1], t[2]].map(|i| m.vertices[i as usize].position))
                })
                .collect()
        });
        let [r, g, b] = label.colour;
        Ok(Self {
            centre: ball.place.context("Missing globe position")?.into(),
            tilt: Affine3A::from_rotation_z(ball.turn.unwrap_or_default()[2].to_radians()),
            scales: [ball, ring, label].map(|p| Affine3A::from_scale(p.size.unwrap_or([1.; 3]).into())),
            parts: scenes.map(|s| Pieces::prepare(s, |_| 1)),
            turn: [choice.turn, choice.ring_turn],
            near: choice.label_near.unwrap_or_default(),
            colour: [r, g, b, label.opacity],
            targets,
        })
    }
    pub fn upload(&mut self) {
        for part in &mut self.parts {
            part.upload();
        }
    }
    fn place(&self, part: usize, tick: u32, eye: Vec3) -> Affine3A {
        if part == 2 {
            let front = (eye - self.centre).normalize();
            let right = Vec3::Y.cross(front).normalize();
            return Affine3A::from_mat3_translation(
                glam::Mat3::from_cols(right, front.cross(right), front),
                self.centre + self.near * front,
            ) * self.scales[part];
        }
        let turn = (self.turn[part] * (tick % 5760) as f32).to_radians();
        Affine3A::from_translation(self.centre)
            * if part == 0 { self.tilt } else { Affine3A::IDENTITY }
            * Affine3A::from_rotation_y(turn)
            * self.scales[part]
    }
    pub fn distance(&self, point: Vec2, tick: u32, camera: Mat4, eye: Vec3, selected: bool) -> f32 {
        let mut best = f32::INFINITY;
        for part in [0, if selected { 2 } else { 1 }] {
            let matrix = camera * Mat4::from(self.place(part, tick, eye));
            for triangle in &self.targets[part] {
                best = best.min(distance_squared(point, triangle.map(|v| pixel(matrix, v))));
                if best == 0. {
                    return best;
                }
            }
        }
        best
    }
    pub fn draw(&self, part: usize, tick: u32, camera: Mat4, eye: Vec3) {
        let place = self.place(part, tick, eye);
        if part == 2 {
            self.parts[part].paint(0, 0, place, camera, false, self.colour);
        } else {
            self.parts[part].draw(0, 0, place, camera, true);
        }
    }
}
