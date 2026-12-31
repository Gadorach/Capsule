use capsule_script::convert::{number, truth, whole_number};
use capsule_script::engine::DescribedFunctions as _;
use glam::{Affine3A, EulerRot, Mat3, Quat, Vec3};
use rhai::{Array, Dynamic, Engine, INT};

use super::failure::{Outcome, colour, failure, mismatch, pair, vector};
use super::fitting_field::{filling, filling_name, hold, own, told};
use super::handle_field::{HandleField, register_fields};
use crate::board::{Actor, Shared, Widening};

const POSITION: &str = "the position of a movement";
const JOINT: &str = "the position of a joint";

/// A number of an actor made of three, one for each axis.
type VectorField = fn(&mut Actor) -> &mut Option<Vec3>;

const FIELDS: &[HandleField<Actor>] = &[
    HandleField {
        name: "visible",
        comment: "Whether the piece is drawn.",
        read: |actor| actor.is_visible.into(),
        write: Some(|actor, value| truth(value).map(|value| actor.is_visible = value)),
    },
    HandleField {
        name: "x",
        comment: "Its place on the X axis of the scene.",
        read: |actor| {
            actor
                .translation
                .unwrap_or_else(|| actor.rest_translation())
                .x
                .into()
        },
        write: Some(|actor, value| write_translation(actor, value, 0)),
    },
    HandleField {
        name: "y",
        comment: "Its place on the Y axis of the scene.",
        read: |actor| {
            actor
                .translation
                .unwrap_or_else(|| actor.rest_translation())
                .y
                .into()
        },
        write: Some(|actor, value| write_translation(actor, value, 1)),
    },
    HandleField {
        name: "z",
        comment: "Its place on the Z axis of the scene.",
        read: |actor| {
            actor
                .translation
                .unwrap_or_else(|| actor.rest_translation())
                .z
                .into()
        },
        write: Some(|actor, value| write_translation(actor, value, 2)),
    },
    HandleField {
        name: "turn_x",
        comment: "Its angle in degrees around the X axis.",
        read: |actor| actor.rotation.unwrap_or_else(|| actor.rest_rotation()).x.into(),
        write: Some(|actor, value| write_rotation(actor, value, 0)),
    },
    HandleField {
        name: "turn_y",
        comment: "Its angle in degrees around the Y axis.",
        read: |actor| actor.rotation.unwrap_or_else(|| actor.rest_rotation()).y.into(),
        write: Some(|actor, value| write_rotation(actor, value, 1)),
    },
    HandleField {
        name: "turn_z",
        comment: "Its angle in degrees around the Z axis.",
        read: |actor| actor.rotation.unwrap_or_else(|| actor.rest_rotation()).z.into(),
        write: Some(|actor, value| write_rotation(actor, value, 2)),
    },
    HandleField {
        name: "size",
        comment: "Its size, the same on every axis once it is given.",
        read: |actor| {
            let scale = actor.scale.unwrap_or_else(|| actor.rest_scale());
            scale.max_element().into()
        },
        write: Some(|actor, value| number(value).map(|value| actor.scale = Some(Vec3::splat(value)))),
    },
    HandleField {
        name: "zoom",
        comment: "What its size is multiplied by, even when its movement changes it.",
        read: |actor| actor.zoom.into(),
        write: Some(|actor, value| number(value).map(|value| actor.zoom = value)),
    },
    HandleField {
        name: "width",
        comment: "Its size on the X axis.",
        read: |actor| actor.scale.unwrap_or_else(|| actor.rest_scale()).x.into(),
        write: Some(|actor, value| write_scale(actor, value, 0)),
    },
    HandleField {
        name: "height",
        comment: "Its size on the Y axis.",
        read: |actor| actor.scale.unwrap_or_else(|| actor.rest_scale()).y.into(),
        write: Some(|actor, value| write_scale(actor, value, 1)),
    },
    HandleField {
        name: "depth",
        comment: "Its size on the Z axis.",
        read: |actor| actor.scale.unwrap_or_else(|| actor.rest_scale()).z.into(),
        write: Some(|actor, value| write_scale(actor, value, 2)),
    },
    HandleField {
        name: "spin_x",
        comment: "Its turn in degrees around its own X axis, after all the others.",
        read: |actor| actor.spin.x.into(),
        write: Some(|actor, value| number(value).map(|value| actor.spin.x = value)),
    },
    HandleField {
        name: "spin_y",
        comment: "Its turn in degrees around its own Y axis, after all the others.",
        read: |actor| actor.spin.y.into(),
        write: Some(|actor, value| number(value).map(|value| actor.spin.y = value)),
    },
    HandleField {
        name: "spin_z",
        comment: "Its turn in degrees around its own Z axis, after all the others.",
        read: |actor| actor.spin.z.into(),
        write: Some(|actor, value| number(value).map(|value| actor.spin.z = value)),
    },
    HandleField {
        name: "faces_camera",
        comment: "Whether its Y axis always goes to the camera.",
        read: |actor| actor.faces_camera.into(),
        write: Some(|actor, value| truth(value).map(|value| actor.faces_camera = value)),
    },
    HandleField {
        name: "leans_to_camera",
        comment: "Whether it leans until its Z axis goes to the camera.",
        read: |actor| actor.leans_to_camera.into(),
        write: Some(|actor, value| truth(value).map(|value| actor.leans_to_camera = value)),
    },
    HandleField {
        name: "is_flat",
        comment: "Whether it is turned as the camera is, as if it were drawn on the screen.",
        read: |actor| actor.is_flat.into(),
        write: Some(|actor, value| truth(value).map(|value| actor.is_flat = value)),
    },
    HandleField {
        name: "is_over_all",
        comment: "Whether it is drawn over what its layer has drawn before it, even where that is nearer.",
        read: |actor| actor.is_over_all.into(),
        write: Some(|actor, value| truth(value).map(|value| actor.is_over_all = value)),
    },
    HandleField {
        name: "is_early",
        comment: "Whether only what its layer has drawn before it is seen through it.",
        read: |actor| actor.is_early.into(),
        write: Some(|actor, value| truth(value).map(|value| actor.is_early = value)),
    },
    HandleField {
        name: "shows_hidden",
        comment: "Whether the joints that are hidden until something shows them are drawn too.",
        read: |actor| actor.shows_hidden.into(),
        write: Some(|actor, value| truth(value).map(|value| actor.shows_hidden = value)),
    },
    HandleField {
        name: "is_shown",
        comment: "Whether its movement shows its first joint now.",
        read: |actor| actor.is_shown().into(),
        write: None,
    },
    HandleField {
        name: "opacity",
        comment: "What its opacity is multiplied by.",
        read: |actor| actor.opacity.into(),
        write: Some(|actor, value| number(value).map(|value| actor.opacity = value)),
    },
    HandleField {
        name: "fit",
        comment: "How it takes the room of a wider picture, or nothing to do as its layer: `whole`, `reaching`, `across`, `upwards`, `stretched` or `covering`.",
        read: |actor| match actor.fitting.filling {
            Some(filling) => filling_name(filling).into(),
            None => Dynamic::UNIT,
        },
        write: Some(|actor, value| own(value, filling).map(|value| actor.fitting.filling = value)),
    },
    HandleField {
        name: "hold",
        comment: "How much it goes with the sides of a wider picture, across then upwards, or nothing to do as its layer.",
        read: |actor| actor.fitting.hold.map_or(Dynamic::UNIT, told),
        write: Some(|actor, value| own(value, hold).map(|value| actor.fitting.hold = value)),
    },
    HandleField {
        name: "red",
        comment: "What the red of its colours is multiplied by.",
        read: |actor| actor.colour.x.into(),
        write: Some(|actor, value| number(value).map(|value| actor.colour.x = value)),
    },
    HandleField {
        name: "green",
        comment: "What the green of its colours is multiplied by.",
        read: |actor| actor.colour.y.into(),
        write: Some(|actor, value| number(value).map(|value| actor.colour.y = value)),
    },
    HandleField {
        name: "blue",
        comment: "What the blue of its colours is multiplied by.",
        read: |actor| actor.colour.z.into(),
        write: Some(|actor, value| number(value).map(|value| actor.colour.z = value)),
    },
    HandleField {
        name: "frame",
        comment: "The frame of its movement.",
        read: |actor| actor.frame.into(),
        write: Some(|actor, value| number(value).map(|value| actor.frame = value)),
    },
    HandleField {
        name: "shape",
        comment: "The frame of its change of shape, which is the one of its movement until it is given.",
        read: |actor| actor.shape.unwrap_or(actor.frame).into(),
        write: Some(|actor, value| number(value).map(|value| actor.shape = Some(value))),
    },
    HandleField {
        name: "look",
        comment: "The frame of the change of its materials, which is the one of its movement until it is given.",
        read: |actor| actor.look.unwrap_or(actor.frame).into(),
        write: Some(|actor, value| number(value).map(|value| actor.look = Some(value))),
    },
    HandleField {
        name: "speed",
        comment: "Frames its movement goes on by at each tick.",
        read: |actor| actor.speed.into(),
        write: Some(|actor, value| number(value).map(|value| actor.speed = value)),
    },
    HandleField {
        name: "repeats",
        comment: "Whether its movement starts again at its end.",
        read: |actor| actor.repeats.into(),
        write: Some(|actor, value| truth(value).map(|value| actor.repeats = value)),
    },
    HandleField {
        name: "length",
        comment: "Length of its movement, in frames.",
        read: |actor| actor.length().into(),
        write: None,
    },
    HandleField {
        name: "is_over",
        comment: "Whether its movement has reached its last frame.",
        read: |actor| actor.is_over().into(),
        write: None,
    },
    HandleField {
        name: "clip",
        comment: "Name of the movement of a borg, or nothing.",
        read: |actor| {
            let clip = actor.of_borg(|borg| {
                let moment = borg.unit().state().body.animation.current();
                moment.map(|moment| moment.clip.clone())
            });
            clip.flatten().map_or(Dynamic::UNIT, Dynamic::from)
        },
        write: None,
    },
    HandleField {
        name: "mark",
        comment: "The last mark that the movement of a borg has passed, or nothing.",
        read: |actor| {
            let mark = actor.of_borg(|borg| borg.unit().state().body.sequence.mark);
            mark.map_or(Dynamic::UNIT, Dynamic::from)
        },
        write: None,
    },
    HandleField {
        name: "jets",
        comment: "The jets of a borg that burn now, by their numbers.",
        read: |actor| {
            let jets = actor.of_borg(|borg| borg.unit().state().body.jets.clone());
            let jets = jets.into_iter().flatten();
            jets.map(|jet| Dynamic::from(INT::from(jet)))
                .collect::<Array>()
                .into()
        },
        write: None,
    },
    HandleField {
        name: "piece",
        comment: "Position of the piece in its scene.",
        read: |actor| (actor.piece as INT).into(),
        write: Some(|actor, value| {
            let piece = whole_number(value)?;
            actor.piece = usize::try_from(piece).map_err(|_| "the position of a piece")?;
            Ok(())
        }),
    },
];

/// Gives the scripts what they need to move an actor.
pub(super) fn register(engine: &mut Engine) {
    engine
        .register_type_with_name::<Shared<Actor>>("Actor")
        .describe_fn("play", ["actor", "animation"], "Plays a movement of the piece once, from its first frame.\n`animation` is the position of the movement in the scene.", |actor: &mut Shared<Actor>, animation: INT| {
            play(actor, animation, false)
        })
        .describe_fn("play", ["actor", "movement"], "Plays a movement of a borg, by the name its rules give it.", |actor: &mut Shared<Actor>, movement: &str| {
            let actor = actor.lock();
            let borg = actor.borg.as_ref();
            let borg = borg.ok_or_else(|| mismatch("a borg", "something that only has movements"))?;
            borg.lock().play(movement).map_err(failure)
        })
        .describe_fn("repeat", ["actor", "animation"], "Plays a movement of the piece again and again, from its first frame.", |actor: &mut Shared<Actor>, animation: INT| {
            play(actor, animation, true)
        })
        .describe_fn("place", ["actor", "x", "y", "z"], "Puts the piece somewhere, instead of where its scene does.", |actor: &mut Shared<Actor>, x: Dynamic, y: Dynamic, z: Dynamic| place(actor, [x, y, z]),
        )
        .describe_fn("paint", ["actor", "red", "green", "blue"], "Gives a colour to the materials of the piece, instead of their own.\nEach part goes from 0 to 1.", |actor: &mut Shared<Actor>, red: Dynamic, green: Dynamic, blue: Dynamic| {
                let paint = colour(&[red, green, blue])?;
                actor.lock().paint = Some(paint);
                Outcome::Ok(())
            },
        )
        .describe_fn("shade", ["actor", "red", "green", "blue"], "Gives the colour the materials take in the shade, instead of their own.\nEach part goes from 0 to 1.", |actor: &mut Shared<Actor>, red: Dynamic, green: Dynamic, blue: Dynamic| {
                let shade = colour(&[red, green, blue])?;
                actor.lock().shade = Some(shade);
                Outcome::Ok(())
            },
        )
        .describe_fn("cover", ["actor", "red", "green", "blue"], "Hides the look of the piece under a single colour, whatever its materials and its lights.\nEach part goes from 0 to 1.", |actor: &mut Shared<Actor>, red: Dynamic, green: Dynamic, blue: Dynamic| {
                let cover = colour(&[red, green, blue])?;
                actor.lock().cover = Some(cover);
                Outcome::Ok(())
            },
        )
        .describe_fn("leave_out", ["actor", "joints"], "Hides some joints of the piece, by their positions, whatever its movement does.", |actor: &mut Shared<Actor>, joints: Array| {
            let joints = joints.iter().map(|joint| {
                let joint = whole_number(joint).map_err(|expected| mismatch(expected, joint.type_name()))?;
                joint_position(joint)
            });
            let joints = joints.collect::<Outcome<Vec<usize>>>()?;
            actor.lock().left_out = joints;
            Outcome::Ok(())
        })
        .describe_fn("widen", ["actor", "rim", "room"], "Widens the piece from its middle.\n`rim` is how far from the middle a side begins, and `room` how far it goes away, both across then upwards.", |actor: &mut Shared<Actor>, rim: Array, room: Array| {
            let widening = Widening {
                rim: pair(&rim)?,
                room: pair(&room)?,
            };
            actor.lock().widening = Some(widening);
            Outcome::Ok(())
        })
        .describe_fn("aim", ["actor", "along", "towards"], "Turns the Y axis of the piece along a direction, its Z axis going as much as it can to another one.", |actor: &mut Shared<Actor>, along: Array, towards: Array| {
                aim(actor, vector(&along)?, vector(&towards)?);
                Outcome::Ok(())
            },
        )
        .describe_fn("follow", ["actor", "other", "joint"], "Puts the piece where a joint of another one is now, with its turn and its size.", |actor: &mut Shared<Actor>, other: Shared<Actor>, joint: INT| {
                follow(actor, &other, joint, Affine3A::IDENTITY)
            },
        )
        .describe_fn("follow", ["actor", "other", "joint", "offset", "rotation"], "Puts the piece where a joint of another one is now, moved and turned in degrees from it.", |actor: &mut Shared<Actor>, other: Shared<Actor>, joint: INT, offset: Array, rotation: Array| {
                let [x, y, z] = vector(&rotation)?.map(f32::to_radians).to_array();
                let turn = Quat::from_euler(EulerRot::XYZ, x, y, z);
                let held = Affine3A::from_rotation_translation(turn, vector(&offset)?);
                follow(actor, &other, joint, held)
            },
        )
        .describe_fn("branch_end", ["actor", "branch"], "The joint at the end of a branch that leaves the first joint of the piece.", |actor: &mut Shared<Actor>, branch: INT| {
            let end = usize::try_from(branch)
                .ok()
                .and_then(|branch| actor.lock().branch_end(branch));
            end.map(|joint| joint as INT)
                .ok_or_else(|| mismatch("a branch of the piece", "none"))
        })
        .describe_fn("joint_in_slot", ["actor", "slot"], "The joint in a slot of the skeleton that every borg shares.", |actor: &mut Shared<Actor>, slot: INT| {
            let slot = usize::try_from(slot).ok();
            let joint = slot.and_then(|slot| actor.lock().joint_in_slot(slot));
            joint
                .map(|joint| joint as INT)
                .ok_or_else(|| mismatch("the slot of a joint of the piece", "none"))
        })
        .describe_fn("release", ["actor"], "Gives the piece its place, its angles and its size back.", |actor: &mut Shared<Actor>| {
            let mut actor = actor.lock();
            (actor.translation, actor.rotation, actor.scale) = (None, None, None);
        })
        .describe_fn("is", ["actor", "other"], "Whether both are the same piece of the screen.", |actor: &mut Shared<Actor>, other: Shared<Actor>| {
            actor.is(&other)
        });
    register_fields(engine, FIELDS, |actor: &Shared<Actor>| actor);
}

/// Starts a movement from its first frame.
fn play(actor: &Shared<Actor>, animation: INT, repeats: bool) -> Outcome<()> {
    let animation = usize::try_from(animation).map_err(|_| mismatch(POSITION, "a negative number"))?;
    let mut actor = actor.lock();
    actor.animation = Some(animation);
    actor.frame = 0.0;
    actor.speed = 1.0;
    actor.repeats = repeats;
    Ok(())
}

/// Turns the Y axis of an actor along a direction, its Z axis going as much as it can to another one.
fn aim(actor: &Shared<Actor>, along: Vec3, towards: Vec3) {
    let along = along.normalize_or(Vec3::Y);
    let side = along.cross(towards).normalize_or(Vec3::X);
    let turned = Mat3::from_cols(side, along, side.cross(along));
    let (z, y, x) = turned.to_euler(EulerRot::ZYX);
    actor.lock().rotation = Some(Vec3::new(x, y, z).map(f32::to_degrees));
}

/// Puts an actor where a joint of another one is, `held` being its place relative to the joint.
fn follow(actor: &Shared<Actor>, other: &Shared<Actor>, joint: INT, held: Affine3A) -> Outcome<()> {
    let joint = joint_position(joint)?;
    // The same actor cannot be locked twice.
    if !actor.is(other) {
        let other = other.lock().clone();
        actor.lock().follow(&other, joint, held);
    }
    Ok(())
}

fn joint_position(joint: INT) -> Outcome<usize> {
    usize::try_from(joint).map_err(|_| mismatch(JOINT, "a negative number"))
}

fn place(actor: &Shared<Actor>, place: [Dynamic; 3]) -> Outcome<()> {
    let mut translation = Vec3::ZERO;
    for (axis, value) in place.iter().enumerate() {
        translation[axis] = number(value).map_err(|expected| mismatch(expected, value.type_name()))?;
    }
    actor.lock().translation = Some(translation);
    Ok(())
}

fn write_translation(actor: &mut Actor, value: &Dynamic, axis: usize) -> Result<(), &'static str> {
    let rest = actor.rest_translation();
    write_axis(actor, |actor| &mut actor.translation, rest, value, axis)
}

fn write_rotation(actor: &mut Actor, value: &Dynamic, axis: usize) -> Result<(), &'static str> {
    let rest = actor.rest_rotation();
    write_axis(actor, |actor| &mut actor.rotation, rest, value, axis)
}

fn write_scale(actor: &mut Actor, value: &Dynamic, axis: usize) -> Result<(), &'static str> {
    let rest = actor.rest_scale();
    write_axis(actor, |actor| &mut actor.scale, rest, value, axis)
}

/// Changes one axis, the others staying as they are.
fn write_axis(
    actor: &mut Actor,
    field: VectorField,
    rest: Vec3,
    value: &Dynamic,
    axis: usize,
) -> Result<(), &'static str> {
    let value = number(value)?;
    field(actor).get_or_insert(rest)[axis] = value;
    Ok(())
}
