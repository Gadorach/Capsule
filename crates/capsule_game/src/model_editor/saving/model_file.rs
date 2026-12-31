use std::path::Path;

use capsule_content::asset::{AssetEdit, AssetError, AssetReference, ChangedFiles, EditFile};
use capsule_content::library::{ContentLibrary, ModelError};
use capsule_content::modification::Modification;
use capsule_model::edit::ModelEdit;
use capsule_model::scene::SceneFile;
use capsule_modelling::document::ModelDocument;

use crate::editor::{EditedMod, EditorError};
use crate::model_editor::catalogue::{ModelEntry, ModelVariant};
use crate::model_editor::opened::read_clips;

/// The mod that is to have the changes of a model.
#[derive(Debug, Clone, Copy)]
pub struct ModelOwner<'a> {
    /// The mod.
    pub receiver: &'a EditedMod,
    /// The folder of the mods of the player.
    pub mods: &'a Path,
}

/// The files of a model, and what the player has already changed in them.
#[derive(Debug, Clone)]
pub struct ModelFile {
    /// The file that is open, then those of the other colours, none being dyed.
    assets: Vec<AssetReference>,
    /// The file of the movements of its body, if it has one.
    clips: Option<AssetReference>,
    /// The model without the changes of the player.
    base: ModelDocument,
    /// The model as it was when it was last written.
    written: ModelDocument,
    /// The mod that has the changes of the model, if there is one.
    holder: Option<EditedMod>,
    /// The one that has those of the movements of its body.
    clip_holder: Option<EditedMod>,
    /// The last model that has been compared with the one that is written, and whether it is the same.
    compared: Option<(ModelDocument, bool)>,
}

impl ModelFile {
    /// Reads one of the files of a model, with what a mod of the player in the folder `mods` changes in it.
    ///
    /// What the mods that come after that one change is left out.
    ///
    /// # Errors
    /// Fails when a file cannot be read, or when some changes were made on another model.
    pub fn read(
        library: &ContentLibrary,
        entry: &ModelEntry,
        variant: usize,
        mods: &Path,
    ) -> Result<Option<Self>, EditorError> {
        let undyed = |variant: &ModelVariant| AssetReference {
            dye: None,
            ..variant.asset.clone()
        };
        let Some(asset) = entry.variants.get(variant).map(undyed) else {
            return Ok(None);
        };
        let OwnedEdits { before, own } = OwnedEdits::of(library, &asset, mods)?;
        let scene: SceneFile = library.model_edited(&asset, &before)?;
        let clips = entry.figure.animations.clone();
        let (named, own_clips) = match &clips {
            None => (Vec::new(), None),
            Some(file) => {
                let edits = OwnedEdits::of(library, file, mods)?;
                let named = read_clips(library, &entry.figure, file, &edits.before)?;
                (named, edits.own)
            }
        };
        let mut base = ModelDocument::open(scene, named);
        entry.figure.clips.give_motions(&mut base);
        let refused = |asset: &AssetReference, owner| {
            let asset = asset.clone();
            move |source| {
                ModelError::from(AssetError::Edit {
                    asset,
                    owner,
                    source: Box::new(source),
                })
            }
        };
        let mut written = base.clone();
        let mut holder = None;
        if let Some((edit, own)) = own {
            written = written.resume(&edit.edit).map_err(refused(&asset, edit.owner))?;
            holder = Some(own);
        }
        let mut clip_holder = None;
        if let Some(((edit, own), file)) = own_clips.zip(clips.as_ref()) {
            written = written
                .resume_clips(&edit.edit)
                .map_err(refused(file, edit.owner))?;
            entry.figure.clips.give_motions(&mut written);
            clip_holder = Some(own);
        }
        let mut assets = vec![asset];
        for other in entry.variants.iter().map(undyed) {
            if !assets.contains(&other) {
                assets.push(other);
            }
        }
        Ok(Some(Self {
            assets,
            clips,
            base,
            written,
            holder,
            clip_holder,
            compared: None,
        }))
    }

    /// The model without the changes of the player.
    pub const fn base(&self) -> &ModelDocument {
        &self.base
    }

    /// The model as it was when it was last written.
    pub const fn written(&self) -> &ModelDocument {
        &self.written
    }

    /// The mod that has the changes, if there is one.
    pub fn owner(&self) -> Option<&EditedMod> {
        self.holders().next()
    }

    /// Whether a model has nothing that is not written.
    pub fn is_written(&mut self, document: &ModelDocument) -> bool {
        match &self.compared {
            Some((compared, is_same)) if compared.is_shared_with(document) => *is_same,
            _ => {
                let is_same = document.is_same(&self.written);
                self.compared = Some((document.clone(), is_same));
                is_same
            }
        }
    }

    /// The mods that have the changes.
    fn holders(&self) -> impl Iterator<Item = &EditedMod> {
        self.holder.iter().chain(&self.clip_holder)
    }

    /// Writes what has been changed in a model into a mod, which takes it from the one that had it.
    ///
    /// The files of the other colours that have the same surfaces are changed too, but for the look of what they had.
    /// The game has the changes at once.
    ///
    /// # Errors
    /// Fails when a file cannot be read or written.
    pub fn write(
        &mut self,
        document: &ModelDocument,
        library: &ContentLibrary,
        owner: ModelOwner,
    ) -> Result<ChangedFiles, EditorError> {
        let (changes, clip_changes) = (document.changes(), document.clip_changes());
        let is_empty = changes.is_none() && clip_changes.is_none();
        let same = self.holders().find(|holder| holder.id() == owner.receiver.id());
        let target = same.unwrap_or(owner.receiver).clone();
        let target = (!is_empty).then_some(target);
        let edits = if changes.is_none() {
            self.assets
                .iter()
                .map(|asset| (asset, ModelEdit::default()))
                .collect()
        } else {
            self.fitting(changes, library, owner.mods)?
        };
        let clip_edits = self.clips.iter().map(|asset| (asset, clip_changes.clone()));
        let mut changed = ChangedFiles::default();
        if let Some(target) = &target {
            target.make()?;
            for (asset, edit) in edits.iter().cloned().chain(clip_edits) {
                let file = EditFile::of(target.assets(), asset);
                if !edit.is_none() || file.sheet().exists() {
                    file.write(&edit)?;
                    changed.add(asset);
                }
            }
        }
        // What another mod had is in this one now, or has gone.
        let before = [
            (&self.holder, self.assets.as_slice()),
            (&self.clip_holder, self.clips.as_slice()),
        ];
        for (holder, assets) in before {
            let Some(holder) = holder.as_ref().filter(|holder| Some(*holder) != target.as_ref()) else {
                continue;
            };
            for asset in assets {
                EditFile::of(holder.assets(), asset).write(&ModelEdit::default())?;
                changed.add(asset);
            }
        }
        let has_model = edits.iter().any(|(_, edit)| !edit.is_none());
        if let Some(target) = &target {
            library.assets.join(target.asset_folder());
        }
        self.holder = target.clone().filter(|_| has_model);
        self.clip_holder = target.filter(|_| !clip_changes.is_none());
        self.written = document.clone();
        self.compared = None;
        Ok(changed)
    }

    /// What each file is to have, those whose surfaces are not the ones the changes were made on being left out.
    ///
    /// The materials and the images of the files of the other colours keep the look the player has given them.
    fn fitting(
        &self,
        changes: ModelEdit,
        library: &ContentLibrary,
        mods: &Path,
    ) -> Result<Vec<(&AssetReference, ModelEdit)>, EditorError> {
        let mut fitting = Vec::with_capacity(self.assets.len());
        for asset in self.assets.iter().skip(1) {
            let OwnedEdits { before, own } = OwnedEdits::of(library, asset, mods)?;
            let scene: SceneFile = library.model_edited(asset, &before)?;
            let look = own.map(|(own, _)| own.edit.look).unwrap_or_default();
            let mut edit = changes.clone();
            edit.look.materials = look.materials;
            edit.look.images = look.images;
            if edit.check(&scene).is_err() {
                edit.look.materials.clear();
                edit.look.images.clear();
            }
            if edit.check(&scene).is_ok() {
                fitting.push((asset, edit));
            }
        }
        fitting.extend(self.assets.first().map(|asset| (asset, changes)));
        Ok(fitting)
    }
}

/// What the mods change in a file, those of the player being apart.
#[derive(Debug)]
struct OwnedEdits {
    /// The changes that come before those of the player.
    before: Vec<AssetEdit>,
    /// The changes of the last mod of the player that has some, with this mod.
    own: Option<(AssetEdit, EditedMod)>,
}

impl OwnedEdits {
    fn of(library: &ContentLibrary, asset: &AssetReference, mods: &Path) -> Result<Self, EditorError> {
        let mut before = library.assets.edits(asset)?;
        let folders = library.assets.folders();
        let folder_of = |edit: &AssetEdit| {
            let mut own = folders.iter().filter(|folder| folder.owner == edit.owner);
            own.find_map(|folder| {
                folder
                    .folder
                    .on_disk()
                    .filter(|path| path.starts_with(mods))?
                    .parent()
            })
        };
        let own = before.iter().enumerate().rev();
        let own = own.filter_map(|(position, edit)| Some((position, folder_of(edit)?.to_owned())));
        let Some((position, folder)) = own.into_iter().next() else {
            return Ok(Self { before, own: None });
        };
        let found = Modification::find(mods)?.into_iter();
        let holder = found.into_iter().find(|found| found.folder == folder);
        before.truncate(position + 1);
        let own = before.pop().zip(holder.map(EditedMod::of));
        Ok(Self { before, own })
    }
}
