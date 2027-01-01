use std::collections::{BTreeMap, HashMap};
use std::num::NonZeroUsize;
use std::sync::Arc;

use capsule_content::asset::{AssetReference, ChangedFiles, PictureReference};
use capsule_content::definition::borg::BorgDefinition;
use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::{FontSource, LetteringDefinition};
use capsule_content::library::ContentLibrary;
use capsule_model::font::Lettering;
use capsule_model::scene::{MovingModel, PictureAnchor, PictureArea, PieceAnimation, RingShape, SceneFile};
use capsule_model::text::TextFile;
use capsule_model::texture::TextureImage;
use capsule_simulation::battle::{BattleRules, ShownBorg};
use capsule_simulation::unit::{AnimationFiles, UnitProfile};

use super::borg_on_show::BorgOnShow;
use super::installed_font::installed_font;
use super::scene_key::SceneKey;
use super::{OldScenes, RecentStore, ShelfError};
use crate::board::{KeptPiece, ModelSource, Shared};

/// Pixels of a picture of the player for each unit.
const PICTURE_DENSITY: f32 = 1.0;

/// The letters of the fonts of each lettering, by their position, or nothing for those that are not there.
type ReadLetterings = HashMap<(DefinitionId, usize), Option<Arc<Lettering>>>;

/// Reads scenes and texts, and keeps them for the next screens.
#[derive(Debug, Clone)]
pub struct SceneShelf {
    library: Arc<ContentLibrary>,
    scenes: RecentStore<SceneKey, SceneFile>,
    texts: Shared<HashMap<AssetReference, Arc<TextFile>>>,
    letterings: Shared<ReadLetterings>,
    rules: Shared<HashMap<DefinitionId, Arc<BattleRules>>>,
}

impl SceneShelf {
    /// Memory the scenes that are kept may take, in bytes: more than the campaign shows, which is what shows the most.
    pub const KEPT_SIZE: NonZeroUsize = NonZeroUsize::new(384 << 20).unwrap();

    /// An empty shelf.
    #[must_use]
    pub fn new(library: Arc<ContentLibrary>) -> Self {
        Self::keeping(library, Self::KEPT_SIZE)
    }

    /// An empty shelf, where the scenes that are kept may take `size` bytes.
    #[must_use]
    pub fn keeping(library: Arc<ContentLibrary>, size: NonZeroUsize) -> Self {
        Self {
            library,
            scenes: RecentStore::new(size),
            texts: Shared::default(),
            letterings: Shared::default(),
            rules: Shared::default(),
        }
    }

    /// The content the scenes come from.
    #[must_use]
    pub const fn library(&self) -> &Arc<ContentLibrary> {
        &self.library
    }

    /// Forgets the scenes that come from files that have changed, and gives them.
    #[must_use]
    pub fn renew(&self, changed: &ChangedFiles) -> OldScenes {
        let is_old = |key: &SceneKey| match key {
            SceneKey::File(asset) | SceneKey::Model(asset) => changed.has(asset),
            SceneKey::Made(source) => source.comes_from(changed),
        };
        OldScenes(self.scenes.take(is_old))
    }

    /// Makes a forgotten scene again from its files, once, or gives nothing when it was not forgotten.
    ///
    /// # Errors
    /// Fails when a file is missing or damaged, or does not have what the scene shows any more.
    pub fn again(
        &self,
        old: &OldScenes,
        scene: &Arc<SceneFile>,
    ) -> Result<Option<Arc<SceneFile>>, ShelfError> {
        let Some(key) = old.key(scene) else {
            return Ok(None);
        };
        let scene = match key {
            SceneKey::File(asset) => self.scene(asset)?,
            SceneKey::Model(asset) => self.whole_model(asset)?.0,
            SceneKey::Made(source) => match self.made_again(source)? {
                Some(scene) => scene,
                None => return Ok(None),
            },
        };
        Ok(Some(scene))
    }

    /// Makes again what was made from the pieces of the files, if it was.
    fn made_again(&self, source: &ModelSource) -> Result<Option<Arc<SceneFile>>, ShelfError> {
        let (_, scene) = match source {
            ModelSource::File(asset) => return self.scene(asset).map(Some),
            ModelSource::Kept { asset, piece } => match piece {
                KeptPiece::Repainted { piece, picture } => self.repainted(asset, *piece, picture.clone())?,
                KeptPiece::Area { piece, area } => {
                    let picture = PictureReference {
                        scene: asset.clone(),
                        piece: *piece,
                    };
                    self.picture_area(picture, *area)?
                }
            },
            ModelSource::Picture(asset) => self.picture(asset)?,
            ModelSource::Ribbon { rules, picture } => self.ribbon(rules, *picture)?,
            ModelSource::Plain
            | ModelSource::Lettering { .. }
            | ModelSource::Ring { .. }
            | ModelSource::Shade { .. } => {
                return Ok(None);
            }
        };
        Ok(Some(scene))
    }

    /// Keeps the timing, joints and lights of a panel already drawn by a
    /// separate renderer. Use only on a fresh shelf for scripts that never
    /// draw, repaint or extract pictures from this scene.
    pub fn keep_animation(&self, asset: AssetReference, mut scene: SceneFile) {
        scene.model.meshes = Vec::new();
        scene.model.textures = Vec::new();
        scene.model.materials = Vec::new();
        self.keep(SceneKey::File(asset), scene);
    }

    /// Reads a scene, once.
    ///
    /// # Errors
    /// Fails when the file is missing or damaged.
    pub fn scene(&self, asset: &AssetReference) -> Result<Arc<SceneFile>, ShelfError> {
        let key = SceneKey::File(asset.clone());
        if let Some(scene) = self.scenes.get(&key) {
            return Ok(scene);
        }
        let scene: SceneFile = self.library.model(asset)?;
        Ok(self.keep(key, scene))
    }

    /// Reads a borg that acts as in a battle of some rules, playing the clip or the sequence of a name.
    ///
    /// The scene has its whole model at rest, without what it holds.
    ///
    /// # Errors
    /// Fails when the borg, its colour or the rules do not exist, or when a file or a script is missing or damaged.
    pub fn borg(&self, borg: &BorgOnShow) -> Result<(ModelSource, Arc<SceneFile>, ShownBorg), ShelfError> {
        let definition = self.borg_named(&borg.borg)?;
        let Some(asset) = definition.appearances.get(&borg.colour) else {
            return Err(ShelfError::UnknownColour {
                borg: borg.borg.clone(),
                colour: borg.colour.clone(),
            });
        };
        let (scene, movements) = self.whole_model(asset)?;
        let mover = borg.movement_of.as_ref().map(|mover| self.borg_named(mover));
        let definition = match mover.transpose()? {
            Some(mover) => definition.moving_as(mover),
            None => definition.clone(),
        };
        let profile = UnitProfile::load(
            &mut AnimationFiles::new(&self.library.assets),
            borg.borg.clone(),
            definition,
            Arc::clone(&scene.model.skeleton),
        )?;
        let rules = self.rules(&borg.rules)?;
        let shown = ShownBorg::new(rules, Arc::new(profile), &borg.colour, &borg.movement)?;
        Ok((asset.clone().into(), scene, shown.with_movements(movements)))
    }

    /// Reads a whole model at rest, kept once, and the movements its parts can have by their numbers.
    fn whole_model(
        &self,
        asset: &AssetReference,
    ) -> Result<(Arc<SceneFile>, BTreeMap<usize, PieceAnimation>), ShelfError> {
        let MovingModel { model, movements } = self.library.model(asset)?;
        let scene = self.keep(SceneKey::Model(asset.clone()), SceneFile::of_model(model));
        Ok((scene, movements))
    }

    /// Rules of the battles, compiled once.
    fn rules(&self, id: &DefinitionId) -> Result<Arc<BattleRules>, ShelfError> {
        if let Some(rules) = self.rules.lock().get(id) {
            return Ok(Arc::clone(rules));
        }
        let rules = Arc::new(BattleRules::compile(&self.library, id)?);
        self.rules.lock().insert(id.clone(), Arc::clone(&rules));
        Ok(rules)
    }

    /// A piece of a scene with another picture on it, made once.
    ///
    /// # Errors
    /// Fails when the piece or the picture does not exist, or when a file is missing or damaged.
    pub fn repainted(
        &self,
        asset: &AssetReference,
        piece: usize,
        picture: PictureReference,
    ) -> Result<(ModelSource, Arc<SceneFile>), ShelfError> {
        let source = ModelSource::Kept {
            asset: asset.clone(),
            piece: KeptPiece::Repainted {
                piece,
                picture: picture.clone(),
            },
        };
        if let Some(scene) = self.made(&source) {
            return Ok((source, scene));
        }
        let shown = self.scene(&picture.scene)?;
        let Some(image) = shown.picture_of(picture.piece) else {
            return Err(ShelfError::UnknownPicture { picture });
        };
        let Some(scene) = self.scene(asset)?.repainted_piece(piece, image.clone()) else {
            return Err(ShelfError::UnknownPicture {
                picture: PictureReference {
                    scene: asset.clone(),
                    piece,
                },
            });
        };
        Ok(self.keep_made(source, scene))
    }

    /// A part of a picture, cut once.
    ///
    /// # Errors
    /// Fails when the picture does not exist, or when its file is missing or damaged.
    pub fn picture_area(
        &self,
        picture: PictureReference,
        area: PictureArea,
    ) -> Result<(ModelSource, Arc<SceneFile>), ShelfError> {
        let source = ModelSource::Kept {
            asset: picture.scene.clone(),
            piece: KeptPiece::Area {
                piece: picture.piece,
                area,
            },
        };
        if let Some(scene) = self.made(&source) {
            return Ok((source, scene));
        }
        let Some(scene) =
            self.scene(&picture.scene)?
                .picture_area(picture.piece, area, PictureAnchor::Corner)
        else {
            return Err(ShelfError::UnknownPicture { picture });
        };
        Ok(self.keep_made(source, scene))
    }

    /// A plain surface, made once.
    #[must_use]
    pub fn plain(&self) -> (ModelSource, Arc<SceneFile>) {
        self.made_once(ModelSource::Plain, SceneFile::plain)
    }

    /// A plain surface whose opacity goes from the one of its top to the one of its bottom, made once.
    #[must_use]
    pub fn shade(&self, top: u8, bottom: u8) -> (ModelSource, Arc<SceneFile>) {
        self.made_once(ModelSource::Shade { top, bottom }, || {
            SceneFile::shade(top, bottom)
        })
    }

    /// The ribbon of the trails that a picture of the rules shows, or the one of those without picture, cut once.
    ///
    /// # Errors
    /// Fails when the rules or their picture do not exist, or when its file is missing or damaged.
    pub fn ribbon(
        &self,
        rules: &DefinitionId,
        picture: Option<usize>,
    ) -> Result<(ModelSource, Arc<SceneFile>), ShelfError> {
        let source = ModelSource::Ribbon {
            rules: rules.clone(),
            picture,
        };
        let Some(position) = picture else {
            return Ok(self.made_once(source, SceneFile::plain_ribbon));
        };
        if let Some(scene) = self.made(&source) {
            return Ok((source, scene));
        }
        let known = self.library.rules.get(rules);
        let trail = known.and_then(|rules| rules.trails.pictures.get(position));
        let trail = trail.ok_or_else(|| ShelfError::UnknownRibbon {
            rules: rules.clone(),
            picture: position,
        })?;
        let shown = self.scene(&trail.picture.scene)?;
        let image = shown.picture_of(trail.picture.piece);
        let image = image.ok_or_else(|| ShelfError::UnknownPicture {
            picture: trail.picture.clone(),
        })?;
        Ok(self.keep_made(source, trail.ribbon(image)))
    }

    /// A picture of the player, read once, a pixel being as large as a unit and its middle being its place.
    ///
    /// # Errors
    /// Fails when the file is missing or is not a picture.
    pub fn picture(&self, asset: &AssetReference) -> Result<(ModelSource, Arc<SceneFile>), ShelfError> {
        let source = ModelSource::Picture(asset.clone());
        if let Some(scene) = self.made(&source) {
            return Ok((source, scene));
        }
        let picture: TextureImage = self.library.assets.decode(asset)?;
        let scene = SceneFile::from_picture(picture, PICTURE_DENSITY, PictureAnchor::Middle);
        Ok(self.keep_made(source, scene))
    }

    /// The picture of a name, made once.
    ///
    /// # Errors
    /// Fails when nothing tells how to write it, or when there is no font for it.
    pub fn lettering(
        &self,
        style: &DefinitionId,
        text: &str,
    ) -> Result<(ModelSource, Arc<SceneFile>), ShelfError> {
        let source = ModelSource::Lettering {
            style: style.clone(),
            text: text.to_owned(),
        };
        if let Some(scene) = self.made(&source) {
            return Ok((source, scene));
        }
        let definition = self.lettering_style(style)?;
        let anchor = if definition.is_centred {
            PictureAnchor::Middle
        } else {
            PictureAnchor::Side
        };
        let picture = self.letters(style, definition, text)?.draw(text);
        let scene = SceneFile::from_picture(picture, definition.density, anchor);
        Ok(self.keep_made(source, scene))
    }

    /// A name around a ring, made once.
    ///
    /// # Errors
    /// Fails when nothing tells how to write it, or when there is no font for it.
    pub fn ring(
        &self,
        style: &DefinitionId,
        text: &str,
        shape: RingShape,
    ) -> Result<(ModelSource, Arc<SceneFile>), ShelfError> {
        let source = ModelSource::Ring {
            style: style.clone(),
            text: text.to_owned(),
            shape,
        };
        if let Some(scene) = self.made(&source) {
            return Ok((source, scene));
        }
        let definition = self.lettering_style(style)?;
        let picture = self.letters(style, definition, text)?.draw(text);
        let scene = SceneFile::ring(picture, definition.density, shape);
        Ok(self.keep_made(source, scene))
    }

    /// Width of a text drawn in a style, in units.
    ///
    /// # Errors
    /// Fails when the style does not exist or has no font that can be read.
    pub fn lettering_width(&self, style: &DefinitionId, text: &str) -> Result<f32, ShelfError> {
        let definition = self.lettering_style(style)?;
        let width = self.letters(style, definition, text)?.width(text);
        Ok(width as f32 / definition.density)
    }

    fn lettering_style(&self, style: &DefinitionId) -> Result<&LetteringDefinition, ShelfError> {
        let unknown = || ShelfError::UnknownLettering {
            lettering: style.clone(),
        };
        self.library.letterings.get(style).ok_or_else(unknown)
    }

    /// The letters of the first font of a lettering that has those of a text, or else of the first one that is there.
    fn letters(
        &self,
        style: &DefinitionId,
        definition: &LetteringDefinition,
        text: &str,
    ) -> Result<Arc<Lettering>, ShelfError> {
        let mut first = None;
        for position in 0..definition.fonts.len() {
            let Some(letters) = self.font_letters(style, definition, position)? else {
                continue;
            };
            if letters.has(text) {
                return Ok(letters);
            }
            first.get_or_insert(letters);
        }
        first.ok_or_else(|| ShelfError::MissingFont {
            lettering: style.clone(),
        })
    }

    /// The letters of one font of a lettering when it is there, read once.
    fn font_letters(
        &self,
        style: &DefinitionId,
        definition: &LetteringDefinition,
        position: usize,
    ) -> Result<Option<Arc<Lettering>>, ShelfError> {
        let key = (style.clone(), position);
        if let Some(letters) = self.letterings.lock().get(&key) {
            return Ok(letters.clone());
        }
        let font = &definition.fonts[position];
        let own = definition.style(font);
        let read = match &font.source {
            FontSource::Installed(family) => {
                installed_font(family).and_then(|(file, index)| Lettering::new(file, index, own).ok())
            }
            FontSource::File(file) => {
                let bytes = self.library.assets.read(&AssetReference::whole(file.clone()))?;
                let read = Lettering::new(bytes, 0, own).map_err(|source| ShelfError::Font {
                    file: file.clone(),
                    source,
                })?;
                Some(read)
            }
        };
        let letters = read.map(Arc::new);
        self.letterings.lock().insert(key, letters.clone());
        Ok(letters)
    }

    fn made_once(
        &self,
        source: ModelSource,
        make: impl FnOnce() -> SceneFile,
    ) -> (ModelSource, Arc<SceneFile>) {
        match self.made(&source) {
            Some(scene) => (source, scene),
            None => self.keep_made(source, make()),
        }
    }

    /// Something already made from the pieces of the files.
    fn made(&self, source: &ModelSource) -> Option<Arc<SceneFile>> {
        self.scenes.get(&SceneKey::Made(source.clone()))
    }

    fn keep_made(&self, source: ModelSource, scene: SceneFile) -> (ModelSource, Arc<SceneFile>) {
        let scene = self.keep(SceneKey::Made(source.clone()), scene);
        (source, scene)
    }

    fn keep(&self, key: SceneKey, scene: SceneFile) -> Arc<SceneFile> {
        let size = scene.model.byte_count();
        self.scenes.keep(key, scene, size)
    }

    fn borg_named(&self, id: &DefinitionId) -> Result<&BorgDefinition, ShelfError> {
        self.library
            .borgs
            .get(id)
            .ok_or_else(|| ShelfError::UnknownBorg { borg: id.clone() })
    }

    /// Reads a file of texts, once.
    ///
    /// # Errors
    /// Fails when the file is missing or damaged.
    pub fn texts(&self, asset: &AssetReference) -> Result<Arc<TextFile>, ShelfError> {
        if let Some(texts) = self.texts.lock().get(asset) {
            return Ok(Arc::clone(texts));
        }
        let texts = Arc::new(self.library.assets.decode(asset)?);
        self.texts.lock().insert(asset.clone(), Arc::clone(&texts));
        Ok(texts)
    }
}
