use egui::{Image, ScrollArea, Ui, Vec2};

use super::{EditDraft, EditorQuestion, PictureShelf, ShelvedPicture};
use crate::interface::InterfaceTexts;
use crate::screen::{PictureName, PieceName};

/// Longest side of a picture in the panel, in points.
const PICTURE_SIDE: f32 = 72.0;
const LIST_HEIGHT: f32 = 260.0;
const RESTORE: &str = "\u{d7}";

/// The pictures of a piece, which others can take the place of.
#[derive(Debug, Clone, Copy)]
pub struct PicturesPanel<'a> {
    /// The texts.
    pub texts: &'a InterfaceTexts,
    /// The piece.
    pub piece: &'a PieceName,
}

/// What the player asks for a picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PicturesRequest {
    /// Choose a file or a folder.
    Ask(EditorQuestion),
    /// Show the one of the disc again.
    Restore(PictureName),
}

impl PicturesPanel<'_> {
    /// Draws the pictures.
    pub fn show(&self, ui: &mut Ui, shelf: &mut PictureShelf, draft: &EditDraft) -> Option<PicturesRequest> {
        let file = &self.piece.file;
        let positions = shelf.pictures_of(self.piece);
        if positions.is_empty() {
            return None;
        }
        let list = ScrollArea::vertical().id_salt("pictures").max_height(LIST_HEIGHT);
        let request = list.show(ui, |ui| {
            let mut request = None;
            for position in positions {
                let name = PictureName {
                    file: file.clone(),
                    position,
                };
                if let Some(picture) = shelf.picture(&name, draft) {
                    request = self.show_picture(ui, shelf, name, &picture).or(request);
                }
            }
            request
        });
        let whole_file = ui.horizontal(|ui| {
            if ui.button(self.texts.interface("export_all")).clicked() {
                return Some(EditorQuestion::Copies(file.clone()));
            }
            let imports = ui.button(self.texts.interface("import_folder"));
            imports
                .clicked()
                .then(|| EditorQuestion::NewPictures(file.clone()))
        });
        request.inner.or(whole_file.inner.map(PicturesRequest::Ask))
    }

    fn show_picture(
        &self,
        ui: &mut Ui,
        shelf: &mut PictureShelf,
        name: PictureName,
        picture: &ShelvedPicture,
    ) -> Option<PicturesRequest> {
        let row = ui.horizontal(|ui| {
            let small = shelf.thumbnail(ui.ctx(), &name, &picture.shown);
            ui.add(Image::new(small).max_size(Vec2::splat(PICTURE_SIDE)));
            let column = ui.vertical(|ui| {
                ui.label(size_label(picture));
                let buttons = ui.horizontal(|ui| {
                    if ui.button(self.texts.interface("replace")).clicked() {
                        return Some(PicturesRequest::Ask(EditorQuestion::NewPicture(name.clone())));
                    }
                    if ui.button(self.texts.interface("export")).clicked() {
                        return Some(PicturesRequest::Ask(EditorQuestion::Copy(name.clone())));
                    }
                    let restores = picture.is_replaced() && ui.button(RESTORE).clicked();
                    restores.then_some(PicturesRequest::Restore(name))
                });
                buttons.inner
            });
            column.inner
        });
        row.inner
    }
}

/// The size of a picture, after the one of the disc when it is not the same.
fn size_label(picture: &ShelvedPicture) -> String {
    let [original, shown] = [&picture.original, &picture.shown].map(|picture| {
        let (width, height) = (picture.width, picture.height);
        format!("{width} \u{d7} {height}")
    });
    if picture.is_replaced() {
        format!("{original} \u{2192} {shown}")
    } else {
        original
    }
}
