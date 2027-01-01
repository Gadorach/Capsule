//! The two animated pieces shown before a campaign battle's Ready banner.
use crate::render::screen::{self, ASPECT, Pieces};
use anyhow::{Result, ensure};
use capsule_content::library::ContentLibrary;
use glam::{Affine3A, camera::rh::proj::opengl};

pub(super) struct Objective {
    art: Pieces,
    roots: [Vec<Affine3A>; 2],
}

impl Objective {
    pub(super) fn load(lib: &ContentLibrary, id: u32) -> Result<Self> {
        ensure!(id <= 2, "Unknown objective");
        let file = screen::scene(lib, &format!("cnd{id:03}_mdl.arc"))?;
        ensure!(file.pieces.len() >= 2, "Missing objective art");
        let roots = std::array::from_fn(|i| {
            let part = &file.pieces[i];
            (0..=62)
                .map(|t| {
                    let pose = part.pose(&capsule_model::scene::PieceMoment {
                        animation: part.animations.first().map(|a| (a, t as f32)),
                        ..Default::default()
                    });
                    pose.joints.first().copied().unwrap_or_default()
                })
                .collect()
        });
        let art = Pieces::new(file, |i| if i < 2 { 63 } else { 0 });
        Ok(Self { art, roots })
    }

    pub(super) fn draw(&self, tick: u32) {
        let t = (tick.min(29) + tick.saturating_sub(87)) as usize;
        let camera = opengl::perspective(30f32.to_radians(), ASPECT, 10., 2000.);
        for (i, roots) in self.roots.iter().enumerate() {
            self.art.draw(i, t, roots[t], camera, false);
        }
    }
}
