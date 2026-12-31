use toml::{Table, Value};

use super::carried::Carried;
use super::{FieldMeaning, LayoutField, OtherProjectile};
use crate::import::borg_statistics::DEGREES_PER_UNIT;
use crate::import::joint_axis::joint_axis;
use crate::import::sequence_names::{common_swing_name, joined_swing_name, swing_name};
use crate::layer::merge;

/// Mark of a piece of the file of the model of the borg.
const OWN_PIECE: i64 = 0x4000;
/// Marks of a piece of the scene every borg shares.
const SHARED_PIECES: i64 = 0xc000;
/// Number of axes of something, and that an angle can be around.
const AXES: usize = 3;
/// Mark of an axis that is reversed.
const REVERSED_AXIS: i64 = 0x80;
const PATH_SEPARATOR: char = '.';
/// Turns that put the axes of a projectile along its way and its height, by the number of the pair of axes:
/// X and Y, X and Z, Y and X, Y and Z, Z and X, Z and Y.
const BASIS_TURNS: [[f64; 3]; 6] = [
    [0.0, -90.0, 0.0],
    [-90.0, 0.0, -90.0],
    [0.0, 90.0, 90.0],
    [-90.0, 0.0, 180.0],
    [0.0, 0.0, 90.0],
    [0.0, 0.0, 0.0],
];
/// Tables of a definition, and their fields.
const HOMING: &str = "homing";
const HOMING_DELAY: &str = "delay";
const HOMING_PERIOD: &str = "period";
const HOMING_SURFACE: &str = "releases_at_surface";
const PIECE: &str = "piece";
const PIECE_SCENE: &str = "scene";

/// The definition of a projectile, or of a part of a borg, that is being read.
pub(super) struct Draft<'a> {
    definition: Table,
    /// The scene every borg shares.
    scene: &'a Value,
    /// Other projectiles it refers to.
    others: Vec<OtherProjectile>,
    /// Axes to reverse once everything is read.
    reversed: Vec<String>,
    /// Whether it does not follow its target at all.
    goes_straight: bool,
    carried: Carried,
}

impl<'a> Draft<'a> {
    /// Starts with what no record tells.
    pub(super) const fn new(constants: Table, scene: &'a Value, carried: Carried) -> Self {
        Self {
            definition: constants,
            scene,
            others: Vec::new(),
            reversed: Vec::new(),
            goes_straight: false,
            carried,
        }
    }

    /// Writes what has been read in a field.
    pub(super) fn write(&mut self, field: &LayoutField, value: Value) {
        let path = field.name.as_str();
        let whole = value.as_integer().unwrap_or_default();
        if field.none.is_some() && value.as_integer() == field.none {
            return;
        }
        match &field.means {
            FieldMeaning::Number => self.insert(path, scaled(value, field.scale)),
            FieldMeaning::Optional => {
                if whole >= 0 {
                    self.insert(path, value);
                }
            }
            FieldMeaning::Truth => self.insert(path, Value::Boolean(whole != 0)),
            FieldMeaning::Uniform => {
                let number = scaled(value, field.scale);
                self.insert(path, Value::Array(vec![number; AXES]));
            }
            FieldMeaning::Among(texts) => {
                let position = usize::try_from(whole).ok();
                let text = position.and_then(|position| texts.get(position)).or(texts.last());
                if let Some(text) = text {
                    self.insert(path, text.as_str().into());
                }
            }
            FieldMeaning::Angle => self.insert(path, in_degrees(&value)),
            &FieldMeaning::AngleAround(axis) => {
                let mut angles = self.angles(path);
                if let Some(angle) = angles.get_mut(axis) {
                    *angle = degrees(whole);
                }
                self.insert(path, list(angles));
            }
            FieldMeaning::Cosine => {
                let cosine = value.as_float().unwrap_or_default();
                self.insert(path, Value::Float(libm::acos(cosine).to_degrees()));
            }
            FieldMeaning::Axis => self.write_axis(path, whole, false),
            FieldMeaning::SignedAxis => {
                self.write_axis(path, whole & !REVERSED_AXIS, whole & REVERSED_AXIS != 0);
            }
            FieldMeaning::TurnedAxis(number) => {
                if let (Some(axis), Some(angles)) = (joint_axis(*number, false), value.as_array()) {
                    let angles = angles.iter().map(|angle| angle.as_integer().unwrap_or_default());
                    self.insert(path, list(turned(axis.map(f64::from), angles.map(degrees))));
                }
            }
            FieldMeaning::Direction => {
                if let Some(angles) = value.as_array() {
                    let angles = angles.iter().map(|angle| angle.as_integer().unwrap_or_default());
                    self.insert(path, list(direction_after(angles.map(degrees))));
                }
            }
            FieldMeaning::Reversal => {
                if whole != 0 {
                    self.reversed.push(path.to_owned());
                }
            }
            FieldMeaning::Basis => {
                let turn = usize::try_from(whole)
                    .ok()
                    .and_then(|number| BASIS_TURNS.get(number));
                self.insert(path, list(turn.copied().unwrap_or_default()));
            }
            FieldMeaning::HomingPeriod => {
                self.goes_straight |= whole == 0;
                for field in [HOMING_DELAY, HOMING_PERIOD] {
                    let path = format!("{HOMING}{PATH_SEPARATOR}{field}");
                    self.insert(&path, Value::Integer(whole));
                }
                // The distance to a target stops at its surface unless the content tells otherwise.
                let homing = self.definition.get_mut(HOMING).and_then(Value::as_table_mut);
                if let Some(homing) = homing {
                    let at_surface = Value::Boolean(true);
                    homing.entry(HOMING_SURFACE).or_insert(at_surface);
                }
            }
            &FieldMeaning::SharingBits(last) => {
                let sharing = (1..=last).filter(|number| number & whole != 0);
                self.insert(path, Value::Array(sharing.map(Value::Integer).collect()));
            }
            FieldMeaning::Piece => self.write_piece(path, whole & !OWN_PIECE, whole & OWN_PIECE == 0),
            FieldMeaning::SharedPiece => {
                self.write_piece(path, whole & !SHARED_PIECES, whole & SHARED_PIECES != 0);
            }
            FieldMeaning::Swing => {
                let numbers = value
                    .as_array()
                    .map_or(std::slice::from_ref(&value), Vec::as_slice);
                let numbers = numbers.iter().filter_map(Value::as_integer);
                let numbers = numbers.filter_map(|number| usize::try_from(number).ok());
                let names: Vec<_> = numbers.map(swing_name).collect();
                if !names.is_empty() {
                    self.insert(path, joined_swing_name(&names).into());
                }
            }
            FieldMeaning::CommonSwing => {
                if let Ok(number) = usize::try_from(whole) {
                    self.insert(path, common_swing_name(number).into());
                }
            }
            FieldMeaning::Jet => self.carried.jet = u32::try_from(whole).ok(),
            FieldMeaning::Trail => self.carried.trails.extend(u32::try_from(whole).ok()),
            FieldMeaning::Projectile(table) => {
                if let Ok(record) = u32::try_from(whole) {
                    let table = table.clone();
                    self.refer(path, OtherProjectile { table, record });
                }
            }
        }
    }

    /// What it carries that other tables describe.
    pub(super) const fn carried(&self) -> &Carried {
        &self.carried
    }

    /// Writes what it carries once it is read.
    pub(super) fn carry(&mut self, fields: Table) {
        merge(&mut self.definition, fields);
    }

    /// Names another projectile at a path.
    pub(super) fn refer(&mut self, path: &str, other: OtherProjectile) {
        self.insert(path, other.name().into());
        self.others.push(other);
    }

    /// The definition once everything is read, and the other projectiles it refers to.
    pub(super) fn finish(mut self) -> (Table, Vec<OtherProjectile>) {
        for path in &self.reversed {
            if let Some(Value::Array(axis)) = self.definition.get_mut(path) {
                for share in axis {
                    *share = Value::Float(-share.as_float().unwrap_or_default());
                }
            }
        }
        if self.goes_straight {
            self.definition.remove(HOMING);
        }
        (self.definition, self.others)
    }

    fn write_axis(&mut self, path: &str, number: i64, is_reversed: bool) {
        let axis = u8::try_from(number).ok();
        if let Some(axis) = axis.and_then(|number| joint_axis(number, is_reversed)) {
            self.insert(path, list(axis.map(f64::from)));
        }
    }

    fn write_piece(&mut self, path: &str, piece: i64, is_shared: bool) {
        self.insert(path, Value::Integer(piece));
        if is_shared {
            let parent = path
                .rsplit_once(PATH_SEPARATOR)
                .map_or(PIECE, |(parent, _)| parent);
            let scene = format!("{parent}{PATH_SEPARATOR}{PIECE_SCENE}");
            self.insert(&scene, self.scene.clone());
        }
    }

    /// The angles that are already written at a path, or none.
    fn angles(&self, path: &str) -> [f64; AXES] {
        let mut steps = path.split(PATH_SEPARATOR);
        let first = steps.next().and_then(|name| self.definition.get(name));
        let angles = steps.fold(first, |value, name| value?.get(name));
        let angles = angles.and_then(Value::as_array);
        std::array::from_fn(|axis| {
            let angle = angles.and_then(|angles| angles.get(axis)?.as_float());
            angle.unwrap_or_default()
        })
    }

    fn insert(&mut self, path: &str, value: Value) {
        insert(&mut self.definition, path, value);
    }
}

/// Puts a value at a path, in tables that are added when they do not exist.
fn insert(table: &mut Table, path: &str, value: Value) {
    match path.split_once(PATH_SEPARATOR) {
        None => {
            table.insert(path.to_owned(), value);
        }
        Some((first, rest)) => {
            let inner = table.entry(first).or_insert_with(|| Value::Table(Table::new()));
            if let Value::Table(inner) = inner {
                insert(inner, rest, value);
            }
        }
    }
}

/// A number or a list of numbers, multiplied by a scale if there is one.
fn scaled(value: Value, scale: Option<f64>) -> Value {
    let Some(scale) = scale else {
        return value;
    };
    match value {
        Value::Integer(number) => Value::Float(number as f64 * scale),
        Value::Float(number) => Value::Float(number * scale),
        Value::Array(values) => {
            let values = values.into_iter().map(|value| scaled(value, Some(scale)));
            Value::Array(values.collect())
        }
        other => other,
    }
}

/// An angle or a list of angles, in degrees.
fn in_degrees(value: &Value) -> Value {
    match value {
        Value::Array(angles) => Value::Array(angles.iter().map(in_degrees).collect()),
        angle => Value::Float(degrees(angle.as_integer().unwrap_or_default())),
    }
}

fn degrees(units: i64) -> f64 {
    units as f64 * f64::from(DEGREES_PER_UNIT)
}

/// An axis turned by the second angle around the vertical axis, then by the first one around the axis across.
fn turned([x, y, z]: [f64; 3], mut angles: impl Iterator<Item = f64>) -> [f64; 3] {
    let mut next = || libm::sincos(angles.next().unwrap_or_default().to_radians());
    let (across_sine, across_cosine) = next();
    let (vertical_sine, vertical_cosine) = next();
    let (x, z) = (
        x * vertical_cosine + z * vertical_sine,
        z * vertical_cosine - x * vertical_sine,
    );
    [
        x,
        y * across_cosine - z * across_sine,
        y * across_sine + z * across_cosine,
    ]
}

/// The Z axis turned by the first angle around X, by the second one around Y, then by the third one around Z.
fn direction_after(mut angles: impl Iterator<Item = f64>) -> [f64; 3] {
    let mut next = || libm::sincos(angles.next().unwrap_or_default().to_radians());
    let ((x_sine, x_cosine), (y_sine, y_cosine), (z_sine, z_cosine)) = (next(), next(), next());
    let (x, y, z) = (x_cosine * y_sine, -x_sine, x_cosine * y_cosine);
    [x * z_cosine - y * z_sine, x * z_sine + y * z_cosine, z]
}

fn list(values: [f64; 3]) -> Value {
    Value::Array(values.map(Value::Float).to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import::binding::ProjectileTable;
    use crate::import::record::FieldKind;

    const QUARTER_TURN: i64 = 0x4000;

    fn field(name: &str, means: FieldMeaning) -> LayoutField {
        LayoutField {
            name: name.to_owned(),
            at: 0,
            kind: FieldKind::I16,
            count: None,
            none: None,
            scale: None,
            means,
        }
    }

    /// The definition that fields give, each with its meaning and its value.
    fn written(fields: &[(&str, FieldMeaning, Value)]) -> (Table, Vec<OtherProjectile>) {
        let scene = Value::String("scene".to_owned());
        let constants = toml::from_str("[homing]\nturn = 3.0").expect("a valid table");
        let mut draft = Draft::new(constants, &scene, Carried::default());
        for (name, means, value) in fields {
            draft.write(&field(name, means.clone()), value.clone());
        }
        draft.finish()
    }

    fn numbers(value: &Value) -> Vec<f64> {
        let values = value.as_array().into_iter().flatten();
        values.filter_map(Value::as_float).collect()
    }

    #[test]
    fn a_number_becomes_what_it_stands_for() {
        let (definition, _) = written(&[
            ("joint", FieldMeaning::Optional, (-1).into()),
            ("axis", FieldMeaning::Reversal, 1.into()),
            ("axis", FieldMeaning::Axis, 2.into()),
            ("piece.piece", FieldMeaning::Piece, 0x4003.into()),
            ("swing", FieldMeaning::Swing, 7.into()),
            (
                "extra.swings",
                FieldMeaning::Swing,
                Value::Array(vec![0.into(), 9.into()]),
            ),
            ("extra.ring", FieldMeaning::CommonSwing, 60.into()),
            ("homing.period", FieldMeaning::HomingPeriod, 0.into()),
            ("homing.release_distance", FieldMeaning::Number, 2.into()),
        ]);
        let expected = "axis = [-0.0, -0.0, -1.0]\nswing = 'swing_7'\n[piece]\npiece = 3\n[extra]\nswings = 'swing_0+swing_9'\nring = 'common_swing_60'";
        assert_eq!(definition, toml::from_str(expected).expect("a valid table"));
    }

    #[test]
    fn a_number_picks_a_text_and_the_last_one_beyond() {
        for (number, expected) in [(0, "first"), (1, "last"), (3, "last")] {
            let among = FieldMeaning::Among(vec!["first".to_owned(), "last".to_owned()]);
            let (definition, _) = written(&[("held_sound", among, number.into())]);
            assert_eq!(definition["held_sound"].as_str(), Some(expected));
        }
    }

    #[test]
    fn a_shared_piece_comes_with_its_scene() {
        for (means, number) in [(FieldMeaning::Piece, 22), (FieldMeaning::SharedPiece, 0xc016)] {
            let (definition, _) = written(&[("piece.piece", means, number.into())]);
            let piece = definition["piece"].as_table().expect("a table");
            assert_eq!(piece["scene"].as_str(), Some("scene"));
            assert_eq!(piece["piece"].as_integer(), Some(22));
        }
        let (definition, _) = written(&[("other_pieces.drill.piece", FieldMeaning::Piece, 7.into())]);
        let piece = definition["other_pieces"]["drill"].as_table().expect("a table");
        assert_eq!(piece["scene"].as_str(), Some("scene"));
        let (definition, _) = written(&[("piece.piece", FieldMeaning::SharedPiece, 22.into())]);
        let piece = definition["piece"].as_table().expect("a table");
        assert!(!piece.contains_key("scene"));
    }

    #[test]
    fn another_projectile_is_named_after_its_record() {
        let explosion = || FieldMeaning::Projectile(ProjectileTable::Layout("explosion".to_owned()));
        let (definition, others) = written(&[
            ("bursts_into.explosion", explosion(), 12.into()),
            ("ends_as.explosion", explosion(), (-1).into()),
        ]);
        assert_eq!(
            definition["bursts_into"]["explosion"].as_str(),
            Some("explosion_12")
        );
        assert!(!definition.contains_key("ends_as"));
        assert_eq!(others[0].record, 12);
    }

    #[test]
    fn a_record_can_carry_nothing() {
        let scene = Value::String("scene".to_owned());
        for (record, jet, trails) in [(70, Some(70), vec![9, 70]), (-1, None, vec![9])] {
            let carried = Carried {
                jet: Some(73),
                trails: vec![9],
            };
            let mut draft = Draft::new(Table::new(), &scene, carried);
            draft.write(&field("jet", FieldMeaning::Jet), record.into());
            draft.write(&field("trail", FieldMeaning::Trail), record.into());
            assert_eq!(draft.carried(), &Carried { jet, trails });
        }
    }

    #[test]
    fn a_number_can_stand_for_nothing() {
        let scene = Value::String("scene".to_owned());
        let mut draft = Draft::new(Table::new(), &scene, Carried::default());
        let field = LayoutField {
            none: Some(0),
            ..field("extra.swing", FieldMeaning::CommonSwing)
        };
        draft.write(&field, 0.into());
        assert!(draft.definition.is_empty());
        draft.write(&field, 4.into());
        assert_eq!(
            draft.definition["extra"]["swing"].as_str(),
            Some("common_swing_4")
        );
    }

    #[test]
    fn an_axis_turns_around_the_two_others() {
        let axis = |angles: [i64; 2]| {
            let angles = Value::Array(angles.map(Value::Integer).to_vec());
            let (definition, _) = written(&[("axis", FieldMeaning::TurnedAxis(2), angles)]);
            numbers(&definition["axis"])
        };
        let near = |axis: Vec<f64>, expected: [f64; 3]| {
            axis.iter()
                .zip(expected)
                .all(|(share, expected)| (share - expected).abs() < 1e-6)
        };
        assert!(near(axis([0, QUARTER_TURN]), [1.0, 0.0, 0.0]));
        assert!(near(axis([QUARTER_TURN, 0]), [0.0, -1.0, 0.0]));
    }

    #[test]
    fn three_angles_turn_the_front_axis_one_after_the_other() {
        let direction = |angles: [i64; 3]| {
            let angles = Value::Array(angles.map(Value::Integer).to_vec());
            let (definition, _) = written(&[("axis", FieldMeaning::Direction, angles)]);
            numbers(&definition["axis"])
                .iter()
                .map(|share| share.round())
                .collect::<Vec<_>>()
        };
        assert_eq!(direction([0, 0, QUARTER_TURN]), [0.0, 0.0, 1.0]);
        assert_eq!(direction([QUARTER_TURN, 0, 0]), [0.0, -1.0, 0.0]);
        assert_eq!(direction([QUARTER_TURN, 0, QUARTER_TURN]), [1.0, 0.0, 0.0]);
        assert_eq!(direction([0, QUARTER_TURN, QUARTER_TURN]), [0.0, 1.0, 0.0]);
    }

    #[test]
    fn a_list_of_angles_becomes_degrees() {
        let angles = Value::Array(vec![0.into(), QUARTER_TURN.into(), (-QUARTER_TURN).into()]);
        let (definition, _) = written(&[("rotation", FieldMeaning::Angle, angles)]);
        assert_eq!(numbers(&definition["rotation"]), [0.0, 90.0, -90.0]);
        let (definition, _) = written(&[("rotation", FieldMeaning::AngleAround(2), QUARTER_TURN.into())]);
        assert_eq!(numbers(&definition["rotation"]), [0.0, 0.0, 90.0]);
    }

    #[test]
    fn bits_give_every_number_that_has_one() {
        let (definition, _) = written(&[("drawn.weapons", FieldMeaning::SharingBits(7), 2.into())]);
        assert_eq!(
            definition["drawn"],
            toml::from_str("weapons = [2, 3, 6, 7]").expect("a valid table")
        );
    }

    #[test]
    fn a_scale_multiplies_every_number() {
        let whole = Value::Array(vec![3.into(), 5.into()]);
        assert_eq!(numbers(&scaled(whole, Some(0.5))), [1.5, 2.5]);
        assert_eq!(scaled(3.into(), None), Value::Integer(3));
    }
}
