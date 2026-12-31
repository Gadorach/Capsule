use capsule_disc::bytes::{ByteView, OutOfBounds};

use super::descriptor_tables::DescriptorTables;
use super::imported_clip::ImportedClip;
use super::imported_hands::ImportedHands;
use super::imported_sequence::ImportedSequence;
use super::imported_step::{ImportedStep, ShotCall};
use super::offset_table::OffsetTable;
use super::planting_bits::{foot_planting, holds_head};
use super::unit_sounds::{CueTable, ScriptCall};
use crate::definition::borg::ClipMirror;
use crate::definition::borg::sequence::{FeetHeight, StepLength};

/// Most steps read from a script.
const LONGEST_SEQUENCE: usize = 64;

const END: u8 = 0;
const START_CLIP: u8 = 1;
const SET_JOINT_GROUP: u8 = 2;
const SET_STATE: u8 = 3;
const JUMP: u8 = 6;
const SET_HANDS: u8 = 7;
const SET_FEET: u8 = 8;
const THROW_SLASH: u8 = 9;
const START_SWING: u8 = 10;
/// Length of a shot that lasts what it tells itself.
const TICKS_OF_THE_SHOT: u8 = 0xff;
const CHANGE_JETS: u8 = 11;
const CHANGE_CANCELS: u8 = 12;
const START_TURNED_CLIP: u8 = 13;
const MOVE_LEGS: u8 = 15;
const CHANGE_BODY: u8 = 16;
const CALL_PROGRAM: u8 = 17;
const LAST_OPERATION: u8 = CALL_PROGRAM;
const LONG_OPERATION: usize = 8;
const SHORT_OPERATION: usize = 4;

const START_CLIP_DESCRIPTOR: usize = 1;
const START_CLIP_VARIANT: usize = 2;
const START_CLIP_MODE: usize = 3;
const START_CLIP_BLEND: usize = 4;
const START_CLIP_SPEED: usize = 5;
const START_CLIP_FRAME: usize = 6;
const MODE_WITHOUT_BLEND: u8 = 0;
/// Modes of the clips that stay on their first frame until the previous pose has left.
const WAITING_MODES: [u8; 2] = [1, 3];
/// Modes of the clips during whose start the previous one goes on playing.
const KEEPING_MODES: [u8; 2] = [3, 4];
/// Fields of a clip that follows the turn of the upper body.
const TURNED_CLIP_LEFT: usize = 2;
const TURNED_CLIP_FRONT: usize = 3;
const TURNED_CLIP_RIGHT: usize = 4;
const TURNED_CLIP_BLEND: usize = 5;
/// Speeds are stored in twentieths and one more, 0 keeping the one of the previous clip.
const SPEED_UNIT: f32 = 0.05;
const STOPPED_SPEED: u8 = 1;
const NORMAL_SCALE: f32 = 1.0;
/// Heights of the feet are stored in fives and one more, and what is below 0 in twentieths of the one of the pose.
const FEET_HEIGHT_UNIT: f32 = 5.0;
const FEET_SHARE_UNIT: f32 = 0.05;

const FIRST_FIELD: usize = 1;
/// First number of the marks that changes the side the unit fights on; the others belong to its program.
const OTHER_SIDE: i8 = -2;
const SECOND_FIELD: usize = 2;
const THIRD_FIELD: usize = 3;
const WEAPON_FIELD: usize = 4;
const EQUIPMENT_FIELD: usize = 5;
const STATE_FIELD: usize = 6;
const UNCHANGED_STATE: u16 = 0xffff;
/// Bit of an aim that tilts the whole body.
const TILTED_AIM: u8 = 2;
const AIRBORNE_STATE: u16 = 0x40;
/// Set while the attacks of the unit are the ones it makes in a boost.
const BOOSTING_STATE: u16 = 0x80;

/// Track of the legs, which alone can step.
const LEGS: u8 = 1;
/// The step that raises dust and is heard.
const HEAVY_STEP: u8 = 0;

const END_FLAGS: usize = 1;
const END_VALUE: usize = 2;
const LAST_STEP: u8 = 0x01;
const END_AT_FRAME: u8 = 0x02;
const END_AT_SHARE: u8 = 0x04;
const END_AFTER_TICKS: u8 = 0x08;
const HUNDREDTHS: f32 = 100.0;
const JUMP_DISTANCE: usize = 2;
const SLASH_RECORD: usize = 2;

const DESCRIPTOR_SIZE: usize = 0;
const DESCRIPTOR_GROUP: usize = 4;
const DESCRIPTOR_INDEX: usize = 5;
/// Bit of the group of a clip that is in the common animation file.
const COMMON_FILE_FLAG: u8 = 0x80;
const DESCRIPTOR_FLAGS: usize = 6;
const DESCRIPTOR_LOOP_FRAME: usize = 7;
const DESCRIPTOR_LEFT_HAND: usize = 9;
const DESCRIPTOR_RIGHT_HAND: usize = 10;
const DESCRIPTOR_PLANTING: usize = 17;
const DESCRIPTOR_PLANTED_FEET: usize = 18;
const DESCRIPTOR_MOVES_UNIT: usize = 19;
const LOOP_FLAG: u8 = 0x04;
/// Bits of the flags that say which side a clip is played on.
const MIRROR_BITS: u8 = 0x03;
/// What the script of a movement says in a step that repeats a clip until the program goes on to the next step.
const LEFT_LOOP: i8 = 2;
/// Change of the body that chooses the side of what it plays.
const CHANGE_SIDE: u8 = 2;
/// Sizes of body the clips are made for.
pub(super) const BODY_SIZES: usize = 4;

/// The scripts that say what a borg plays, and when.
pub(super) struct ScriptTable<'a> {
    pub(super) scripts: OffsetTable<'a>,
    pub(super) descriptors: DescriptorTables<'a>,
    /// Size of the borg compared with each size the clips are made for.
    pub(super) scales: [f32; BODY_SIZES],
    /// Sounds the clips make, if the borg has a list of them.
    pub(super) cues: Option<CueTable<'a>>,
}

impl ScriptTable<'_> {
    /// Every script of a group, in order.
    pub(super) fn sequences(&self, group: usize) -> Result<Vec<ImportedSequence>, OutOfBounds> {
        if group >= self.scripts.count()? {
            return Ok(Vec::new());
        }
        let scripts = self.scripts.entry(group)?;
        (0..scripts.count()?)
            .map(|script| self.sequence(scripts.entry(script)?.start, 0, None))
            .collect()
    }

    /// The script of a movement, with the steps that follow the loops its program leaves.
    pub(super) fn movement_at(&self, group: usize, script: usize) -> Result<ImportedSequence, OutOfBounds> {
        self.sequence(
            self.scripts.entry(group)?.entry(script)?.start,
            0,
            Some(LEFT_LOOP),
        )
    }

    /// A script of a group that goes on some times past a last step.
    pub(super) fn continued_sequence_at(
        &self,
        group: usize,
        script: usize,
        continuations: u32,
    ) -> Result<ImportedSequence, OutOfBounds> {
        self.sequence(
            self.scripts.entry(group)?.entry(script)?.start,
            continuations,
            None,
        )
    }

    const fn data(&self) -> ByteView<'_> {
        self.scripts.data
    }

    /// Reads a script from a place, past the loops of the steps that say `left_loop`.
    fn sequence(
        &self,
        start: usize,
        mut continuations: u32,
        left_loop: Option<i8>,
    ) -> Result<ImportedSequence, OutOfBounds> {
        let mut sequence = ImportedSequence::default();
        let mut starts = vec![start];
        let mut step = ImportedStep::default();
        let mut position = start;
        let mut is_looping = false;
        while sequence.steps.len() < LONGEST_SEQUENCE {
            let field = |field: usize| self.data().u8(position + field);
            let signed = |field: usize| self.data().i8(position + field);
            let operation = field(0)?;
            match operation {
                END => {
                    step.lasts = self.step_length(position)?;
                    if let Some(clip) = &step.clip {
                        is_looping = clip.loop_frame.is_some();
                    }
                    let is_last = field(END_FLAGS)? & LAST_STEP != 0;
                    // The program only waits for the first loop of a clip in the last step.
                    let is_endless = is_looping && !is_last && step.lasts == StepLength::Clip;
                    if is_endless {
                        step.lasts = StepLength::Forever;
                    }
                    step.waits = is_last && continuations > 0;
                    let is_left_loop = is_endless && left_loop.is_some() && step.drive == left_loop;
                    let is_over = is_endless && !is_left_loop || is_last && !step.waits;
                    sequence.steps.push(std::mem::take(&mut step));
                    if is_over {
                        break;
                    }
                    if is_last {
                        continuations -= 1;
                    }
                    starts.push(position + SHORT_OPERATION);
                }
                START_CLIP | START_TURNED_CLIP => {
                    let clip = self.started_clip(position)?;
                    if clip.mirror != ClipMirror::Kept {
                        step.mirror = ClipMirror::Kept;
                    }
                    step.clip = Some(clip);
                    step.feet = None;
                }
                SET_JOINT_GROUP => {
                    if signed(FIRST_FIELD)? == OTHER_SIDE {
                        step.side = ClipMirror::Switched;
                    }
                    step.mark = Some(signed(SECOND_FIELD)?);
                    step.link = Some(signed(THIRD_FIELD)?);
                    step.weapon = Some(field(WEAPON_FIELD)?);
                    step.equipment = Some(field(EQUIPMENT_FIELD)?);
                }
                SET_STATE => {
                    step.drive = Some(signed(FIRST_FIELD)?);
                    let aim = field(SECOND_FIELD)?;
                    step.aims = Some(aim != 0);
                    step.tilts = Some(aim & TILTED_AIM != 0);
                    let state = self.data().u16(position + STATE_FIELD)?;
                    if state != UNCHANGED_STATE {
                        step.airborne = Some(state & AIRBORNE_STATE != 0);
                        step.boosts = Some(state & BOOSTING_STATE != 0);
                    }
                }
                JUMP => {
                    let distance = self.data().i16(position + JUMP_DISTANCE)?;
                    let from = position + JUMP_DISTANCE;
                    let Some(target) = from.checked_add_signed(-isize::from(distance)) else {
                        break;
                    };
                    if let Some(known) = starts.iter().position(|start| *start == target) {
                        sequence.repeats_from = Some(known);
                        break;
                    }
                    step.repeats = true;
                    position = target;
                    if let Some(last) = starts.last_mut() {
                        *last = target;
                    }
                    continue;
                }
                SET_HANDS => {
                    step.hands = Some(ImportedHands {
                        left: usize::try_from(signed(SECOND_FIELD)?).ok(),
                        right: usize::try_from(signed(THIRD_FIELD)?).ok(),
                    });
                }
                SET_FEET => step.feet = Some(feet_height(signed(THIRD_FIELD)?)),
                THROW_SLASH => step.slashes.push(self.data().u16(position + SLASH_RECORD)?),
                START_SWING => {
                    // A number that is not above 0 leaves the swing, or the camera, as it is.
                    if let Ok(swing @ 1..) = usize::try_from(signed(FIRST_FIELD)?) {
                        step.swing = Some(swing);
                    }
                    if let Ok(group @ 1..) = usize::try_from(signed(SECOND_FIELD)?) {
                        let ticks = field(THIRD_FIELD)?;
                        step.camera = Some(ShotCall {
                            group,
                            ticks: (ticks != TICKS_OF_THE_SHOT).then_some(ticks),
                        });
                    }
                }
                CHANGE_JETS => {
                    let jets = field(SECOND_FIELD)?;
                    if field(FIRST_FIELD)? != 0 {
                        step.started_jets |= jets;
                        step.stopped_jets &= !jets;
                    } else {
                        step.stopped_jets |= jets;
                        step.started_jets &= !jets;
                    }
                }
                CHANGE_CANCELS => {
                    let cancels = field(SECOND_FIELD)?;
                    if field(FIRST_FIELD)? != 0 {
                        step.opened_cancels |= cancels;
                        step.closed_cancels &= !cancels;
                    } else {
                        step.closed_cancels |= cancels;
                        step.opened_cancels &= !cancels;
                    }
                }
                MOVE_LEGS => {
                    step.treads |= field(FIRST_FIELD)? == LEGS && field(SECOND_FIELD)? == HEAVY_STEP;
                }
                CHANGE_BODY if field(SECOND_FIELD)? == CHANGE_SIDE => {
                    step.mirror = clip_mirror(field(THIRD_FIELD)?)
                }
                CALL_PROGRAM => step.calls.push(ScriptCall {
                    number: field(SECOND_FIELD)?,
                    value: field(THIRD_FIELD)?,
                }),
                operation if operation > LAST_OPERATION => break,
                _ => {}
            }
            position += operation_size(operation);
        }
        Ok(sequence)
    }

    fn step_length(&self, position: usize) -> Result<StepLength, OutOfBounds> {
        let flags = self.data().u8(position + END_FLAGS)?;
        let value = f32::from(self.data().i16(position + END_VALUE)?);
        Ok(if flags & END_AFTER_TICKS != 0 {
            StepLength::Ticks(value)
        } else if flags & END_AT_FRAME != 0 && value < 0.0 {
            StepLength::FramesBeforeEnd(-value)
        } else if flags & END_AT_FRAME != 0 {
            StepLength::Frame(value)
        } else if flags & END_AT_SHARE != 0 {
            StepLength::Share(value / HUNDREDTHS)
        } else if value >= 0.0 {
            StepLength::ClipTicks(value)
        } else {
            StepLength::Clip
        })
    }

    fn started_clip(&self, position: usize) -> Result<ImportedClip, OutOfBounds> {
        let operation = |field: usize| self.data().u8(position + field);
        let is_turned = operation(0)? == START_TURNED_CLIP;
        let family = operation(START_CLIP_DESCRIPTOR)?;
        let variant = operation(if is_turned {
            TURNED_CLIP_FRONT
        } else {
            START_CLIP_VARIANT
        })?;
        let descriptor = self.descriptors.descriptor(family, variant)?;
        let field = |field: usize| descriptor.u8(field);
        let hand = |field: usize| descriptor.i8(field).map(|hand| usize::try_from(hand).ok());

        let group = field(DESCRIPTOR_GROUP)?;
        let loop_frame = f32::from(field(DESCRIPTOR_LOOP_FRAME)?);
        let start_frame = self.data().i16(position + START_CLIP_FRAME)?;
        let side = |field: usize| {
            let descriptor = self.descriptors.descriptor(family, operation(field)?)?;
            Ok((
                descriptor.u8(DESCRIPTOR_GROUP)? & !COMMON_FILE_FLAG,
                descriptor.u8(DESCRIPTOR_INDEX)?,
            ))
        };
        let turned = if is_turned {
            Some([side(TURNED_CLIP_LEFT)?, side(TURNED_CLIP_RIGHT)?])
        } else {
            None
        };
        let (speed, blend_ticks) = if is_turned {
            (0, operation(TURNED_CLIP_BLEND)?)
        } else if operation(START_CLIP_MODE)? == MODE_WITHOUT_BLEND {
            (operation(START_CLIP_SPEED)?, 0)
        } else {
            (operation(START_CLIP_SPEED)?, operation(START_CLIP_BLEND)?)
        };
        // The clips that follow the turn of the upper body always wait.
        let waits = blend_ticks > 0 && (is_turned || WAITING_MODES.contains(&operation(START_CLIP_MODE)?));
        let keeps_previous =
            blend_ticks > 0 && !is_turned && KEEPING_MODES.contains(&operation(START_CLIP_MODE)?);
        Ok(ImportedClip {
            is_common: group & COMMON_FILE_FLAG != 0,
            group: group & !COMMON_FILE_FLAG,
            index: field(DESCRIPTOR_INDEX)?,
            mirror: clip_mirror(field(DESCRIPTOR_FLAGS)?),
            turned,
            start_frame: (start_frame >= 0).then(|| start_frame.into()),
            loop_frame: (field(DESCRIPTOR_FLAGS)? & LOOP_FLAG != 0).then_some(loop_frame),
            blend_ticks: blend_ticks.into(),
            waits,
            keeps_previous,
            speed: speed
                .checked_sub(STOPPED_SPEED)
                .map(|speed| f32::from(speed) * SPEED_UNIT),
            scale: usize::try_from(descriptor.i8(DESCRIPTOR_SIZE)?)
                .ok()
                .and_then(|size| self.scales.get(size))
                .copied()
                .unwrap_or(NORMAL_SCALE),
            moves_unit: field(DESCRIPTOR_MOVES_UNIT)? != 0,
            planting: foot_planting(field(DESCRIPTOR_PLANTING)?, field(DESCRIPTOR_PLANTED_FEET)?),
            holds_head: holds_head(field(DESCRIPTOR_PLANTING)?),
            hands: ImportedHands {
                left: hand(DESCRIPTOR_LEFT_HAND)?,
                right: hand(DESCRIPTOR_RIGHT_HAND)?,
            },
            sounds: self
                .cues
                .map_or_else(|| Ok(Vec::new()), |cues| cues.cues(descriptor))?,
        })
    }
}

/// The height of the feet that a number of a script stands for.
fn feet_height(number: i8) -> FeetHeight {
    match number {
        0 => FeetHeight::Pose,
        1.. => FeetHeight::Fixed(FEET_HEIGHT_UNIT * f32::from(number - 1)),
        _ => FeetHeight::Share(-FEET_SHARE_UNIT * f32::from(number)),
    }
}

/// The side a clip is played on, from the two lowest bits of a number.
const fn clip_mirror(bits: u8) -> ClipMirror {
    match bits & MIRROR_BITS {
        0 => ClipMirror::Kept,
        1 => ClipMirror::Plain,
        2 => ClipMirror::Mirrored,
        _ => ClipMirror::Switched,
    }
}

const fn operation_size(operation: u8) -> usize {
    match operation {
        START_CLIP | SET_JOINT_GROUP | SET_STATE | START_TURNED_CLIP => LONG_OPERATION,
        _ => SHORT_OPERATION,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const START_OF_THE_CLIP: usize = 10;
    const START_OF_THE_MARK: usize = 22;
    const SCALES: [f32; BODY_SIZES] = [1.0, 2.0, 1.0, 1.0];
    const SCRIPTS: [u8; 38] = [
        0, 2, // group 0
        0, 4, 0, 32, // scripts 0 and 1
        10, 6, 2, 0xff, 1, 0, 1, 2, // script 0: a swing shown by the camera, then a clip
        10, 0, 0xff, 0xff, // end of the clip operation
        0, 2, 0, 3, // until frame 3
        2, 0xff, 0xff, 0, 0, 0, 0, 0, // a mark
        0, 1, 0xff, 0xff, // end of the clip, last step
        0, 1, 0xff, 0xff, // script 1
    ];

    fn table(data: &[u8]) -> OffsetTable<'_> {
        OffsetTable {
            data: ByteView::new(data),
            start: 0,
        }
    }

    fn descriptors() -> Vec<u8> {
        let mut data = vec![0, 2, 0, 4, 0, 4];
        data.extend([1, 0, 0, 0, 1, 23, LOOP_FLAG | 1, 5, 0xff, 2, 0xff, 0]);
        data.extend([1, 23, 0, 0, 0xff, 0, 5, 1]);
        data
    }

    #[test]
    fn a_step_starts_a_clip() {
        let descriptors = descriptors();
        let table = ScriptTable {
            scripts: table(&SCRIPTS),
            descriptors: DescriptorTables {
                own: table(&descriptors),
                shared: table(&[]),
                movements: 0,
            },
            scales: SCALES,
            cues: None,
        };
        let sequence = table.movement_at(0, 0).expect("complete tables");
        assert_eq!(
            sequence.steps[0].clip,
            Some(ImportedClip {
                is_common: false,
                group: 1,
                index: 23,
                mirror: ClipMirror::Plain,
                turned: None,
                start_frame: None,
                loop_frame: Some(5.0),
                blend_ticks: 10,
                waits: false,
                keeps_previous: false,
                speed: None,
                scale: SCALES[1],
                moves_unit: true,
                planting: foot_planting(0, 5),
                holds_head: false,
                hands: ImportedHands {
                    left: Some(2),
                    right: None,
                },
                sounds: Vec::new(),
            })
        );
    }

    #[test]
    fn a_state_says_whether_the_unit_is_in_a_boost() {
        let scripts = [
            0, 2, // group 0
            0, 2, // script 0
            3, 0, 0, 0, 0, 0, 0, 0xc0, // in the air, in a boost
            0, 8, 0, 5, // five ticks
            3, 0, 0, 0, 0, 0, 0xff, 0xff, // the same state
            0, 8, 0, 5, // five ticks
            3, 0, 0, 0, 0, 0, 0, 0x40, // in the air
            0, 9, 0, 5, // five ticks, last step
        ];
        let table = ScriptTable {
            scripts: table(&scripts),
            descriptors: DescriptorTables {
                own: table(&[]),
                shared: table(&[]),
                movements: 0,
            },
            scales: SCALES,
            cues: None,
        };
        let sequence = table.movement_at(0, 0).expect("complete tables");
        let states: Vec<_> = sequence
            .steps
            .iter()
            .map(|step| (step.airborne, step.boosts))
            .collect();
        assert_eq!(
            states,
            [(Some(true), Some(true)), (None, None), (Some(true), Some(false))]
        );
    }

    #[test]
    fn a_script_can_say_how_high_the_feet_are() {
        let expected = [
            (-10, FeetHeight::Share(0.5)),
            (0, FeetHeight::Pose),
            (1, FeetHeight::Fixed(0.0)),
            (12, FeetHeight::Fixed(55.0)),
        ];
        for (number, height) in expected {
            let scripts = [
                0,
                2, // group 0
                0,
                2, // script 0
                SET_FEET,
                0,
                0,
                i8::cast_unsigned(number),
                0,
                9,
                0,
                5, // five ticks, last step
            ];
            let table = ScriptTable {
                scripts: table(&scripts),
                descriptors: DescriptorTables {
                    own: table(&[]),
                    shared: table(&[]),
                    movements: 0,
                },
                scales: SCALES,
                cues: None,
            };
            let sequence = table.movement_at(0, 0).expect("complete tables");
            assert_eq!(sequence.steps[0].feet, Some(height));
        }
    }

    #[test]
    fn a_mark_can_change_the_side_of_the_unit() {
        let side = |first: i8| {
            let mut scripts = SCRIPTS;
            scripts[START_OF_THE_MARK + FIRST_FIELD] = first.cast_unsigned();
            let table = ScriptTable {
                scripts: table(&scripts),
                descriptors: DescriptorTables {
                    own: table(&descriptors()),
                    shared: table(&[]),
                    movements: 0,
                },
                scales: SCALES,
                cues: None,
            }
            .sequences(0);
            table.expect("complete tables")[0].steps[1].side
        };
        let expected = [
            ClipMirror::Switched,
            ClipMirror::Kept,
            ClipMirror::Kept,
            ClipMirror::Kept,
        ];
        assert_eq!([-2, -1, 0, 1].map(side), expected);
    }

    #[test]
    fn a_mode_chooses_what_both_clips_do_until_the_previous_pose_has_left() {
        let descriptors = descriptors();
        let read = |mode: u8| {
            let mut scripts = SCRIPTS;
            scripts[START_OF_THE_CLIP + START_CLIP_MODE] = mode;
            let table = ScriptTable {
                scripts: table(&scripts),
                descriptors: DescriptorTables {
                    own: table(&descriptors),
                    shared: table(&[]),
                    movements: 0,
                },
                scales: SCALES,
                cues: None,
            };
            let sequence = table.movement_at(0, 0).expect("complete tables");
            let clip = sequence.steps[0].clip.as_ref().expect("a clip");
            (clip.blend_ticks, clip.waits, clip.keeps_previous)
        };
        let expected = [
            (0, false, false),
            (10, true, false),
            (10, false, false),
            (10, true, true),
            (10, false, true),
        ];
        assert_eq!([0, 1, 2, 3, 4].map(read), expected);
    }

    #[test]
    fn a_reaction_uses_the_shared_clips() {
        let mut scripts = SCRIPTS;
        scripts[START_OF_THE_CLIP + START_CLIP_DESCRIPTOR] = 0x80;
        let descriptors = descriptors();
        let table = ScriptTable {
            scripts: table(&scripts),
            descriptors: DescriptorTables {
                own: table(&[]),
                shared: table(&descriptors),
                movements: 0,
            },
            scales: SCALES,
            cues: None,
        };
        let sequence = table.movement_at(0, 0).expect("complete tables");
        let clip = sequence.steps[0].clip.as_ref().expect("a clip");
        assert_eq!((clip.group, clip.index), (1, 23));
    }

    #[test]
    fn a_script_becomes_steps() {
        let descriptors = descriptors();
        let table = ScriptTable {
            scripts: table(&SCRIPTS),
            descriptors: DescriptorTables {
                own: table(&descriptors),
                shared: table(&[]),
                movements: 0,
            },
            scales: SCALES,
            cues: None,
        };
        let sequences = table.sequences(0).expect("complete tables");
        assert_eq!(sequences.len(), 2);
        let steps = &sequences[0].steps;
        assert_eq!((steps.len(), steps[0].swing), (2, Some(6)));
        assert_eq!(
            steps[0].camera,
            Some(ShotCall {
                group: 2,
                ticks: None
            })
        );
        assert_eq!(steps[0].lasts, StepLength::Frame(3.0));
        assert_eq!((steps[1].mark, steps[1].lasts), (Some(-1), StepLength::Clip));
    }

    #[test]
    fn a_swing_without_number_starts_nothing() {
        let scripts = [
            0, 2, 0, 2, // one group, one script
            10, 0, 0, 0, // no swing
            0, 2, 0, 3, // until frame 3
            0, 1, 0xff, 0xff, // end of the clip, last step
        ];
        let table = ScriptTable {
            scripts: table(&scripts),
            descriptors: DescriptorTables {
                own: table(&[]),
                shared: table(&[]),
                movements: 0,
            },
            scales: SCALES,
            cues: None,
        };
        let sequence = &table.sequences(0).expect("complete tables")[0];
        assert_eq!(sequence.steps[0].swing, None);
    }

    #[test]
    fn a_step_keeps_what_the_script_asks_of_the_borg_when_it_starts() {
        let scripts = [
            0,
            2,
            0,
            2, // one group, one script
            CALL_PROGRAM,
            0,
            7,
            0,
            CALL_PROGRAM,
            0,
            6,
            3, // two calls
            0,
            8,
            0,
            5, // five ticks
            0,
            9,
            0,
            7, // seven ticks, last step
        ];
        let table = ScriptTable {
            scripts: table(&scripts),
            descriptors: DescriptorTables {
                own: table(&[]),
                shared: table(&[]),
                movements: 0,
            },
            scales: SCALES,
            cues: None,
        };
        let steps = &table.sequences(0).expect("complete tables")[0].steps;
        let asked = [(7, 0), (6, 3)].map(|(number, value)| ScriptCall { number, value });
        assert_eq!(
            (steps[0].calls.as_slice(), steps[1].calls.len()),
            (asked.as_slice(), 0)
        );
    }

    #[test]
    fn a_script_says_what_can_cut_it_short() {
        let scripts = [
            0, 2, 0, 2, // one group, one script
            12, 1, 0x40, 0, // opens one
            0, 8, 0, 5, // five ticks
            12, 1, 0x40, 0, // opens it again
            12, 0, 0xff, 0, // closes all of them
            0, 1, 0xff, 0xff, // last step
        ];
        let table = ScriptTable {
            scripts: table(&scripts),
            descriptors: DescriptorTables {
                own: table(&[]),
                shared: table(&[]),
                movements: 0,
            },
            scales: SCALES,
            cues: None,
        };
        let steps = &table.sequences(0).expect("complete tables")[0].steps;
        assert_eq!((steps[0].opened_cancels, steps[0].closed_cancels), (0x40, 0));
        assert_eq!((steps[1].opened_cancels, steps[1].closed_cancels), (0, 0xff));
    }

    #[test]
    fn a_movement_goes_on_past_a_loop_that_its_program_leaves() {
        let descriptors = descriptors();
        let lengths = |drive: u8| {
            let scripts = [
                0, 2, 0, 2, // one group, one script
                1, 0, 1, 2, 10, 0, 0xff, 0xff, // a clip that repeats
                3, drive, 0, 0, 0, 0, 0xff, 0xff, // what it tells the program
                0, 0, 0xff, 0xff, // end of the clip
                0, 1, 0xff, 0xff, // end of the clip, last step
            ];
            let table = ScriptTable {
                scripts: table(&scripts),
                descriptors: DescriptorTables {
                    own: table(&descriptors),
                    shared: table(&[]),
                    movements: 0,
                },
                scales: SCALES,
                cues: None,
            };
            let steps = table.movement_at(0, 0).expect("complete tables").steps;
            steps.iter().map(|step| step.lasts).collect::<Vec<_>>()
        };
        assert_eq!(lengths(1), [StepLength::Forever]);
        assert_eq!(lengths(2), [StepLength::Forever, StepLength::Clip]);
    }

    #[test]
    fn a_script_can_go_on_past_its_last_step() {
        let scripts = [
            0, 2, 0, 2, // one group, one script
            0, 9, 0, 5, // five ticks, the last step
            0, 9, 0, 7, // seven ticks, a last step again
        ];
        let table = ScriptTable {
            scripts: table(&scripts),
            descriptors: DescriptorTables {
                own: table(&[]),
                shared: table(&[]),
                movements: 0,
            },
            scales: SCALES,
            cues: None,
        };
        assert_eq!(table.movement_at(0, 0).expect("complete tables").steps.len(), 1);
        let steps = table
            .continued_sequence_at(0, 0, 1)
            .expect("complete tables")
            .steps;
        let steps: Vec<_> = steps.iter().map(|step| (step.lasts, step.waits)).collect();
        assert_eq!(
            steps,
            [(StepLength::Ticks(5.0), true), (StepLength::Ticks(7.0), false)]
        );
    }

    #[test]
    fn a_script_that_goes_back_repeats() {
        let scripts = [
            0, 2, 0, 2, // one group, one script
            0, 8, 0, 5, // five ticks
            0, 8, 0, 7, // seven ticks
            6, 0, 0, 6, // back to the seven ticks
        ];
        let table = ScriptTable {
            scripts: table(&scripts),
            descriptors: DescriptorTables {
                own: table(&[]),
                shared: table(&[]),
                movements: 0,
            },
            scales: SCALES,
            cues: None,
        };
        let sequence = &table.sequences(0).expect("complete tables")[0];
        assert_eq!((sequence.steps.len(), sequence.repeats_from), (2, Some(1)));
        assert!(!sequence.steps[1].repeats);
    }

    #[test]
    fn a_script_that_goes_back_inside_a_step_repeats_from_then_on() {
        let scripts = [
            0, 2, 0, 2, // one group, one script
            8, 0, 0, 0, // the feet
            0, 8, 0, 7, // seven ticks
            6, 0, 0, 6, // back to the seven ticks
        ];
        let table = ScriptTable {
            scripts: table(&scripts),
            descriptors: DescriptorTables {
                own: table(&[]),
                shared: table(&[]),
                movements: 0,
            },
            scales: SCALES,
            cues: None,
        };
        let sequence = &table.sequences(0).expect("complete tables")[0];
        let repeats: Vec<_> = sequence.steps.iter().map(|step| step.repeats).collect();
        assert_eq!((repeats, sequence.repeats_from), (vec![false, true], Some(1)));
    }
}
