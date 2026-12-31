use capsule_screen::board::{PictureEcho, ScreenBoard, Veil};
use glam::{Vec3, Vec4};

use super::{LayerMoment, Reading};

/// What a screen shows after a tick.
#[derive(Debug, Clone, Default)]
pub struct ScreenMoment {
    /// Colour behind the layers.
    pub background: Vec3,
    /// The layers that are drawn, in their order.
    pub layers: Vec<LayerMoment>,
    /// The previous picture over the layers, if it is shown again.
    pub echo: Option<PictureEcho>,
    /// Ticks since the screen has been opened.
    pub tick: u64,
    /// Colour over everything.
    veil: Veil,
}

impl ScreenMoment {
    /// Reads what a screen shows, the last tick having started from another moment.
    pub fn after(before: &Self, board: &ScreenBoard, reading: Reading) -> Self {
        let layers = board.shown_layers();
        let mut layers: Vec<_> = layers
            .iter()
            .filter_map(|layer| LayerMoment::read(layer, &board.palette, reading))
            .collect();
        for layer in &mut layers {
            layer.follow(&before.layers);
        }
        Self {
            background: board.background,
            layers,
            echo: board.echo,
            tick: before.tick + 1,
            veil: board.veil,
        }
    }

    /// What covers everything between the last two ticks, if anything does.
    ///
    /// A new veil is there at once, as what it hides is.
    pub fn veil_since(&self, before: &Self, share: f32) -> Option<Vec4> {
        let last = self.veil.opacity;
        let first = if self.veil.is_new {
            last
        } else {
            before.veil.opacity
        };
        let opacity = first + (last - first) * share;
        (opacity > 0.0).then(|| self.veil.colour.extend(opacity))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moment(veil: Veil) -> ScreenMoment {
        ScreenMoment {
            veil,
            ..ScreenMoment::default()
        }
    }

    #[test]
    fn a_new_veil_hides_everything_from_the_start_of_the_tick() {
        let clear = moment(Veil::default());
        let covered = moment(Veil::fading(Vec3::ZERO, [1.0, 0.0], 8));
        assert_eq!(covered.veil_since(&clear, 0.0), Some(Vec4::W));
        let mut later = covered.clone();
        later.veil.is_new = false;
        later.veil.opacity = 0.5;
        assert_eq!(later.veil_since(&covered, 0.5), Some(Vec4::W * 0.75));
    }
}
