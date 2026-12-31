use egui::containers::menu::{MenuButton, MenuConfig};
use egui::{PopupCloseBehavior, Ui};

/// Draws a button that opens a menu in which the player can write, and gives what is done there.
///
/// It stays open until something else is clicked, or until what is chosen in it closes it.
pub fn writing_menu<Done>(ui: &mut Ui, title: &str, show: impl FnOnce(&mut Ui) -> Done) -> Option<Done> {
    let config = MenuConfig::new().close_behavior(PopupCloseBehavior::CloseOnClickOutside);
    let padding = ui.spacing().button_padding;
    let (_, shown) = MenuButton::new(title).config(config).ui(ui, |ui| {
        // A field has the padding of the buttons, which menus have not.
        ui.spacing_mut().button_padding = padding;
        show(ui)
    });
    shown.map(|shown| shown.inner)
}

#[cfg(test)]
mod tests {
    use egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, TextEdit, Vec2};

    use super::*;

    #[test]
    fn a_menu_stays_open_while_its_field_is_clicked() {
        let context = Context::default();
        let mut name = String::new();
        let mut show = |events: Vec<Event>| {
            let mut places = (Rect::NOTHING, None);
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(400.0))),
                events,
                ..RawInput::default()
            };
            let mut output = context.run_ui(input, |ui| {
                let shown =
                    ui.scope(|ui| writing_menu(ui, "new", |ui| ui.add(TextEdit::singleline(&mut name)).rect));
                places = (shown.response.rect, shown.inner);
            });
            output.textures_delta.clear();
            places
        };
        let click = |place: Pos2| {
            let press = |pressed| Event::PointerButton {
                pos: place,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            vec![Event::PointerMoved(place), press(true), press(false)]
        };
        let (button, _) = show(Vec::new());
        show(click(button.center()));
        let (_, field) = show(Vec::new());
        show(click(field.expect("the menu is open").center()));
        show(vec![Event::Text("Mine".to_owned())]);
        let (_, field) = show(Vec::new());
        assert!(field.is_some());
        show(click(Pos2::new(390.0, 390.0)));
        let (_, field) = show(Vec::new());
        assert!(field.is_none());
        assert_eq!(name, "Mine");
    }
}
