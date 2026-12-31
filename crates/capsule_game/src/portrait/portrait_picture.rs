use capsule_model::texture::{TextureImage, spread_colours};
use capsule_render::device::Picture;

use super::PortraitFrame;

const ALPHA: usize = 3;
/// Pixels around what is seen that have its colours, for the smaller versions of the picture to mix no other one.
const REACH: usize = 16;

/// The part of a picture that is kept, from what has been drawn over black then over white, which tells how much each
/// pixel hides.
pub fn portrait_picture(over_black: &Picture, over_white: &Picture, frame: &PortraitFrame) -> TextureImage {
    let [width, _] = over_black.size.map(|length| length as usize);
    let kept = [frame.kept.x, frame.kept.y].map(|length| length as usize);
    let (black, _) = over_black.pixels.as_chunks::<4>();
    let (white, _) = over_white.pixels.as_chunks::<4>();
    let rows = (frame.corner.y as usize..).take(kept[1]);
    let places = rows.flat_map(|row| {
        let start = row * width + frame.corner.x as usize;
        start..start + kept[0]
    });
    let pixels = places.filter_map(|place| Some(seen_colour(*black.get(place)?, *white.get(place)?)));
    let (colours, alphas): (Vec<_>, Vec<_>) = pixels.unzip();
    let seen = alphas.iter().map(|alpha| *alpha > 0).collect();
    let colours = spread_colours(colours, seen, kept, REACH);
    let pixels = colours.into_iter().zip(alphas);
    let pixels = pixels.flat_map(|([red, green, blue], alpha)| {
        let [red, green, blue] = [red, green, blue].map(|share| (share * f32::from(u8::MAX)).round() as u8);
        [red, green, blue, alpha]
    });
    TextureImage::new(frame.kept.x, frame.kept.y, pixels.collect())
}

/// The colour and the alpha of a pixel, from what it is over black and over white.
fn seen_colour(black: [u8; 4], white: [u8; 4]) -> ([f32; 3], u8) {
    let channels = black.iter().zip(&white).take(ALPHA);
    let seen_through = channels.map(|(black, white)| f32::from(white.saturating_sub(*black)));
    // Something that shines hides nothing of its own colour, and only its other channels tell that it is there.
    let seen_through = seen_through.sum::<f32>() / ALPHA as f32;
    let alpha = u8::MAX - seen_through.round() as u8;
    let [red, green, blue, _] = black;
    let colour = [red, green, blue].map(|channel| {
        if alpha == 0 {
            0.0
        } else {
            (f32::from(channel) / f32::from(alpha)).min(1.0)
        }
    });
    (colour, alpha)
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::PortraitPose;
    use capsule_model::scene::FlatArea;
    use glam::{UVec2, Vec2};

    use super::*;

    #[test]
    fn what_differs_between_black_and_white_is_seen_through() {
        assert_eq!(
            seen_colour([51, 0, 0, 255], [51, 0, 0, 255]),
            ([0.2, 0.0, 0.0], 255)
        );
        assert_eq!(seen_colour([0, 0, 0, 255], [255, 255, 255, 255]), ([0.0; 3], 0));
        let ([red, ..], alpha) = seen_colour([100, 0, 0, 255], [155, 55, 55, 255]);
        assert_eq!(alpha, 200);
        assert!((red - 0.5).abs() < 1e-3, "{red}");
    }

    #[test]
    fn what_shines_is_seen_in_its_colour() {
        let (colour, alpha) = seen_colour([255, 0, 255, 255], [255; 4]);
        assert_eq!((colour, alpha), ([1.0, 0.0, 1.0], 170));
    }

    #[test]
    fn only_the_icon_is_kept() {
        let pose = PortraitPose {
            movement: "idle".to_owned(),
            tick: 0,
            turn: [0.0; 3],
            focus: [0.0; 3],
            distance: 10.0,
            size: 1.0,
            place: [0.0; 2],
            ..PortraitPose::default()
        };
        let icon = FlatArea {
            least: Vec2::new(0.0, -1.0),
            greatest: Vec2::new(2.0, 0.0),
        };
        let frame = PortraitFrame::new(&pose, icon, 1.0).expect("a frame");
        assert_eq!((frame.size, frame.kept), (UVec2::new(4, 2), UVec2::new(2, 1)));
        let drawn = |last: [u8; 4]| Picture {
            size: frame.size.into(),
            pixels: [
                [9; 4],
                [9; 4],
                [9; 4],
                [9; 4],
                [9; 4],
                [9; 4],
                [51, 0, 0, 255],
                last,
            ]
            .concat(),
        };
        let picture = portrait_picture(&drawn([0, 0, 0, 255]), &drawn([255; 4]), &frame);
        assert_eq!((picture.width, picture.height), (2, 1));
        // What is not seen has the colour of what is next to it.
        assert_eq!(picture.pixels, [51, 0, 0, 255, 51, 0, 0, 0]);
    }
}
