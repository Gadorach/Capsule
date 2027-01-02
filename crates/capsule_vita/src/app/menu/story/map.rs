//! Town camera and separation of the map pieces, following campaign_map.
use super::*;
use std::sync::LazyLock;

#[derive(PartialEq, Clone, Copy)]
pub(super) enum Answer {
    Back,
    Save,
    Leave,
    Quit,
}

impl Map {
    // The map clock stops while the pause board unfolds and the cursor turns.
    pub(super) fn pause(
        &self,
        game: &Game,
        s: &Campaign,
        pad: &mut Pad,
        ui: &mut Ui,
        audio: &mut Audio<'_>,
    ) -> Answer {
        let mut repeat = Repeat::default();
        let mut row = 0;
        let mut accepted = None;
        audio.sound(122);
        for tick in 1u32.. {
            pad.read();
            let b = pad.pressed | repeat.read(pad);
            if b & QUIT != 0 {
                return Answer::Quit;
            }
            if let Some(at) = accepted {
                if tick - at > 30 {
                    return [Answer::Back, Answer::Save, Answer::Leave][row];
                }
            } else if tick > 16 {
                if b & (START | CIRCLE) != 0 {
                    audio.sound(123);
                    return Answer::Back;
                }
                if b & CROSS != 0 {
                    accepted = Some(tick);
                    audio.sound(122);
                } else if b & (UP | DOWN) != 0 {
                    row = wrap(row, if b & DOWN != 0 { 1 } else { -1 }, 3);
                    audio.sound(119);
                }
            }
            ui.begin();
            self.draw_pause(game, s, ui, tick, row, accepted);
            ui.finish();
        }
        Answer::Back
    }
    pub(super) fn draw_pause(
        &self,
        game: &Game,
        s: &Campaign,
        ui: &mut Ui,
        tick: u32,
        row: usize,
        accepted: Option<u32>,
    ) {
        self.draw(game, s, self.flight.count, ui);
        ui.veil([0, 8, 20, (78 * tick.min(16) / 16) as u8]);
        let camera = opengl::perspective(30f32.to_radians(), ASPECT, 1., 3000.);
        self.art.draw(
            101,
            0,
            at(0., 0., -200.) * self.pause_motion[tick.min(20) as usize],
            camera,
            false,
        );
        if tick >= 5 {
            let y = 7.5 - 7.5 * row as f32;
            self.art.draw(102, 0, at(0., y, -199.5), camera, false);
            self.art.draw(
                103,
                0,
                at(-16.5, y, -199.) * Affine3A::from_rotation_z(-1.40625f32.to_radians() * tick as f32),
                camera,
                false,
            );
            for (i, id) in [104, 106, 105].into_iter().enumerate() {
                let key = if row != i {
                    2
                } else {
                    usize::from(accepted.is_some_and(|t| (tick - t) / 4 % 2 == 1))
                };
                self.art
                    .draw(id, key, at(3.5, 7.5 - 7.5 * i as f32, -198.5), camera, false);
            }
        }
        ui.rect([0., 497., 960., 47.], [8, 18, 40, 255]);
        ui.centred(
            480.,
            505.,
            25.,
            "Up / Down   Choose       Cross   Accept       Circle   Back",
            WHITE,
        );
    }
}

// A normal visit starts with the active location. Replay always opens
// the cleared-mission list. The live campaign can also have a choice
// between unfinished missions, but only after asking for the briefing.
#[derive(Clone, Copy)]
pub(super) enum Visit {
    Active,
    Choose(List),
}
impl Visit {
    pub fn enter(replay: bool) -> Self {
        if replay {
            Self::Choose(List::default())
        } else {
            Self::Active
        }
    }

    pub fn needs_choice(self, count: usize) -> bool {
        matches!(self, Self::Active) && count > 1
    }
}

#[derive(Default, Clone, Copy)]
pub(super) struct List {
    pub first: usize,
    pub row: usize,
}
impl List {
    pub fn change(&mut self, b: u32, count: usize) -> bool {
        if count < 2 {
            return false;
        }
        let old = self.row;
        let last = count - 1;
        self.row = match b {
            _ if b & DOWN != 0 => wrap(old, 1, count),
            _ if b & UP != 0 => wrap(old, -1, count),
            _ if b & RIGHT != 0 => {
                if old == last {
                    0
                } else {
                    (old + 5).min(last)
                }
            }
            _ if b & LEFT != 0 => {
                if old == 0 {
                    last
                } else {
                    old.saturating_sub(5)
                }
            }
            _ => return false,
        };
        if b & RIGHT != 0 {
            self.first = (self.first + 5).min(count.saturating_sub(5));
        }
        if b & LEFT != 0 {
            self.first = self.first.saturating_sub(5);
        }
        self.first = self.first.clamp(self.row.saturating_sub(4), self.row);
        old != self.row
    }
}

// Capsule's screen moves use the accumulated area of a 64-step bell curve.
pub(in crate::app::menu) fn eased(tick: u32, ticks: u32) -> f32 {
    static CURVE: LazyLock<[f32; 65]> = LazyLock::new(|| {
        let mut a = [0.; 65];
        for i in 0..64 {
            let d = (i as f32 - 32.) / 9.;
            a[i + 1] = a[i] + (-0.5 * d * d).exp();
        }
        a.map(|v| v / a[64])
    });
    if tick >= ticks {
        1.
    } else {
        CURVE[(64 / ticks * tick) as usize]
    }
}

#[derive(Deserialize)]
pub(super) struct Layout {
    pub places: Vec<Place>,
    camera: Camera,
    pub ticks: u32,
    push: f32,
    pub pulse: f32,
    pub ring_height: f32,
    pub looks: Vec<f32>,
    pub ring_looks: Vec<f32>,
    pub chaos: Chaos,
    #[serde(skip)]
    views: Vec<Vec3>,
}
#[derive(Deserialize)]
pub(super) struct Chaos {
    pub turn: f32,
    pub arenas: Vec<i64>,
    pub piece: usize,
}
#[derive(Deserialize)]
pub(super) struct Place {
    pub piece: usize,
    pub position: [f32; 3],
    pub ring: i32,
    pub cursor: i32,
    pub zone: usize,
    pub turn: f32,
    pub is_seen: Option<bool>,
    pub chaos: [f32; 3],
    pub has_signs: bool,
    stays_near: Option<usize>,
    #[serde(default)]
    stays: bool,
    anchor: Option<usize>,
}
#[derive(Deserialize)]
struct Camera {
    zones: Vec<Zone>,
    ticks: u32,
    field_of_view: f32,
    turn_share: f32,
    move_share: f32,
    inside_distance: f32,
    player_pitch: f32,
    player_yaw: f32,
    arenas: std::collections::BTreeMap<String, Arena>,
}
#[derive(Deserialize)]
struct Arena {
    place: usize,
    distance: Option<f32>,
    zone: Option<usize>,
}
#[derive(Deserialize, Clone, Copy)]
struct Zone {
    focus: [f32; 3],
    pitch: f32,
    yaw: f32,
    distance: f32,
}

impl Layout {
    pub fn load(game: &Game, settings: &toml::Table) -> Result<Self> {
        let mut layout: Self = settings["values"]["map"].clone().try_into()?;
        for row in &game.table("map_views")?.rows {
            let xyz: [f32; 3] = row["focus"].clone().try_into()?;
            layout.views.push(xyz.into());
        }
        ensure!(layout.views.len() >= layout.places.len(), "Map views missing");
        Ok(layout)
    }
    fn target(&self, place: usize, arena: Option<i64>, inside: bool) -> Zone {
        let config = &self.camera;
        let mut target = config.zones[self.places[place].zone];
        if inside {
            let other = arena.and_then(|a| config.arenas.get(&a.to_string()));
            target.focus = self.views[other.map_or(place, |a| a.place)].into();
            target.distance = other.and_then(|a| a.distance).unwrap_or(config.inside_distance);
            if let Some(zone) = other.and_then(|a| a.zone) {
                target.pitch = config.zones[zone].pitch;
                target.yaw = config.zones[zone].yaw;
            }
        }
        target
    }
    pub fn position(&self, current: usize, i: usize, depth: f32) -> Option<Vec3> {
        let p = &self.places[i];
        let mut pos = Vec3::from(p.position);
        if i != current && !p.stays && p.stays_near != Some(current) {
            if depth >= 1. {
                return None;
            }
            let anchor = Vec3::from(self.places[p.anchor.unwrap_or(i)].position);
            let centre = Vec3::from(self.places[current].position);
            pos += (anchor - centre).with_y(0.) * self.push * depth;
        }
        Some(pos)
    }
}

#[derive(Clone, Copy)]
struct View {
    eye: Vec3,
    focus: Vec3,
}
impl View {
    fn at(z: Zone) -> Self {
        let focus = z.focus.into();
        let yaw = z.yaw.to_radians();
        let eye = focus + Vec3::new(yaw.sin(), z.pitch.to_radians().sin(), yaw.cos()) * z.distance;
        Self { focus, eye }
    }
    fn towards(self, target: Self, amount: f32) -> Self {
        Self {
            eye: self.eye.lerp(target.eye, amount),
            focus: self.focus.lerp(target.focus, amount),
        }
    }
}

pub(super) struct Flight {
    pub inside: bool,
    pub depth: f32,
    pub arena: Option<i64>,
    pub count: u32,
    start: View,
    seen: View,
    pitch: f32,
    yaw: f32,
    distance: f32,
    elapsed: u32,
    transition: u32,
}
impl Flight {
    pub fn new(layout: &Layout, place: usize, arena: Option<i64>, inside: bool) -> Self {
        let target = layout.target(place, arena, inside);
        let seen = View::at(target);
        Self {
            start: seen,
            seen,
            inside,
            depth: if inside { 1. } else { 0. },
            pitch: target.pitch,
            yaw: target.yaw,
            distance: target.distance,
            elapsed: layout.camera.ticks,
            transition: layout.ticks,
            count: 0,
            arena,
        }
    }
    pub fn begin(&mut self, inside: bool, arena: Option<i64>) {
        self.inside = inside;
        self.arena = arena;
        self.transition = 0;
        self.elapsed = 0;
        self.start = self.seen;
    }
    pub fn step(&mut self, layout: &Layout, place: usize, look: [u8; 2]) {
        let cfg = &layout.camera;
        self.count = self.count.wrapping_add(1);
        let moving = self.transition < layout.ticks;
        self.transition = (self.transition + 1).min(layout.ticks);
        let depth = eased(self.transition, layout.ticks);
        self.depth = if self.inside { depth } else { 1. - depth };
        let mut target = layout.target(place, self.arena, self.inside);
        if self.inside && !moving {
            let turn = stick(look[0], look[1]);
            self.pitch += turn.y * cfg.player_pitch;
            self.yaw -= turn.x * cfg.player_yaw;
        }
        if !self.inside && self.elapsed == cfg.ticks && target.distance != self.distance {
            self.start = self.seen;
            self.elapsed = 0;
        }
        self.distance = target.distance;
        self.pitch += (target.pitch - self.pitch) * cfg.turn_share;
        self.yaw += (target.yaw - self.yaw) * cfg.turn_share;
        target.pitch = self.pitch;
        target.yaw = self.yaw;
        let goal = View::at(target);
        self.seen = if self.elapsed < cfg.ticks {
            self.elapsed += 1;
            self.start.towards(goal, eased(self.elapsed, cfg.ticks))
        } else {
            self.seen.towards(goal, cfg.move_share)
        };
    }
    pub fn matrix(&self, layout: &Layout) -> Mat4 {
        opengl::perspective(layout.camera.field_of_view.to_radians(), ASPECT, 100., 60000.)
            * view::look_at_mat4(self.seen.eye, self.seen.focus, Vec3::Y)
    }
    pub fn billboard(&self, point: Vec3) -> Affine3A {
        let mut orientation =
            Affine3A::from_mat4(view::look_at_mat4(self.seen.eye, self.seen.focus, Vec3::Y)).inverse();
        orientation.translation = point.into();
        orientation
    }
    pub fn shadow(&self) -> (Affine3A, usize) {
        let at = self.seen.eye + (self.seen.focus - self.seen.eye).normalize_or_zero() * 30000.;
        let theta = self.count as f32 * 0.0261734;
        let size = Vec3::new(1. + 0.25 * theta.cos(), 1. + 0.25 * theta.sin(), 1.) * 1.1767;
        (
            self.billboard(at) * Affine3A::from_scale(size),
            ((self.count % 120) * 16 / 120) as usize,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_replay_starts_with_a_selector() {
        let active = Visit::enter(false);
        assert!(matches!(active, Visit::Active));
        assert!(!active.needs_choice(1));
        assert!(active.needs_choice(2));
        let replay = Visit::enter(true);
        assert!(matches!(replay, Visit::Choose(_)));
        assert!(!replay.needs_choice(2));
    }
    #[test]
    fn partial_pages_clamp_before_wrapping() {
        let mut list = List::default();
        for (button, row, first) in [
            (RIGHT, 5, 3),
            (RIGHT, 7, 3),
            (RIGHT, 0, 0),
            (LEFT, 7, 3),
            (LEFT, 2, 0),
            (UP, 1, 0),
            (UP, 0, 0),
            (UP, 7, 3),
            (DOWN, 0, 0),
        ] {
            assert!(list.change(button, 8));
            assert_eq!((list.row, list.first), (row, first));
        }
        assert!(!list.change(DOWN, 1));
    }
    fn layout() -> Result<Layout> {
        let data: toml::Table = toml::from_str(include_str!(
            "../../../../../../content/definitions/screens/campaign.toml"
        ))?;
        let mut layout: Layout = data["values"]["map"].clone().try_into()?;
        layout.views = layout.places.iter().map(|p| p.position.into()).collect();
        Ok(layout)
    }
    #[test]
    fn enter_and_return_keep_the_selected_place_and_its_neighbours() -> Result<()> {
        let map = layout()?;
        let mut f = Flight::new(&map, 5, None, false);
        let outside = f.seen.eye;
        f.begin(true, Some(5));
        for _ in 0..32 {
            let previous = f.depth;
            f.step(&map, 5, [128; 2]);
            assert!(f.depth > previous && f.matrix(&map).is_finite());
        }
        assert_eq!(f.depth, 1.);
        assert_eq!(f.seen.focus, map.views[5]);
        assert!(map.position(5, 0, 1.).is_none());
        assert!(map.position(5, 11, 1.).is_some());
        assert!(map.position(13, 9, 1.).is_some());
        let eye = f.seen.eye;
        for _ in 0..18 {
            f.step(&map, 5, [255, 0]);
        }
        assert!(f.seen.eye.distance(eye) > 100.);
        f.begin(false, None);
        for _ in 0..125 {
            f.step(&map, 5, [255, 0]);
        }
        assert_eq!(f.depth, 0.);
        assert!(outside.distance(f.seen.eye) < 0.1);
        Ok(())
    }
    #[test]
    fn special_arena_views_override_the_cursor() -> Result<()> {
        let map = layout()?;
        let a = map.target(7, Some(13), true);
        assert_eq!(a.focus, map.places[11].position);
        assert!((a.distance - 3535.534).abs() < 0.01);
        let b = map.target(9, Some(15), true);
        assert_eq!(b.focus, map.places[13].position);
        assert_eq!(b.yaw, map.camera.zones[2].yaw);
        Ok(())
    }
}
