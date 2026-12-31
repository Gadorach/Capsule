use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use capsule_audio::stream::LiveSound;
#[cfg(test)]
use capsule_content::asset::ChangedFiles;
use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::contents::ScreenContents;
use capsule_content::library::ContentLibrary;
use capsule_model::scene::Fitting;
use capsule_render::canvas::{Canvas, CanvasPicture};
use capsule_render::overlay::{OverlayDepth, OverlayLayer};
use capsule_render::renderer::DrawTarget;
use capsule_render::scene::{Lighting, Scene, SceneInstance, TranslucentOrder};
use capsule_screen::battle::BattleDirection;
use capsule_screen::board::{FLAT_SIZE, SoundOrder};
use capsule_screen::computer::ComputerOrder;
use capsule_screen::input::{RumbleOrder, ScreenPorts};
use capsule_screen::network::NetworkOrder;
use capsule_screen::player::{PlayerError, ScreenOpening, ScreenPlayer, ScreenRequest};
use capsule_screen::saved::SaveSlot;
use capsule_screen::shelf::{OldScenes, SceneShelf, ShelfError};
use glam::{Affine3A, Vec2, Vec3, Vec4};
use rhai::{Dynamic, Map};
use tracing::{info, warn};
use wgpu::CommandEncoder;

use super::moment::{LayerMoment, ScreenMoment, SeenPiece, flat_view, seen_pieces};
use super::space::{MainLayer, read_space, world_lines};
use super::{AskedMusic, NewMusic, ScreenChanges, ScreenModels, SpaceScreen, SpaceSight};
use crate::audio::SoundRequest;
use crate::drawing::{EchoImages, PicturePainter};
use crate::film::FilmPlayer;
use crate::free_view::BACKGROUND;

/// A screen, and how it is drawn.
#[derive(Debug)]
pub struct ScreenView {
    player: ScreenPlayer,
    library: Arc<ContentLibrary>,
    models: ScreenModels,
    /// The film under what it shows.
    film: Option<FilmPlayer>,
    /// The last music its script has asked for.
    asked_music: Option<AskedMusic>,
    /// What it showed before the last tick.
    previous: ScreenMoment,
    /// What it shows after it.
    current: ScreenMoment,
}

impl ScreenView {
    /// Opens a screen, with everything its definition names already in the graphics card.
    ///
    /// # Errors
    /// Fails when the screen does not exist, or when its script is not valid or fails.
    pub fn open(
        shelf: &SceneShelf,
        models: &ScreenModels,
        opening: ScreenOpening,
    ) -> Result<Self, PlayerError> {
        let changed = models.changes().contents.get(&opening.screen).cloned();
        let opening = ScreenOpening {
            contents: changed.as_deref().cloned().or(opening.contents),
            ..opening
        };
        let player = ScreenPlayer::open(shelf, opening)?;
        prepare(shelf, models, &player);
        info!(screen = %player.id(), "screen opened");
        let current = models.read(player.id(), |reading| {
            player.read_board(|board| ScreenMoment::after(&ScreenMoment::default(), board, reading))
        });
        let mut view = Self {
            player,
            library: Arc::clone(shelf.library()),
            models: models.clone(),
            film: None,
            asked_music: None,
            // Nothing has moved yet, and what hides the screen already does.
            previous: current.clone(),
            current,
        };
        view.start_film();
        Ok(view)
    }

    /// The screen.
    pub const fn id(&self) -> &DefinitionId {
        self.player.id()
    }

    /// What its script tells of what the player does, by names.
    pub fn told(&self) -> BTreeMap<String, String> {
        self.player.told()
    }

    /// What its script holds.
    pub const fn memory(&self) -> &Dynamic {
        self.player.memory()
    }

    /// What the next numbers its script draws come from.
    pub fn luck(&self) -> u64 {
        self.player.luck()
    }

    /// What its script knows of what is being said.
    pub fn voices(&self) -> Dynamic {
        self.player.voices()
    }

    /// The scenes of the files of some models that it shows.
    #[cfg(test)]
    pub fn scenes_of(&self, files: &ChangedFiles) -> Vec<Arc<capsule_model::scene::SceneFile>> {
        self.player.read_board(|board| {
            let actors = board.layers.iter().flat_map(|layer| layer.lock().actors.clone());
            let scenes = actors.filter_map(|actor| {
                let actor = actor.lock();
                let is_there = actor.source.comes_from(files);
                is_there.then(|| Arc::clone(&actor.scene))
            });
            scenes.collect()
        })
    }

    /// Runs one tick, and tells what the screen asks for.
    ///
    /// # Errors
    /// Fails when the script fails.
    pub fn advance(&mut self, held: ScreenPorts) -> Result<Option<ScreenRequest>, PlayerError> {
        if let Some(film) = &mut self.film {
            film.advance();
            if film.is_over() {
                self.player.end_film();
            }
        }
        let request = self.player.advance(held)?;
        self.start_film();
        let current = self.moment_after(&self.current);
        self.previous = std::mem::replace(&mut self.current, current);
        Ok(request)
    }

    /// What the screens show and play otherwise than the disc and their scripts tell.
    pub fn changes(&self) -> ScreenChanges {
        ScreenChanges::clone(&self.models.changes())
    }

    /// Changes what the screens show and play, starting with what the last tick has left.
    ///
    /// # Errors
    /// Fails when something of the contents of the screen cannot be shown, once the rest is.
    pub fn change(&mut self, changes: &ScreenChanges) -> Result<(), PlayerError> {
        let before = self.models.changes();
        if *before == *changes {
            return Ok(());
        }
        self.models.change(changes.clone());
        let is_new = before.contents.get(self.id()) != changes.contents.get(self.id());
        let described = if is_new {
            self.player.describe(&self.contents())
        } else {
            Ok(())
        };
        self.read_again();
        described
    }

    /// What the screen has besides its script.
    pub fn contents(&self) -> ScreenContents {
        let changed = self.models.changes().contents.get(self.id()).cloned();
        let told = || self.library.screens.get(self.id()).map(|screen| &screen.contents);
        let contents = changed.as_deref().or_else(told);
        contents.cloned().unwrap_or_default()
    }

    /// Shows the scenes that were forgotten as their files are now, starting with what the last tick has left.
    ///
    /// # Errors
    /// Fails when a file cannot be read, or does not have what the screen shows any more.
    pub fn renew(&mut self, old: &OldScenes) -> Result<(), ShelfError> {
        self.player.renew(old)?;
        self.read_again();
        Ok(())
    }

    /// Reads again what the last tick has left, which its models may show otherwise now.
    pub fn read_again(&mut self) {
        self.current = self.moment_after(&self.previous);
        self.previous = self.current.clone();
    }

    /// The last music the script has asked for, as it is played now.
    pub fn music(&self) -> Option<NewMusic> {
        let asked = self.asked_music.as_ref()?;
        let music = self.models.changes().musics.get(asked).cloned();
        Some(music.unwrap_or_else(|| NewMusic::Known(asked.sound())))
    }

    /// What the screen shows now, the last tick having started from another moment.
    fn moment_after(&self, before: &ScreenMoment) -> ScreenMoment {
        self.models.read(self.player.id(), |reading| {
            self.player
                .read_board(|board| ScreenMoment::after(before, board, reading))
        })
    }

    /// The pieces of the files that are on a picture of some shape, from the first one drawn to the last one.
    pub fn seen_pieces(&self, aspect_ratio: f32) -> Vec<SeenPiece> {
        self.models.read(self.player.id(), |reading| {
            self.player
                .read_board(|board| seen_pieces(board, reading, aspect_ratio))
        })
    }

    /// Where everything is in the world of a layer, or of the first one that has a camera.
    pub fn space(&self, main: Option<&MainLayer>) -> SpaceScreen {
        self.models.read(self.player.id(), |reading| {
            self.player.read_board(|board| read_space(board, reading, main))
        })
    }

    /// Draws the screen from anywhere, without what covers its layers.
    pub fn draw_space(
        &self,
        painter: &mut PicturePainter,
        encoder: &mut CommandEncoder,
        target: DrawTarget,
        sight: &SpaceSight,
    ) {
        let layers = &self.current.layers;
        let empty = |overlays: Vec<OverlayLayer>, background| {
            let scene = Scene {
                camera: sight.camera,
                lighting: Lighting::default(),
                instances: Vec::new(),
                translucent_order: TranslucentOrder::AsListed,
                fog: None,
                background,
                shade: None,
                is_negative: false,
            };
            (scene, overlays)
        };
        let mut draw = |scene: &Scene, overlays: &[OverlayLayer]| {
            painter
                .scenes
                .draw_with(&painter.graphics, encoder, target, scene, overlays);
        };
        let (scene, floor) = empty(sight.floor.iter().cloned().collect(), Some(BACKGROUND));
        draw(&scene, &floor);
        let space = self.space(sight.main.as_ref());
        let layers = layers.iter().filter(|layer| !sight.hidden.contains(&layer.place));
        let places = |layer: &LayerMoment| {
            let mut places = space.layers.iter();
            places.find(|place| place.place == layer.place)
        };
        for (layer, place) in layers.filter_map(|layer| Some((layer, places(layer)?))) {
            let pieces = (
                layer.pieces(&[], 1.0),
                layer.lighting(&[], 1.0),
                layer.order,
                place.space,
            );
            let letters = (
                layer.letters(&[], 1.0),
                Lighting::default(),
                TranslucentOrder::AsListed,
                place.flat_space,
            );
            for (instances, lighting, translucent_order, space) in [pieces, letters] {
                if instances.is_empty() {
                    continue;
                }
                let instances = instances
                    .into_iter()
                    .map(|instance| squashed(instance, space.squash()));
                let scene = Scene {
                    camera: space.camera(&sight.camera),
                    lighting,
                    instances: instances.collect(),
                    translucent_order,
                    fog: None,
                    background: None,
                    shade: None,
                    is_negative: false,
                };
                draw(&scene, &[]);
            }
        }
        let mut overlay = OverlayLayer::new(OverlayDepth::Seen);
        overlay.lines = world_lines(&space, sight);
        let (scene, overlays) = empty(
            [Some(overlay), sight.overlay.clone()]
                .into_iter()
                .flatten()
                .collect(),
            None,
        );
        draw(&scene, &overlays);
    }

    /// Starts the film the screen asks for, if any.
    ///
    /// One that cannot be shown is over at once, for the game to go on without it.
    fn start_film(&mut self) {
        let Some(name) = self.player.take_film() else {
            return;
        };
        match FilmPlayer::open(&self.library, name.clone(), ScreenPlayer::TICK_RATE) {
            Ok(film) => self.film = Some(film),
            Err(error) => {
                let error = anyhow::Error::from(error);
                warn!(film = %name, "the film cannot be shown: {error:#}");
                self.film = None;
                self.player.end_film();
            }
        }
    }

    /// Takes the sound of the film that has started since the last call, if it has any.
    pub fn take_film_sound(&mut self) -> Option<LiveSound> {
        self.film.as_mut()?.take_sound()
    }

    /// Goes on after another screen from its last tick, the buttons already down counting as held.
    pub fn resume(&mut self, held: ScreenPorts) {
        self.player.resume(held);
        self.previous = self.current.clone();
        info!(screen = %self.player.id(), "screen resumed");
    }

    /// Takes the saves the screen has asked to write since the last call.
    pub fn take_saves(&self) -> BTreeSet<SaveSlot> {
        self.player.take_saves()
    }

    /// What is heard when the script orders something, which is not what it orders when the player prefers another music.
    pub fn request(&mut self, order: SoundOrder) -> SoundRequest {
        let (SoundOrder::Music(name) | SoundOrder::ChangeMusic { music: name, .. }) = &order else {
            return order.into();
        };
        let ticks = match &order {
            SoundOrder::ChangeMusic { ticks, .. } => Some(*ticks),
            _ => None,
        };
        let asked = AskedMusic::new(self.id(), name);
        let request = match self.models.changes().musics.get(&asked) {
            None => order.into(),
            Some(music) => music.request(ticks),
        };
        self.asked_music = Some(asked);
        request
    }

    /// The last music the script has asked for, which is not always the one that is played.
    pub const fn asked_music(&self) -> Option<&AskedMusic> {
        self.asked_music.as_ref()
    }

    /// Takes the sounds asked for since the last call.
    pub fn take_sounds(&self) -> Vec<SoundOrder> {
        self.player.take_sounds()
    }

    /// Takes what the controllers are asked to do since the last call.
    pub fn take_rumbles(&self) -> Vec<RumbleOrder> {
        self.player.take_rumbles()
    }

    /// Tells the screen how much more than the original its picture shows.
    pub fn fit(&self, spread: Vec2) {
        self.player.fit(spread);
    }

    /// Tells the screen what happens in the battle under it.
    pub fn tell_battle(&self, battle: Dynamic) {
        self.player.tell_battle(battle);
    }

    /// Tells the script what is being said.
    pub fn tell_voices(&self, voices: Dynamic) {
        self.player.tell_voices(voices);
    }

    /// Whether the letters of the keyboard are for the script.
    pub fn is_writing(&self) -> bool {
        self.player.is_writing()
    }

    /// What the screen is given to be opened again as it is, or nothing while it cannot be.
    pub fn stay(&self) -> Option<Map> {
        self.player.stay()
    }

    /// Whether what hides the screen comes or goes away.
    pub fn is_fading(&self) -> bool {
        self.player.read_board(|board| board.veil.is_fading())
    }

    /// Gives the script what the player writes.
    pub fn write(&self, text: &str) {
        self.player.write(text);
    }

    /// Tells the script what is known of the player online.
    pub fn tell_network(&self, network: Dynamic) {
        self.player.tell_network(network);
    }

    /// Takes what the script has asked for the player to be online since the last call.
    pub fn take_network_orders(&self) -> Vec<NetworkOrder> {
        self.player.take_network_orders()
    }

    /// Whether the script is told what is known of the computer of the player.
    pub fn watches_computer(&self) -> bool {
        self.player.watches_computer()
    }

    /// Tells the script what is known of the computer of the player.
    pub fn tell_computer(&self, computer: Dynamic) {
        self.player.tell_computer(computer);
    }

    /// Takes what the script has asked of the computer since the last call.
    pub fn take_computer_orders(&self) -> Vec<ComputerOrder> {
        self.player.take_computer_orders()
    }

    /// Tells the script where the mouse is on the picture, from -1 to 1 to the right and upwards.
    pub fn point(&self, place: Option<Vec2>) {
        self.player.point(place);
    }

    /// Whether the main button of the mouse is for the script.
    pub fn follows_pointer(&self) -> bool {
        self.player.follows_pointer()
    }

    /// Tells the script that the main button of the mouse is pressed or released.
    pub fn press_pointer(&self, is_down: bool) {
        self.player.press_pointer(is_down);
    }

    /// What the screen makes of the battle under it.
    pub fn battle_direction(&self) -> BattleDirection {
        self.player.battle_direction()
    }

    /// Draws the screen between its last two ticks, `share` going from 0 to 1.
    ///
    /// An overlay is drawn over what the picture already has.
    pub fn draw(
        &self,
        painter: &mut PicturePainter,
        encoder: &mut CommandEncoder,
        target: DrawTarget,
        is_overlay: bool,
        share: f32,
    ) {
        let draw = |painter: &mut PicturePainter, encoder: &mut CommandEncoder, target: DrawTarget| {
            self.draw_layers(painter, encoder, target, is_overlay, share);
        };
        // What is under an overlay is not on a picture of its own.
        if let Some(echo) = self.current.echo.filter(|_| !is_overlay) {
            EchoImages::draw(painter, encoder, target, (self.current.tick, echo), draw);
        } else {
            painter.echoes = EchoImages::default();
            draw(painter, encoder, target);
        }
        if let Some(veil) = self.current.veil_since(&self.previous, share) {
            draw_shade(veil, painter, encoder, target);
        }
    }

    /// Draws everything but what covers the whole screen.
    fn draw_layers(
        &self,
        painter: &mut PicturePainter,
        encoder: &mut CommandEncoder,
        target: DrawTarget,
        is_overlay: bool,
        share: f32,
    ) {
        let before = &self.previous.layers;
        let mut background = (!is_overlay).then_some(self.current.background);
        if let Some(film) = &self.film {
            if background.is_some() {
                draw_flat(Vec::new(), background.take(), painter, encoder, target);
            }
            let PicturePainter {
                graphics,
                canvas,
                films,
                ..
            } = painter;
            films.draw(graphics, canvas, encoder, target, film.picture());
        }
        for layer in &self.current.layers {
            let target = target.within(layer.part).alone(layer.is_alone);
            let instances = layer.pieces(before, share);
            let shade = layer.shade(before, share);
            if shade.is_some() || !instances.is_empty() {
                let scene = Scene {
                    camera: layer.view(before, share),
                    lighting: layer.lighting(before, share),
                    instances,
                    translucent_order: layer.order,
                    fog: layer.fog,
                    background: background.take(),
                    shade,
                    is_negative: false,
                };
                painter.scenes.draw(&painter.graphics, encoder, target, &scene);
            }
            let letters = layer.letters(before, share);
            if !letters.is_empty() {
                draw_flat(letters, background.take(), painter, encoder, target);
            }
        }
        if background.is_some() {
            draw_flat(Vec::new(), background, painter, encoder, target);
        }
    }
}

/// A thing in the units of the world, where it is on a picture of the original shape.
fn squashed(mut instance: SceneInstance<'_>, squash: Vec3) -> SceneInstance<'_> {
    instance.fitting = Fitting::default();
    instance.is_in_fog = false;
    if squash != Vec3::ONE {
        let squash = Affine3A::from_scale(squash);
        for joint in &mut instance.joints {
            joint.place = squash.transform_point3(joint.place);
            joint.skin = squash * joint.skin;
        }
    }
    instance
}

/// Stores the scenes and the letters a screen can show in the graphics card.
fn prepare(shelf: &SceneShelf, models: &ScreenModels, player: &ScreenPlayer) {
    let Some(definition) = shelf.library().screens.get(player.id()) else {
        return;
    };
    let scenes = definition.scenes.values();
    let scenes = scenes.map(|asset| (asset.clone().into(), shelf.scene(asset)));
    let texts = definition.texts.values();
    let texts = texts.map(|asset| {
        let texts = shelf.texts(asset);
        (asset.clone().into(), texts.map(|texts| Arc::clone(&texts.scene)))
    });
    for (source, scene) in scenes.chain(texts) {
        models.prepare(&source, scene);
    }
}

/// Draws something as if it were on the screen itself, without any light.
fn draw_flat(
    instances: Vec<SceneInstance>,
    background: Option<Vec3>,
    painter: &mut PicturePainter,
    encoder: &mut CommandEncoder,
    target: DrawTarget,
) {
    let scene = Scene {
        camera: flat_view(target.part),
        lighting: Lighting::default(),
        instances,
        translucent_order: TranslucentOrder::AsListed,
        fog: None,
        background,
        shade: None,
        is_negative: false,
    };
    painter.scenes.draw(&painter.graphics, encoder, target, &scene);
}

/// Covers what is already drawn with a colour.
fn draw_shade(shade: Vec4, painter: &mut PicturePainter, encoder: &mut CommandEncoder, target: DrawTarget) {
    let canvas = Canvas {
        size: FLAT_SIZE,
        pictures: vec![CanvasPicture::shade(shade)],
    };
    painter.canvas.draw(&painter.graphics, encoder, target, &canvas);
}
