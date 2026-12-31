use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use capsule_model::material::{Dye, Dyeable};
use capsule_model::model::Repaintable;
use capsule_model::source::Decode;
use serde::de::DeserializeOwned;
use tracing::{debug, info};

use super::{ContentLayers, ContentPaths, LibraryError, ModelError, UnknownDye};
use crate::asset::{AssetEdit, AssetError, AssetReference, AssetSource};
use crate::definition::action::ActionDefinition;
use crate::definition::audio::{RecordingDefinition, SoundDefinition, SoundtrackDefinition, VoiceDefinition};
use crate::definition::behaviour::BehaviourDefinition;
use crate::definition::borg::attack::AttackPlan;
use crate::definition::borg::combat::ProjectileDefinition;
use crate::definition::borg::{BorgDefinition, StrayLevels};
use crate::definition::campaign::{CommanderDefinition, EventDefinition, MissionDefinition};
use crate::definition::common::{DefinitionId, ListPosition};
use crate::definition::effect::EffectDefinition;
use crate::definition::form::FormDefinition;
use crate::definition::obstacle::ObstacleDefinition;
use crate::definition::{
    AdditionDefinition, AffinityDefinition, ArrivalDefinition, CameraDefinition, CameraShots, DefinitionKind,
    DyeDefinition, FilmDefinition, GlowDefinition, GroupDefinition, LetteringDefinition, LightFade,
    MindDefinition, PaletteDefinition, PictureDefinition, PortraitDefinition, PresenceDefinition,
    RepaintDefinition, RetouchDefinition, RoutineDefinition, RulesDefinition, ScreenDefinition,
    ScriptDefinition, ServiceDefinition, StageDefinition, TableDefinition, TextDefinition,
};
use crate::layer::{DefinitionKey, Layer, LayerStack, typed_table};
use crate::modification::{CarriedReach, ModificationSet};
use crate::place::FieldPlace;

const SHIPPED_LAYER: &str = "game";

/// Everything the game knows.
#[derive(Debug)]
pub struct ContentLibrary {
    /// Files of the disc and of the mods.
    pub assets: AssetSource,
    /// Mods, those that are off having nothing in the library.
    pub modifications: ModificationSet,
    /// The picture of the game.
    pub picture: PictureDefinition,
    /// Languages the player reads, the preferred one coming first and the one of the pictures of the disc coming last.
    pub languages: Vec<String>,
    /// Share of its usual width that a letter of a text takes.
    pub letter_width: f32,
    /// Definitions as tables.
    pub tables: LayerStack,
    /// Definitions that only the mods in memory have, with what the mod of each one can change.
    pub carried: BTreeMap<DefinitionKey, CarriedReach>,
    /// Where all this comes from.
    pub paths: ContentPaths,
    /// Robots.
    pub borgs: BTreeMap<DefinitionId, BorgDefinition>,
    /// What the robots have at the levels that no battle gives them.
    pub stray_levels: BTreeMap<DefinitionId, StrayLevels>,
    /// Places to fight in.
    pub stages: BTreeMap<DefinitionId, StageDefinition>,
    /// Weaknesses and resistances.
    pub affinities: BTreeMap<DefinitionId, AffinityDefinition>,
    /// What units do.
    pub actions: BTreeMap<DefinitionId, ActionDefinition>,
    /// Rules of battles.
    pub rules: BTreeMap<DefinitionId, RulesDefinition>,
    /// Ways to follow a unit.
    pub cameras: BTreeMap<DefinitionId, CameraDefinition>,
    /// Ways to show for a moment what a unit does.
    pub camera_shots: BTreeMap<DefinitionId, CameraShots>,
    /// Ways the lights of a battle change for a while.
    pub light_fades: BTreeMap<DefinitionId, LightFade>,
    /// Colours added to the units for a moment.
    pub glows: BTreeMap<DefinitionId, GlowDefinition>,
    /// Colours of the models that become others.
    pub dyes: BTreeMap<DefinitionId, DyeDefinition>,
    /// Pictures of the files that others take the place of.
    pub repaints: BTreeMap<DefinitionId, RepaintDefinition>,
    /// Pictures of the borgs that take the place of their icons.
    pub portraits: BTreeMap<DefinitionId, PortraitDefinition>,
    /// Pieces that the screens show otherwise than their scripts tell.
    pub retouches: BTreeMap<DefinitionId, RetouchDefinition>,
    /// How names are written when the game has no picture of them.
    pub letterings: BTreeMap<DefinitionId, LetteringDefinition>,
    /// Ways the machine plays a unit.
    pub minds: BTreeMap<DefinitionId, MindDefinition>,
    /// What projectiles do besides flying.
    pub behaviours: BTreeMap<DefinitionId, BehaviourDefinition>,
    /// What borgs do besides their actions.
    pub routines: BTreeMap<DefinitionId, RoutineDefinition>,
    /// What is only seen, for a moment.
    pub effects: BTreeMap<DefinitionId, EffectDefinition>,
    /// Texts of the interface.
    pub texts: BTreeMap<DefinitionId, TextDefinition>,
    /// Screens.
    pub screens: BTreeMap<DefinitionId, ScreenDefinition>,
    /// Functions several screens share.
    pub scripts: BTreeMap<DefinitionId, ScriptDefinition>,
    /// Battles of the campaign.
    pub missions: BTreeMap<DefinitionId, MissionDefinition>,
    /// Scenes of the campaign that need no battle.
    pub events: BTreeMap<DefinitionId, EventDefinition>,
    /// Those who lead borgs.
    pub commanders: BTreeMap<DefinitionId, CommanderDefinition>,
    /// Borgs one of which is drawn.
    pub groups: BTreeMap<DefinitionId, GroupDefinition>,
    /// Colours of the letters.
    pub palettes: BTreeMap<DefinitionId, PaletteDefinition>,
    /// Values only the scripts understand.
    pub free_tables: BTreeMap<DefinitionId, TableDefinition>,
    /// Pieces of music.
    pub musics: BTreeMap<DefinitionId, RecordingDefinition>,
    /// Pieces of music that the screens play instead of those their scripts ask for.
    pub soundtracks: BTreeMap<DefinitionId, SoundtrackDefinition>,
    /// Recorded pieces that play once over the music.
    pub jingles: BTreeMap<DefinitionId, RecordingDefinition>,
    /// Voices of those who speak.
    pub voices: BTreeMap<DefinitionId, VoiceDefinition>,
    /// Short sounds.
    pub sounds: BTreeMap<DefinitionId, SoundDefinition>,
    /// Films.
    pub films: BTreeMap<DefinitionId, FilmDefinition>,
    /// What the game has in itself without letting the player reach it, on or off as the player has chosen.
    pub additions: BTreeMap<DefinitionId, AdditionDefinition>,
    /// What stands on the stages and can be broken.
    pub obstacles: BTreeMap<DefinitionId, ObstacleDefinition>,
    /// What others see of the game while it runs, the first one being told.
    pub presences: BTreeMap<DefinitionId, PresenceDefinition>,
    /// Where the players of several computers find each other.
    pub services: BTreeMap<DefinitionId, ServiceDefinition>,
    /// How the editor shows the other definitions.
    pub forms: BTreeMap<DefinitionId, FormDefinition>,
}

impl ContentLibrary {
    /// Loads the content of the game, the disc and the mods.
    ///
    /// # Errors
    /// Fails when a file is missing, unreadable or not valid.
    pub fn load(paths: &ContentPaths) -> Result<Self, LibraryError> {
        Self::assemble(ContentLayers::read(paths)?, paths)
    }

    /// Merges the layers of the content, and checks what they make.
    ///
    /// # Errors
    /// Fails when a definition is not valid.
    pub fn assemble(layers: ContentLayers, paths: &ContentPaths) -> Result<Self, LibraryError> {
        let mut tables = layers.stack();
        let ContentLayers {
            assets,
            modifications,
            layers,
            carried,
            language,
            letter_width,
            ..
        } = layers;
        for layer in layers {
            tables.push(layer)?;
        }
        tables.push(paths.choices.layer(&tables))?;
        debug!(definitions = tables.definitions().len(), "content merged");

        let mut library = Self {
            borgs: typed(&mut tables, DefinitionKind::Borg)?,
            stray_levels: typed(&mut tables, DefinitionKind::StrayLevels)?,
            stages: typed(&mut tables, DefinitionKind::Stage)?,
            affinities: typed(&mut tables, DefinitionKind::Affinity)?,
            actions: typed(&mut tables, DefinitionKind::Action)?,
            rules: typed(&mut tables, DefinitionKind::Rules)?,
            cameras: typed(&mut tables, DefinitionKind::Camera)?,
            camera_shots: typed(&mut tables, DefinitionKind::CameraShots)?,
            light_fades: typed(&mut tables, DefinitionKind::LightFade)?,
            glows: typed(&mut tables, DefinitionKind::Glow)?,
            dyes: typed(&mut tables, DefinitionKind::Dye)?,
            repaints: typed(&mut tables, DefinitionKind::Repaint)?,
            portraits: typed(&mut tables, DefinitionKind::Portrait)?,
            retouches: typed(&mut tables, DefinitionKind::Retouch)?,
            letterings: typed(&mut tables, DefinitionKind::Lettering)?,
            minds: typed(&mut tables, DefinitionKind::Mind)?,
            behaviours: typed(&mut tables, DefinitionKind::Behaviour)?,
            routines: typed(&mut tables, DefinitionKind::Routine)?,
            effects: typed(&mut tables, DefinitionKind::Effect)?,
            texts: typed(&mut tables, DefinitionKind::Text)?,
            screens: typed(&mut tables, DefinitionKind::Screen)?,
            scripts: typed(&mut tables, DefinitionKind::Script)?,
            missions: typed(&mut tables, DefinitionKind::Mission)?,
            events: typed(&mut tables, DefinitionKind::Event)?,
            commanders: typed(&mut tables, DefinitionKind::Commander)?,
            groups: typed(&mut tables, DefinitionKind::Group)?,
            palettes: typed(&mut tables, DefinitionKind::Palette)?,
            free_tables: typed(&mut tables, DefinitionKind::Table)?,
            musics: typed(&mut tables, DefinitionKind::Music)?,
            soundtracks: typed(&mut tables, DefinitionKind::Soundtrack)?,
            jingles: typed(&mut tables, DefinitionKind::Jingle)?,
            voices: typed(&mut tables, DefinitionKind::Voice)?,
            sounds: typed(&mut tables, DefinitionKind::Sound)?,
            films: typed(&mut tables, DefinitionKind::Film)?,
            additions: typed(&mut tables, DefinitionKind::Addition)?,
            picture: picture(&mut tables)?,
            obstacles: typed(&mut tables, DefinitionKind::Obstacle)?,
            presences: typed(&mut tables, DefinitionKind::Presence)?,
            services: typed(&mut tables, DefinitionKind::Service)?,
            forms: typed(&mut tables, DefinitionKind::Form)?,
            assets,
            modifications,
            languages: paths.languages.iter().cloned().chain(language).collect(),
            letter_width,
            tables,
            carried,
            paths: paths.clone(),
        };
        library.take_carried_numbers();
        library.check_references()?;
        if paths.shared.is_some() {
            // Each disc has something else after its lists.
            library.stray_levels.clear();
        }
        Ok(library)
    }

    /// Reads what a file holds, in the pictures and the colours it is shown with.
    ///
    /// # Errors
    /// Fails when the file or what changes it cannot be used.
    pub fn model<T: Decode + Repaintable + Dyeable>(&self, asset: &AssetReference) -> Result<T, ModelError> {
        self.model_edited(asset, &self.assets.edits(asset)?)
    }

    /// Reads what a file holds, in the pictures and the colours it is shown with, and with some changes of its model.
    ///
    /// # Errors
    /// Fails when the file or what changes it cannot be used.
    pub fn model_edited<T: Decode + Repaintable + Dyeable>(
        &self,
        asset: &AssetReference,
        edits: &[AssetEdit],
    ) -> Result<T, ModelError> {
        let mut content: T = self.assets.decode_edited(asset, edits)?;
        for repaint in self
            .repaints
            .values()
            .filter(|repaint| repaint.scene.is_file_of(asset))
        {
            // A picture that the player has put there stays.
            for (position, name) in repaint
                .pictures
                .iter()
                .filter(|(position, _)| !gives_picture(edits, position.0))
            {
                let picture = self.assets.decode(&AssetReference::whole(name.clone()))?;
                if !content.repaint(position.0, picture) {
                    return Err(ModelError::MissingPicture {
                        asset: Box::new(asset.clone()),
                        position: position.0,
                    });
                }
            }
        }
        let dyes = self.dyes_of(asset)?;
        if !dyes.is_empty() {
            content.dye(&dyes);
        }
        Ok(content)
    }

    /// Whether a picture of a file, by its position there, is the one of the disc, which no mod has replaced.
    ///
    /// # Errors
    /// Fails when the changes of a mod cannot be read.
    pub fn is_picture_of_disc(&self, asset: &AssetReference, position: usize) -> Result<bool, AssetError> {
        let mut repaints = self.repaints.values();
        let is_repainted = repaints.any(|repaint| {
            repaint.scene.is_file_of(asset) && repaint.pictures.contains_key(&ListPosition(position))
        });
        Ok(!is_repainted
            && self.assets.is_only_on_disc(&asset.file)
            && !gives_picture(&self.assets.edits(asset)?, position))
    }

    /// The changes of colours that the reference to a file asks for.
    ///
    /// # Errors
    /// Fails when it names some that do not exist.
    pub fn dyes_of(&self, asset: &AssetReference) -> Result<Vec<Dye>, UnknownDye> {
        let Some(id) = &asset.dye else {
            return Ok(Vec::new());
        };
        let definition = self.dyes.get(id).ok_or_else(|| UnknownDye {
            file: asset.file.clone(),
            dye: id.clone(),
        })?;
        Ok(definition.changes.iter().map(Dye::from).collect())
    }

    /// Whether only a mod in memory has a definition.
    #[must_use]
    pub fn is_carried(&self, kind: DefinitionKind, id: &DefinitionId) -> bool {
        self.carried_reach(kind, id).is_some()
    }

    /// The borgs of the mods in memory that only add something, but for what they turn into.
    ///
    /// The others are there to be won like those of the disc.
    pub fn added_borgs(&self) -> impl Iterator<Item = &DefinitionId> {
        let borgs = self.own_borgs().map(|(id, _)| id);
        borgs.filter(|id| self.carried_reach(DefinitionKind::Borg, id) == Some(CarriedReach::Additions))
    }

    fn carried_reach(&self, kind: DefinitionKind, id: &DefinitionId) -> Option<CarriedReach> {
        // Nothing is searched for in most games.
        if self.carried.is_empty() {
            return None;
        }
        self.carried.get(&DefinitionKey { kind, id: id.clone() }).copied()
    }

    /// The borgs that are not what another one turns into.
    pub fn own_borgs(&self) -> impl Iterator<Item = (&DefinitionId, &BorgDefinition)> {
        self.borgs.iter().filter(|(_, borg)| borg.form_of.is_none())
    }

    /// Number of the commander of the disc whose pictures and voice stand for those that a commander does not have.
    #[must_use]
    pub fn look_alike(&self, commander: &DefinitionId) -> Option<i64> {
        look_alike(&self.commanders, commander)
    }

    /// Whether each addition is on, by name.
    #[must_use]
    pub fn additions_on(&self) -> BTreeMap<&str, bool> {
        let additions = self.additions.iter();
        additions
            .map(|(id, addition)| (id.as_str(), addition.is_on))
            .collect()
    }

    /// A borg and everything it turns into or turns the others into, one step after another.
    #[must_use]
    pub fn with_forms<'a>(&'a self, id: &'a DefinitionId) -> BTreeMap<&'a DefinitionId, &'a BorgDefinition> {
        let mut forms = BTreeMap::new();
        let mut waiting = vec![id];
        while let Some(id) = waiting.pop() {
            if let Some((id, borg)) = self.borgs.get_key_value(id)
                && forms.insert(id, borg).is_none()
            {
                waiting.extend(borg.forms.values());
                waiting.extend(self.given_forms(borg));
                waiting.extend(
                    borg.fusion
                        .iter()
                        .flat_map(|fusion| fusion.with.values())
                        .flat_map(|result| [&result.into, &result.rider]),
                );
            }
        }
        forms
    }

    /// The borgs that the strikes of a borg can turn a unit into.
    fn given_forms(&self, borg: &BorgDefinition) -> impl Iterator<Item = &DefinitionId> {
        let strikes = borg.strikes.values();
        let given: BTreeSet<&String> = strikes
            .flat_map(|strike| strike.gives.keys().chain(strike.earns.keys()))
            .collect();
        let conditions = self.rules.values().flat_map(|rules| &rules.conditions);
        conditions
            .filter(move |(name, _)| given.contains(name))
            .flat_map(|(_, condition)| &condition.forms)
    }

    /// Reads the texts of the interface shipped with the game, which are there without any disc.
    ///
    /// # Errors
    /// Fails when a file is missing, unreadable or not valid.
    pub fn shipped_texts(content: &Path) -> Result<BTreeMap<DefinitionId, TextDefinition>, LibraryError> {
        Self::shipped(content, DefinitionKind::Text)
    }

    /// Reads how names are written as the game is shipped, which is there without any disc.
    ///
    /// # Errors
    /// Fails when a file is missing, unreadable or not valid.
    pub fn shipped_letterings(
        content: &Path,
    ) -> Result<BTreeMap<DefinitionId, LetteringDefinition>, LibraryError> {
        Self::shipped(content, DefinitionKind::Lettering)
    }

    fn shipped<T: DeserializeOwned>(
        content: &Path,
        kind: DefinitionKind,
    ) -> Result<BTreeMap<DefinitionId, T>, LibraryError> {
        let mut layer = Layer::new(SHIPPED_LAYER.to_owned());
        let folder = ContentPaths::definitions_of(content).join(kind.folder());
        layer.read_kind(kind, &folder.into())?;
        let mut tables = LayerStack::default();
        tables.push(layer)?;
        typed(&mut tables, kind)
    }

    /// Takes from the voices and the sounds of the mods in memory the numbers that others already have.
    fn take_carried_numbers(&mut self) {
        let carried = &self.carried;
        keep_free_numbers(&mut self.voices, (carried, DefinitionKind::Voice), |voice| {
            &mut voice.number
        });
        keep_free_numbers(&mut self.sounds, (carried, DefinitionKind::Sound), |sound| {
            &mut sound.number
        });
    }

    fn check_references(&self) -> Result<(), LibraryError> {
        for (id, borg) in &self.borgs {
            let source = (DefinitionKind::Borg, id);
            check(
                source,
                (DefinitionKind::Affinity, &self.affinities),
                [&borg.affinity],
            )?;
            check(
                source,
                (DefinitionKind::Action, &self.actions),
                borg.actions.values(),
            )?;
            let is_planned = |action: &DefinitionId| self.actions[action].is_planned;
            if let Some(role) = AttackPlan::missing(&borg.plans, &borg.actions, is_planned) {
                return Err(LibraryError::MissingPlan {
                    borg: id.clone(),
                    role: role.to_owned(),
                });
            }
            check(source, (DefinitionKind::Borg, &self.borgs), borg.forms.values())?;
            check(source, (DefinitionKind::Borg, &self.borgs), &borg.sheet.like)?;
            check(
                source,
                (DefinitionKind::Effect, &self.effects),
                borg.guard_effect.iter().chain(&borg.explosion_effect),
            )?;
            let steps = borg.sequences.values().flat_map(|sequence| &sequence.steps);
            let shots = steps.filter_map(|step| Some(&step.camera.as_ref()?.shots));
            check(source, (DefinitionKind::CameraShots, &self.camera_shots), shots)?;
            let stages = borg.plans.values().flat_map(|plan| &plan.stages);
            let glows = stages.clone().flat_map(|stage| [&stage.start.glow, &stage.glow]);
            check(source, (DefinitionKind::Glow, &self.glows), glows.flatten())?;
            let effects = stages
                .clone()
                .flat_map(|stage| stage.start.effects.iter().chain(&stage.effects));
            check(source, (DefinitionKind::Effect, &self.effects), effects)?;
            let shots = stages.flat_map(|stage| [&stage.start.camera, &stage.touch_camera]);
            let shots = shots.flatten();
            check(source, (DefinitionKind::CameraShots, &self.camera_shots), shots)?;
            let fusions = borg.fusion.iter().flat_map(|fusion| &fusion.with);
            let fused = fusions.flat_map(|(partner, result)| [partner, &result.into, &result.rider]);
            check(source, (DefinitionKind::Borg, &self.borgs), fused)?;
            let behaviours = borg.projectiles.values();
            let behaviours = behaviours.filter_map(|shot| shot.behaviour.as_ref());
            check(source, (DefinitionKind::Behaviour, &self.behaviours), behaviours)?;
            check(source, (DefinitionKind::Routine, &self.routines), &borg.routines)?;
            let remains = borg.projectiles.values().flat_map(ProjectileDefinition::remains);
            if let Some(missing) = remains
                .into_iter()
                .find(|name| !borg.projectiles.contains_key(*name))
            {
                return Err(LibraryError::MissingProjectile {
                    borg: id.clone(),
                    projectile: missing.to_owned(),
                });
            }
        }
        for (id, commander) in &self.commanders {
            let source = (DefinitionKind::Commander, id);
            check(
                source,
                (DefinitionKind::Commander, &self.commanders),
                &commander.like,
            )?;
        }
        for (id, behaviour) in &self.behaviours {
            if let Some(phase) = behaviour.missing_phase() {
                return Err(LibraryError::MissingPhase {
                    behaviour: id.clone(),
                    phase: phase.to_owned(),
                });
            }
        }
        for (id, rules) in &self.rules {
            let source = (DefinitionKind::Rules, id);
            check(
                source,
                (DefinitionKind::Effect, &self.effects),
                rules
                    .effects
                    .all()
                    .chain(&rules.fusion.parting_effect)
                    .chain(&rules.time_stop.effect)
                    .chain(rules.burst.show.iter().flat_map(|step| &step.effects)),
            )?;
            let levels = (DefinitionKind::StrayLevels, &self.stray_levels);
            check(source, levels, &rules.stray_levels)?;
            let changes = rules.shot_changes.values();
            let changes = changes.filter_map(|change| change.effect.as_ref());
            check(source, (DefinitionKind::Effect, &self.effects), changes)?;
            let forms = rules.conditions.values().flat_map(|condition| &condition.forms);
            check(source, (DefinitionKind::Borg, &self.borgs), forms)?;
            let shots = rules.burst.show.iter().filter_map(|step| step.camera.as_ref());
            check(source, (DefinitionKind::CameraShots, &self.camera_shots), shots)?;
            let fades = &rules.fusion.light_fade;
            check(source, (DefinitionKind::LightFade, &self.light_fades), fades)?;
            check(
                source,
                (DefinitionKind::Borg, &self.borgs),
                &rules.force.last_resort,
            )?;
            let glows = rules.force.all_arrivals().flat_map(ArrivalDefinition::glows);
            check(source, (DefinitionKind::Glow, &self.glows), glows)?;
        }
        for (id, effect) in &self.effects {
            let source = (DefinitionKind::Effect, id);
            let fades = (DefinitionKind::LightFade, &self.light_fades);
            check(source, fades, &effect.light_fade)?;
        }
        for (id, mission) in &self.missions {
            let source = (DefinitionKind::Mission, id);
            let battle = &mission.battle;
            check(source, (DefinitionKind::Stage, &self.stages), [&battle.stage])?;
            check(source, (DefinitionKind::Borg, &self.borgs), battle.borgs())?;
            check(source, (DefinitionKind::Group, &self.groups), battle.groups())?;
        }
        for (id, presence) in &self.presences {
            let source = (DefinitionKind::Presence, id);
            let screens = (DefinitionKind::Screen, &self.screens);
            check(source, screens, presence.screens.keys())?;
        }
        for (id, service) in &self.services {
            let source = (DefinitionKind::Service, id);
            let instead = service.instead.iter().flat_map(|(screen, other)| [screen, other]);
            let screens = [&service.screen, &service.first].into_iter().chain(instead);
            check(source, (DefinitionKind::Screen, &self.screens), screens)?;
        }
        for (id, form) in &self.forms {
            let source = (DefinitionKind::Form, id);
            check(source, (DefinitionKind::Form, &self.forms), form.forms())?;
            check(source, (DefinitionKind::Screen, &self.screens), form.screens())?;
        }
        for (id, sound) in &self.sounds {
            let source = (DefinitionKind::Sound, id);
            check(source, (DefinitionKind::Sound, &self.sounds), &sound.ends)?;
        }
        Ok(())
    }
}

/// Checks that everything a definition refers to exists.
fn check<'a, T>(
    (kind, id): (DefinitionKind, &DefinitionId),
    (target_kind, known): (DefinitionKind, &BTreeMap<DefinitionId, T>),
    targets: impl IntoIterator<Item = &'a DefinitionId>,
) -> Result<(), LibraryError> {
    let missing = targets.into_iter().find(|target| !known.contains_key(*target));
    missing.map_or(Ok(()), |target| {
        Err(LibraryError::MissingTarget {
            key: DefinitionKey { kind, id: id.clone() },
            target: DefinitionKey {
                kind: target_kind,
                id: target.clone(),
            },
        })
    })
}

/// Number of the first commander that has one, from a commander to the one it is like, and so on.
fn look_alike(known: &BTreeMap<DefinitionId, CommanderDefinition>, commander: &DefinitionId) -> Option<i64> {
    let mut commander = known.get(commander)?;
    // Commanders that are like each other lead to nobody.
    for _ in 0..known.len() {
        if commander.number.is_some() {
            return commander.number;
        }
        commander = known.get(commander.like.as_ref()?)?;
    }
    None
}

/// The definition of the picture of the game.
fn picture(tables: &mut LayerStack) -> Result<PictureDefinition, LibraryError> {
    let pictures: BTreeMap<DefinitionId, PictureDefinition> = typed(tables, DefinitionKind::Picture)?;
    let mut pictures = pictures.into_iter();
    let picture = pictures.find(|(id, _)| id.as_str() == PictureDefinition::NAME);
    picture
        .map(|(_, picture)| picture)
        .ok_or(LibraryError::MissingPicture {
            name: PictureDefinition::NAME,
        })
}

/// The definitions of a kind, those that miss a field because the mod that has the rest of them is off being taken away.
/// Leaves a number to the first definition that has it, those that only the mods in memory have coming last.
fn keep_free_numbers<T>(
    definitions: &mut BTreeMap<DefinitionId, T>,
    (carried, kind): (&BTreeMap<DefinitionKey, CarriedReach>, DefinitionKind),
    number: fn(&mut T) -> &mut Option<i64>,
) {
    let mine = |id: &DefinitionId| carried.contains_key(&DefinitionKey { kind, id: id.clone() });
    let (mut own, others): (Vec<_>, Vec<_>) = definitions.iter_mut().partition(|(id, _)| mine(id));
    let others = others.into_iter().filter_map(|(_, other)| *number(other));
    let mut taken: BTreeSet<i64> = others.collect();
    for (id, definition) in &mut own {
        let number = number(definition);
        if let Some(wanted) = number.take_if(|number| !taken.insert(*number)) {
            debug!(%id, wanted, "a mod in memory cannot take the number of another definition");
        }
    }
}

fn typed<T: DeserializeOwned>(
    tables: &mut LayerStack,
    kind: DefinitionKind,
) -> Result<BTreeMap<DefinitionId, T>, LibraryError> {
    let keys = tables.definitions().keys().filter(|key| key.kind == kind);
    let mut known = BTreeMap::new();
    for key in keys.cloned().collect::<Vec<_>>() {
        if let Some(typed) = typed_definition(tables, &key)? {
            known.insert(key.id, typed);
        }
    }
    Ok(known)
}

/// Reads a definition, without what only mods that are off have the rest of, which may be the whole of it.
fn typed_definition<T: DeserializeOwned>(
    tables: &mut LayerStack,
    key: &DefinitionKey,
) -> Result<Option<T>, LibraryError> {
    while let Some(definition) = tables.definitions().get(key) {
        let error = match typed_table(definition.table.clone()) {
            Ok(typed) => return Ok(Some(typed)),
            Err(error) => error,
        };
        let (layers, is_partial) = (definition.layers.clone(), definition.is_partial);
        let part = error.field.parse::<FieldPlace>();
        if part.is_ok_and(|part| tables.leave_part_out(key, &part)) {
            info!(%key, part = error.field, ?layers, "left out: a mod that is off has the rest of it");
        } else if is_partial {
            info!(%key, ?layers, "left out: a mod that is off has the rest of it");
            tables.leave_out(key.clone());
        } else {
            return Err(LibraryError::InvalidDefinition {
                key: key.clone(),
                layers,
                field: error.field,
                source: Box::new(error.source),
            });
        }
    }
    Ok(None)
}

/// Whether one of some changes of a model puts a new picture at a position.
fn gives_picture(edits: &[AssetEdit], position: usize) -> bool {
    let mut images = edits
        .iter()
        .filter_map(|edit| edit.edit.look.images.get(&position));
    images.any(|image| image.picture.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_whose_script_is_in_a_mod_that_is_off_is_not_there() {
        let key = |id: &str| DefinitionKey {
            kind: DefinitionKind::Screen,
            id: id.parse().expect("a name"),
        };
        let mut tables = LayerStack::beside(BTreeSet::from([key("quarters")]));
        let mut layer = Layer::new("names".to_owned());
        for (id, text) in [("quarters", "uses = ['names']"), ("title", "script = ''")] {
            let table = toml::from_str(text).expect("a table");
            layer.definitions.insert(key(id), table);
        }
        tables.push(layer).expect("a valid layer");
        let screens: BTreeMap<DefinitionId, ScreenDefinition> =
            typed(&mut tables, DefinitionKind::Screen).expect("valid screens");
        assert_eq!(screens.into_keys().collect::<Vec<_>>(), [key("title").id]);
        assert_eq!(tables.definitions().keys().collect::<Vec<_>>(), [&key("title")]);
    }

    #[test]
    fn a_change_of_a_piece_that_a_mod_that_is_off_adds_is_left_out() {
        let key = DefinitionKey {
            kind: DefinitionKind::Screen,
            id: "title".parse().expect("a name"),
        };
        let layer = |name: &str, text: &str| {
            let mut layer = Layer::new(name.to_owned());
            layer
                .definitions
                .insert(key.clone(), toml::from_str(text).expect("a table"));
            layer
        };
        let off = "[contents.pieces.globe]\nlayer = 0\nplace = [0, 0, 0]\nshows = { picture = { file = 'globe.png' } }";
        let changes = |piece: &str| format!("script = ''\n[contents.pieces.{piece}]\nplace = [1, 2, 3]");
        let read = |piece: &str| {
            let mut tables = LayerStack::default().with_idle_parts(vec![layer("off", off)]);
            tables.push(layer("own", &changes(piece))).expect("a valid layer");
            typed::<ScreenDefinition>(&mut tables, DefinitionKind::Screen)
        };
        let screens = read("globe").expect("valid screens");
        assert!(screens[&key.id].contents.is_empty());
        assert!(matches!(
            read("other"),
            Err(LibraryError::InvalidDefinition { .. })
        ));
    }

    #[test]
    fn a_commander_looks_like_the_first_one_of_the_disc() {
        let commanders = [
            ("commander_05", "number = 5"),
            ("rival", "like = 'commander_05'"),
            ("twin", "like = 'rival'"),
            ("alone", ""),
            ("left", "like = 'right'"),
            ("right", "like = 'left'"),
        ];
        let id = |id: &str| id.parse::<DefinitionId>().expect("a name");
        let commanders =
            commanders.map(|(name, text)| (id(name), toml::from_str(text).expect("a commander")));
        let commanders = BTreeMap::from(commanders);
        let found = |name: &str| look_alike(&commanders, &id(name));
        assert_eq!(["commander_05", "rival", "twin"].map(found), [Some(5); 3]);
        assert_eq!(["alone", "left", "nobody"].map(found), [None; 3]);
    }
}
