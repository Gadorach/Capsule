use std::collections::BTreeMap;

use capsule_content::definition::LightFade;
use capsule_content::definition::common::DefinitionId;
use capsule_model::light::SceneLight;
use capsule_render::scene::Lighting;
use capsule_simulation::battle::BattleEvent;
use glam::Vec3;

/// The lights of a battle, which may change for a while.
#[derive(Debug)]
pub(super) struct BattleLights {
    /// The lights of the stage.
    stage: Vec<SceneLight>,
    fades: BTreeMap<DefinitionId, LightFade>,
    current: Option<RunningFade>,
}

/// A change of the lights under way.
#[derive(Debug, Clone)]
struct RunningFade {
    fade: LightFade,
    /// Colours of the lights when it started.
    from: Vec<Vec3>,
    ticks: u32,
}

impl BattleLights {
    pub(super) const fn new(stage: Vec<SceneLight>, fades: BTreeMap<DefinitionId, LightFade>) -> Self {
        Self {
            stage,
            fades,
            current: None,
        }
    }

    /// Goes on with the change under way, or starts the one the battle asks for.
    pub(super) fn advance(&mut self, events: &[BattleEvent]) {
        if let Some(running) = &mut self.current {
            running.ticks += 1;
        }
        self.current.take_if(|running| running.is_over());
        for event in events {
            let BattleEvent::LightsFaded { fade } = event else {
                continue;
            };
            let Some(fade) = self.fades.get(fade).cloned() else {
                continue;
            };
            self.current = Some(RunningFade {
                fade,
                from: self.colours(1.0),
                ticks: 0,
            });
        }
    }

    /// The lights between the last two ticks, `share` going from 0 to 1.
    pub(super) fn lighting(&self, share: f32) -> Lighting {
        let mut lights = self.stage.clone();
        for (light, colour) in lights.iter_mut().zip(self.colours(share)) {
            light.colour = colour;
        }
        Lighting::new(&lights)
    }

    /// Colour of each light between the last two ticks.
    fn colours(&self, share: f32) -> Vec<Vec3> {
        let stage: Vec<_> = self.stage.iter().map(|light| light.colour).collect();
        match &self.current {
            Some(running) => running.colours(&stage, share),
            None => stage,
        }
    }
}

impl RunningFade {
    const fn is_over(&self) -> bool {
        let LightFade {
            change_ticks,
            hold_ticks,
            return_ticks,
            ..
        } = self.fade;
        self.ticks > change_ticks + hold_ticks + return_ticks
    }

    /// Colour of each light between the last two ticks, the lights the change says nothing of staying as they are.
    fn colours(&self, stage: &[Vec3], share: f32) -> Vec<Vec3> {
        let ticks = (self.ticks as f32 - 1.0 + share).max(0.0);
        let changed = progress(ticks, self.fade.change_ticks);
        let since_hold = ticks - (self.fade.change_ticks + self.fade.hold_ticks) as f32;
        let returned = progress(since_hold.max(0.0), self.fade.return_ticks);
        let lights = stage.iter().zip(&self.from).enumerate();
        lights
            .map(|(number, (stage, from))| {
                let changed_to = self
                    .fade
                    .colours
                    .get(number)
                    .map_or(*stage, |colour| (*colour).into());
                from.lerp(changed_to, changed).lerp(*stage, returned)
            })
            .collect()
    }
}

/// How much of some ticks has gone, from 0 to 1.
fn progress(ticks: f32, total: u32) -> f32 {
    if total == 0 {
        1.0
    } else {
        (ticks / total as f32).min(1.0)
    }
}

#[cfg(test)]
mod tests {
    use capsule_model::light::LightKind;

    use super::*;

    fn lights() -> BattleLights {
        let white = SceneLight {
            colour: Vec3::ONE,
            kind: LightKind::Ambient,
            has_specular: false,
        };
        let fade = LightFade {
            change_ticks: 4,
            hold_ticks: 3,
            return_ticks: 2,
            colours: vec![[0.0; 3]],
        };
        let id = "dark".parse().expect("a valid identifier");
        BattleLights::new(vec![white, white], BTreeMap::from([(id, fade)]))
    }

    fn darken() -> [BattleEvent; 1] {
        [BattleEvent::LightsFaded {
            fade: "dark".parse().expect("a valid identifier"),
        }]
    }

    /// Red of a light at each of the next ticks.
    fn reds(lights: &mut BattleLights, light: usize, ticks: usize) -> Vec<f32> {
        let mut next = || {
            lights.advance(&[]);
            lights.colours(1.0)[light].x
        };
        (0..ticks).map(|_| next()).collect()
    }

    #[test]
    fn the_lights_change_then_come_back() {
        let mut lights = lights();
        lights.advance(&darken());
        let expected = [0.75, 0.5, 0.25, 0.0, 0.0, 0.0, 0.0, 0.5, 1.0, 1.0];
        assert_eq!(reds(&mut lights, 0, expected.len()), expected);
        assert!(lights.current.is_none());
    }

    #[test]
    fn a_light_without_a_colour_stays_as_it_is() {
        let mut lights = lights();
        lights.advance(&darken());
        assert_eq!(reds(&mut lights, 1, 5), [1.0; 5]);
    }

    #[test]
    fn a_change_starts_from_what_the_lights_are_then() {
        let mut lights = lights();
        lights.advance(&darken());
        assert_eq!(reds(&mut lights, 0, 2), [0.75, 0.5]);
        lights.advance(&darken());
        assert_eq!(lights.colours(1.0)[0].x, 0.25);
        assert_eq!(reds(&mut lights, 0, 1), [0.1875]);
    }
}
