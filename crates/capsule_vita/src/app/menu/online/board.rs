//! window_frame.rhai, window_sheet.rhai and online_lines.rhai, in Vita
//! pixels. Keep the two account actions closed until a relay is available.
use super::*;
use crate::render::{Colour, screen::Pieces};
use capsule_model::{
    scene::SceneFile,
    source::{Decode, SourceFile},
};

const INK: Colour = [4, 18, 36, 255];
const EDGE: Colour = [28, 128, 199, 255];
const RULE: Colour = [4, 15, 31, 255];
const SUN: Colour = [252, 220, 32, 255];
const STEEL: Colour = [199, 204, 224, 255];

pub(in crate::app::menu) struct Board {
    shapes: Pieces,
    tick: u32,
    #[cfg(all(vita_debugger, feature = "server-test"))]
    pub(super) server_test: bool,
}

impl Board {
    pub(in crate::app::menu) fn new() -> Result<Self> {
        let shapes = SceneFile::decode(&SourceFile::alone(include_bytes!(
            "../../../../../../content/assets/window_shapes.glb"
        )))?;
        ensure!(shapes.pieces.len() >= 8, "Online window shapes");
        Ok(Self {
            shapes: Pieces::new(shapes, |i| usize::from(i >= 4)),
            tick: 0,
            #[cfg(all(vita_debugger, feature = "server-test"))]
            server_test: Path::new(TEST_ADDRESS).is_file(),
        })
    }

    fn globe(&self, small: bool) {
        let (x, y, size, speed, colour) = if small {
            (34., 27., 18., 0.8, [0.96, 0.48, 0.11, 1.])
        } else {
            (
                960. * 480. / 544. - 150.,
                350.,
                215.,
                0.12,
                [0.085, 0.41, 0.52, 1.],
            )
        };
        let camera = opengl::perspective(30f32.to_radians(), ASPECT, 1., 2000.);
        let place = Affine3A::from_translation(Vec3::new(x - 240. * ASPECT, 240. - y, -895.692))
            * Affine3A::from_scale(Vec3::splat(size));
        let lean = Affine3A::from_rotation_z(-20f32.to_radians())
            * Affine3A::from_rotation_x(14f32.to_radians())
            * Affine3A::from_rotation_y((self.tick as f32 * speed).to_radians());
        self.shapes
            .paint(4 + usize::from(small), 0, place * lean, camera, false, colour);
        self.shapes
            .paint(6 + usize::from(small), 0, place, camera, false, colour);
    }

    pub(in crate::app::menu) fn draw(&mut self, ui: &mut Ui, row: usize) {
        self.tick = (self.tick + 1) % 9000;
        ui.begin();
        ui.gradient([13, 87, 115, 255], [5, 23, 46, 255]);
        ui.rect([0., 0., 960., 62.], RULE);
        ui.rect([0., 60., 960., 3.], EDGE);
        ui.overlay([0; 4]);
        self.globe(false);
        self.globe(true);
        ui.text(68., 7., 44., "ONLINE", SUN);
        ui.text(847., 16., 27., "OFFLINE", WHITE);

        let height = bounds(BACK)[1] + 40. + 17. - 88.;
        ui.rounded([291., 87., 378., height + 10.], 13., RULE);
        ui.rounded([292., 84., 376., height + 8.], 12., EDGE);
        ui.rounded([296., 88., 368., height], 8., [6, 28, 52, 255]);
        for x in [303., 657.] {
            for y in [95., 81. + height] {
                ui.rounded([x - 6., y - 6., 12., 12.], 6., INK);
                ui.rounded([x - 5., y - 5., 10., 10.], 5., STEEL);
                let centre = glam::Vec2::new(x, y);
                let d = glam::Vec2::new(2.7, if (x < 480.) == (y < 120.) { 1. } else { -1. });
                for v in [d, d.perp()] {
                    ui.line(centre - v, centre + v, 1.5, INK);
                }
            }
        }
        for (y, text) in [(106., "SIGN IN"), (147., "CREATE AN ACCOUNT")] {
            ui.rounded([337., y, 286., 31.], 15., [28, 74, 102, 255]);
            ui.centred(480., y + 3., 23., text, [122, 168, 194, 255]);
        }
        ui.centred(480., 184., 21., "Online play is unavailable on Vita.", WHITE);
        #[cfg(any(vita_debugger, feature = "preview"))]
        ui.centred(480., 218., 24., "LOCAL ROOM CHECKS", SUN);
        for i in 0..=BACK {
            let [x, y, w, _] = bounds(i);
            if row == i {
                ui.rounded([x - 3., y, w + 6., 39.], 19., WHITE);
            }
            ui.rounded([x, y + 6., w, 30.], 15., [20, 122, 66, 255]);
            ui.rounded([x, y + 3., w, 30.], 15., [46, 201, 115, 255]);
            #[cfg(any(vita_debugger, feature = "preview"))]
            let label = CHECKS.get(i).map_or("Back", |entry| entry.0);
            #[cfg(not(any(vita_debugger, feature = "preview")))]
            let label = "Back";
            ui.centred(480., y + 6., 23., label, INK);
        }
        #[cfg(any(vita_debugger, feature = "preview"))]
        let hint = CHECKS.get(row).map_or("Return to the desk.", |entry| entry.1);
        #[cfg(not(any(vita_debugger, feature = "preview")))]
        let hint = "Return to the desk.";
        ui.rounded([268., 460., 424., 34.], 17., EDGE);
        ui.rounded([270., 462., 420., 30.], 15., [240, 236, 207, 255]);
        ui.centred(480., 466., 22., hint, INK);
        ui.rect([0., 504., 960., 40.], RULE);
        for (x, key, word) in [(20., "CROSS", "Choose"), (156., "CIRCLE", "Back")] {
            ui.rounded([x, 513., 60., 22.], 5., STEEL);
            ui.centred(x + 30., 514., 18., key, INK);
            ui.text(x + 67., 512., 22., word, WHITE);
        }
        #[cfg(any(vita_debugger, feature = "preview"))]
        if row < 2 {
            ui.rounded([277., 513., 68., 22.], 5., STEEL);
            ui.centred(311., 514., 18., "SQUARE", INK);
            ui.text(352., 512., 22., "Play against a simulated controller", WHITE);
        }
        #[cfg(all(vita_debugger, feature = "server-test"))]
        if self.server_test {
            ui.rounded([724., 513., 88., 22.], 5., STEEL);
            ui.centred(768., 514., 18., "TRIANGLE", INK);
            ui.text(819., 512., 22., "Server test", WHITE);
        }
    }
}
