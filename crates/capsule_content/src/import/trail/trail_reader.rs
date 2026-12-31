use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};

use super::{TrailBindings, TrailCall, TrailTables};
use crate::definition::trail::{TrailBlend, TrailDefinition, TrailPicture, TrailRules, TrailTint};
use crate::import::{BorgKind, ColourBinding};

const TRAIL_SIZE: u32 = 0x2c;
const FIRST_END: u32 = 0x00;
const SECOND_END: u32 = 0x0c;
const JOINT: u32 = 0x18;
const COLOUR: u32 = 0x1c;
const OPACITY: u32 = 0x20;
const LENGTH: u32 = 0x24;
const PICTURE: u32 = 0x26;
const LIES_ACROSS: u32 = 0x28;
const FOLLOWS_UNIT: u32 = 0x29;
const BLEND: u32 = 0x2a;
const WORD_SIZE: u32 = 4;
const COORDINATE_SIZE: u32 = 2;
/// Coordinates of each row of places on a picture: two for each end.
const ROW_COORDINATES: u32 = 4;

/// Reads the trails of the weapons.
#[derive(Debug, Clone, Copy)]
pub(in crate::import) struct TrailReader<'a> {
    pub(in crate::import) executable: &'a DolExecutable,
    pub(in crate::import) tables: &'a TrailTables,
    pub(in crate::import) bindings: &'a TrailBindings,
}

impl TrailReader<'_> {
    /// The trails that a call starts, with their names in the borg.
    /// Those that a part of the body leaves stay where they are when the unit moves.
    pub(in crate::import) fn trails(
        &self,
        call: &TrailCall,
    ) -> Result<Vec<(String, TrailDefinition)>, DolExecutableError> {
        let trails = call.trails().map(|(name, record, others)| {
            let others = others.map(|record| Ok::<_, DolExecutableError>(self.trail(record)?.colour));
            let trail = self.trail(record)?;
            let trail = TrailDefinition {
                part: call.part.clone(),
                other_teams: others.transpose()?.into_iter().collect(),
                follows_unit: trail.follows_unit && call.part.is_none(),
                mirrored: self
                    .bindings
                    .other_side(record)
                    .map(|other| call.trail_name(other)),
                ..trail
            };
            Ok((name, trail))
        });
        trails.collect()
    }

    /// The trails of a borg that no script asks for, with their names in the borg.
    pub(in crate::import) fn shown(
        &self,
        borg: BorgKind,
    ) -> Result<Vec<(String, TrailDefinition)>, DolExecutableError> {
        let records = self.bindings.shown_of(borg);
        records
            .map(|record| Ok((TrailCall::name_of(record), self.trail(record)?)))
            .collect()
    }

    /// A trail by its record.
    pub(in crate::import) fn trail(&self, record: u32) -> Result<TrailDefinition, DolExecutableError> {
        let trail = self.tables.trails.offset(record * TRAIL_SIZE);
        let executable = self.executable;
        let ends = [FIRST_END, SECOND_END].map(|end| executable.vector3(trail.offset(end)));
        let [first, second] = ends;
        // The first way to show a trail is without a picture.
        let picture = executable.u16(trail.offset(PICTURE))?.checked_sub(1);
        Ok(TrailDefinition {
            joint: executable.u32(trail.offset(JOINT))? as usize,
            part: None,
            ends: [first?, second?],
            length: executable.u16(trail.offset(LENGTH))?.into(),
            colour: self.colour(trail.offset(COLOUR))?,
            other_teams: Vec::new(),
            opacity: executable.f32(trail.offset(OPACITY))?,
            blend: self.blend(trail.offset(BLEND))?,
            picture: picture.map(usize::from),
            follows_unit: executable.u8(trail.offset(FOLLOWS_UNIT))? != 0,
            lies_across: executable.u8(trail.offset(LIES_ACROSS))? != 0,
            mirrored: None,
        })
    }

    /// What all the trails have in common, `colours` being those of the borgs.
    pub(in crate::import) fn rules(
        &self,
        colours: &[ColourBinding],
    ) -> Result<TrailRules, DolExecutableError> {
        let pictures = (1..=self.bindings.pictures).map(|way| self.picture(way));
        let tints = colours.iter().enumerate().skip(self.bindings.first_tint);
        let tints = tints.map(|(position, colour)| {
            let position = position as u32;
            let tint = TrailTint {
                colour: self.colour(self.tables.tints.offset(position * WORD_SIZE))?,
                blend: self.blend(self.tables.tint_blends.offset(position))?,
            };
            Ok::<_, DolExecutableError>((colour.id.clone(), tint))
        });
        Ok(TrailRules {
            pictures: pictures.collect::<Result<_, _>>()?,
            tints: tints.collect::<Result<_, _>>()?,
        })
    }

    fn picture(&self, way: u32) -> Result<TrailPicture, DolExecutableError> {
        let places = self.executable.table_pointer(self.tables.pictures, way)?;
        let row = |places: Address, row: u32| {
            let place = |position: u32| {
                let coordinate = places.offset((row * ROW_COORDINATES + position) * COORDINATE_SIZE);
                self.executable.i16(coordinate).map(f32::from)
            };
            // The places of the second end come first.
            let second = [place(0)?, place(1)?];
            Ok::<_, DolExecutableError>([[place(2)?, place(3)?], second])
        };
        let rows = places
            .into_iter()
            .flat_map(|places| (0..self.bindings.rows).map(move |number| row(places, number)));
        Ok(TrailPicture {
            picture: self.bindings.picture.clone(),
            rows: rows.collect::<Result<_, _>>()?,
        })
    }

    fn colour(&self, address: Address) -> Result<[f32; 4], DolExecutableError> {
        let channels = self.executable.u32(address)?.to_be_bytes();
        Ok(channels.map(|channel| f32::from(channel) / f32::from(u8::MAX)))
    }

    fn blend(&self, address: Address) -> Result<TrailBlend, DolExecutableError> {
        let number = self.executable.u8(address)?;
        let blend = self.bindings.blends.get(&number.to_string());
        Ok(blend.copied().unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRAILS: Address = Address(0x8000_4000);
    const PICTURES: u32 = 0x100;
    const PLACES: u32 = 0x120;
    const TINTS: u32 = 0x180;
    const TINT_BLENDS: u32 = 0x1a0;

    /// Two trails, one way to show them and two colours.
    fn executable() -> DolExecutable {
        let mut data = vec![0; 0x200];
        let mut put = |place: u32, bytes: &[u8]| {
            let place = place as usize;
            data[place..place + bytes.len()].copy_from_slice(bytes);
        };
        let trail = TRAIL_SIZE;
        put(trail + SECOND_END, &2.5_f32.to_be_bytes());
        put(trail + JOINT, &7_u32.to_be_bytes());
        put(trail + COLOUR, &[255, 0, 0, 51]);
        put(trail + OPACITY, &0.5_f32.to_be_bytes());
        put(trail + LENGTH, &8_u16.to_be_bytes());
        put(trail + PICTURE, &1_u16.to_be_bytes());
        put(trail + FOLLOWS_UNIT, &[1, 4]);
        put(PICTURES + WORD_SIZE, &TRAILS.offset(PLACES).0.to_be_bytes());
        put(
            PLACES + ROW_COORDINATES * COORDINATE_SIZE,
            &[0, 64, 0, 2, 0, 79, 0, 2],
        );
        put(TINTS + WORD_SIZE, &[0, 255, 0, 255]);
        put(TINT_BLENDS + 1, &[2]);
        DolExecutable::new([(TRAILS, data)])
    }

    #[test]
    fn a_trail_is_read_with_what_all_of_them_share() {
        let executable = executable();
        let tables = TrailTables {
            trails: TRAILS,
            pictures: TRAILS.offset(PICTURES),
            tints: TRAILS.offset(TINTS),
            tint_blends: TRAILS.offset(TINT_BLENDS),
        };
        let bindings = "picture = { scene = { file = 'effects.tpl' }, piece = 0 }\npictures = 1\nrows = 2\nfirst_tint = 1\nsides = [[3, 1]]\ncalls = []\n[blends]\n2 = 'additive'\n4 = 'subtract'";
        let bindings: TrailBindings = toml::from_str(bindings).expect("valid bindings");
        let reader = TrailReader {
            executable: &executable,
            tables: &tables,
            bindings: &bindings,
        };
        let trail = reader.trail(1).expect("a trail");
        assert_eq!((trail.joint, trail.length, trail.picture), (7, 8, Some(0)));
        assert_eq!(trail.ends[1], [2.5, 0.0, 0.0]);
        assert_eq!(trail.colour, [1.0, 0.0, 0.0, 0.2]);
        assert_eq!(trail.blend, TrailBlend::Subtract);
        assert!(trail.follows_unit && !trail.lies_across);
        let other = reader.trail(0).expect("a trail");
        assert_eq!((other.picture, other.mirrored), (None, None));
        let call = "borgs = [\"pl0a00\"]\nstarts = [1]\nother_teams = [0]\npart = \"disc\"";
        let call: TrailCall = toml::from_str(call).expect("a valid call");
        let tied = reader.trails(&call).expect("the trails");
        let (name, tied) = tied.first().expect("a trail");
        assert_eq!(
            (name.as_str(), tied.part.as_deref()),
            ("disc_trail_1", Some("disc"))
        );
        assert_eq!(tied.mirrored.as_deref(), Some("disc_trail_3"));
        assert_eq!(tied.other_teams, [other.colour]);

        let colours = "[[colours]]\nid = 'normal'\nentry = 4\n[[colours]]\nid = 'gold'\nentry = 6";
        let colours: toml::Table = toml::from_str(colours).expect("a valid table");
        let colours: Vec<ColourBinding> = colours["colours"].clone().try_into().expect("valid colours");
        let rules = reader.rules(&colours).expect("the rules");
        assert_eq!(rules.pictures[0].rows[1], [[79.0, 2.0], [64.0, 2.0]]);
        let gold = TrailTint {
            colour: [0.0, 1.0, 0.0, 1.0],
            blend: TrailBlend::Additive,
        };
        assert_eq!(
            rules.tints.into_iter().collect::<Vec<_>>(),
            [("gold".to_owned(), gold)]
        );
    }
}
