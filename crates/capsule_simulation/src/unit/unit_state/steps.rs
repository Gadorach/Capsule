use capsule_content::definition::audio::{BattleSoundRules, SoundName};
use capsule_content::definition::borg::BorgDefinition;
use capsule_content::definition::borg::sounds::SoundCue;

use super::UnitState;
use crate::unit::{CameraRequest, ShotOrder, UnitSound};

impl UnitState {
    /// Adds what its steps shoot and show.
    pub(crate) fn follow_steps(&mut self) {
        let shown = self.layers_mut().flat_map(|layer| {
            let once = std::mem::take(&mut layer.step_sights).into_iter();
            once.chain(layer.sequence.sights.iter().cloned())
        });
        let shown: Vec<_> = shown.map(|effect| effect.as_str().into()).collect();
        self.effects.extend(shown);
        let fired = self
            .layers_mut()
            .flat_map(|layer| std::mem::take(&mut layer.step_shots));
        let fired: Vec<_> = fired.map(|name| ShotOrder::now(name.into())).collect();
        self.shots.extend(fired);
    }

    /// Adds what its clips, its steps and its jets are heard doing.
    pub(crate) fn hear_layers(&mut self, borg: &BorgDefinition, rules: &BattleSoundRules) {
        let has_upper = self.upper.is_some();
        let size = self.size;
        let cues = self.layers_mut().enumerate().flat_map(|(index, layer)| {
            let is_body = index == 0;
            let cues = std::mem::take(&mut layer.cues).into_iter();
            // The legs go on alone while the upper body has an action of its own.
            cues.filter(move |cue| !has_upper || cue.is_of_legs == is_body)
        });
        let sounds: Vec<_> = cues
            .map(|cue| UnitSound::Played {
                is_near: cue.is_near,
                sound: sound_of_size(cue, size, rules),
            })
            .collect();
        self.sounds.extend(sounds);
        let step_sounds = self
            .layers_mut()
            .flat_map(|layer| std::mem::take(&mut layer.step_sounds));
        let step_sounds: Vec<_> = step_sounds.collect();
        self.sounds.extend(step_sounds);
        self.has_trodden = std::mem::take(&mut self.body.treads);
        if self.has_trodden
            && let Some(sound) = borg.sounds.tread.clone()
        {
            self.sounds.push(UnitSound::Played {
                sound,
                is_near: borg.sounds.tread_is_near,
            });
        }
        self.hear_jets(borg, rules);
    }

    /// Asks the camera for what the steps of its sequences want shown, unless its action has asked for something.
    pub(crate) fn show_layers(&mut self) {
        let mut cue = None;
        for layer in self.layers_mut() {
            cue = cue.or(layer.camera.take());
        }
        self.camera = self
            .camera
            .take()
            .or(cue.map(|cue| CameraRequest::Shots { cue, restarts: false }));
    }

    /// Adds the sound of its jets if one of them burns.
    pub(crate) fn hear_jets(&mut self, borg: &BorgDefinition, rules: &BattleSoundRules) {
        if let Some(sound) = &rules.jets
            && borg.jets.iter().any(|jet| self.body.jets.contains(&jet.number))
        {
            self.sounds.push(UnitSound::Held(sound.into()));
        }
    }
}

/// The sound of a clip for a unit of some size.
fn sound_of_size(cue: SoundCue, size: f32, rules: &BattleSoundRules) -> SoundName {
    rules.for_size(size, cue.sound, cue.small, cue.large)
}
