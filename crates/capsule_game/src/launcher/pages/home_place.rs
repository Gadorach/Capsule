use egui::{Align2, Pos2, Rect, Vec2};

use crate::launcher::drawing::Brush;

/// Where the name of the game and what the player can do are on the first page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HomePlace {
    /// The name of the game.
    pub logo: Rect,
    /// What is under it.
    pub column: Rect,
    /// How far what is under it goes to leave the window, by the nearest side.
    pub way_out: Vec2,
}

impl HomePlace {
    /// Puts the buttons and what is over them under the name of the game, given how high they are together.
    pub fn new(brush: Brush, height: f32) -> Self {
        let sizes = &brush.look.sizes;
        let window = brush.window();
        let logo = logo(brush, window);
        let room = window.with_max_y(window.bottom() - sizes.footer.height);
        let room = room.shrink(sizes.home.margin);
        let size = Vec2::new(sizes.home.width, height);
        let column = if is_high(window) {
            // The buttons stay where they are when the next version comes under them.
            let update = sizes.update.gap + sizes.update.height;
            Align2::CENTER_BOTTOM.align_size_within_rect(size, room.with_max_y(room.bottom() - update))
        } else {
            Align2::LEFT_CENTER.align_size_within_rect(size, room)
        };
        let lower = (logo.bottom() + sizes.logo.gap - column.top()).max(0.0);
        let column = column.translate(Vec2::new(0.0, lower));
        Self {
            logo,
            column,
            way_out: if is_high(window) {
                Vec2::new(0.0, window.bottom() - column.top())
            } else {
                Vec2::new(-column.right(), 0.0)
            },
        }
    }
}

/// Where the name of the game is in a window: that of the room, which is measured with the picture of the game.
fn logo(brush: Brush, window: Rect) -> Rect {
    let sizes = brush.look.sizes.logo;
    let [width, height] = sizes.picture;
    let unit = (window.width() / width).min(window.height() / height);
    let picture = &brush.look.logo;
    let size = |width: f32| Vec2::new(width, width * picture.height as f32 / picture.width as f32) * unit;
    if is_high(window) {
        let middle = window.height() * sizes.high.middle - sizes.high.over * unit;
        Rect::from_center_size(Pos2::new(window.center().x, middle), size(sizes.high.width))
    } else {
        let corner = Pos2::new(sizes.wide.left, sizes.wide.top) * unit;
        Rect::from_min_size(corner, size(sizes.wide.width))
    }
}

fn is_high(window: Rect) -> bool {
    window.height() > window.width()
}
