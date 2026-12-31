use std::sync::Arc;

use capsule_content::asset::{AssetReference, PictureReference};
use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::trail::TrailDefinition;
use capsule_model::scene::{Filling, Framing, PictureArea, SceneFile, ScreenPart};
use capsule_script::convert::{number, truth, whole_number};
use capsule_script::engine::DescribedFunctions as _;
use glam::{UVec2, Vec3};
use rhai::{Array, Dynamic, Engine, INT, Map};

use super::ScreenState;
use super::failure::{Outcome, decimal, failure, mismatch, vector};
use super::fitting_field::{filling, filling_name, hold, own, told};
use super::handle_field::{HandleField, register_fields};
use crate::board::{
    Actor, ActorTrail, Layer, LayerCamera, LightChange, LightShare, ModelSource, OwnFitting, Shared, Text,
};
use crate::shelf::BorgOnShow;

const COLOUR: &str = "a list of red, green and blue";
const AREA: &str = "the left, the top, the width and the height of a part of a picture";
const PART: &str = "the left, the top, the width and the height of a part of the screen";

const FIELDS: &[HandleField<Layer>] = &[
    HandleField {
        name: "visible",
        comment: "Whether the layer is drawn.",
        read: |layer| layer.is_visible.into(),
        write: Some(|layer, value| truth(value).map(|value| layer.is_visible = value)),
    },
    HandleField {
        name: "sorted",
        comment: "Whether the surfaces that let see through them are drawn from the farthest, instead of piece by piece.",
        read: |layer| layer.is_sorted.into(),
        write: Some(|layer, value| truth(value).map(|value| layer.is_sorted = value)),
    },
    HandleField {
        name: "in_turn",
        comment: "Whether every surface is drawn piece by piece, the opaque ones included.",
        read: |layer| layer.is_in_turn.into(),
        write: Some(|layer, value| truth(value).map(|value| layer.is_in_turn = value)),
    },
    HandleField {
        name: "has_haze",
        comment: "Whether the haze hides what is far.",
        read: |layer| layer.has_haze.into(),
        write: Some(|layer, value| truth(value).map(|value| layer.has_haze = value)),
    },
    HandleField {
        name: "part",
        comment: "The part of the screen it is drawn on: its left, its top, its width and its height, from 0 to 1.",
        read: |layer| {
            let ScreenPart { corner, size } = layer.part;
            Array::from([corner.x, corner.y, size.x, size.y].map(Dynamic::from)).into()
        },
        write: Some(|layer, value| {
            let shares: Array = value.clone().try_cast().ok_or(PART)?;
            let shares: Vec<f32> = shares.iter().filter_map(|share| number(share).ok()).collect();
            let shares = <[f32; 4]>::try_from(shares).map_err(|_| PART)?;
            layer.part = shares.into();
            Ok(())
        }),
    },
    HandleField {
        name: "is_alone",
        comment: "Whether what it shows is made for a picture of its own, instead of for a part of one.",
        read: |layer| layer.is_alone.into(),
        write: Some(|layer, value| truth(value).map(|value| layer.is_alone = value)),
    },
    HandleField {
        name: "hold",
        comment: "How much what it shows goes with the sides of a wider picture, across then upwards.",
        read: |layer| told(layer.fitting.hold),
        write: Some(|layer, value| hold(value).map(|value| layer.fitting.hold = value)),
    },
    HandleField {
        name: "fit",
        comment: "How what it shows takes the room of a wider picture: `whole`, `reaching`, `across`, `upwards`, `stretched` or `covering`.",
        read: |layer| filling_name(layer.fitting.filling).into(),
        write: Some(|layer, value| filling(value).map(|value| layer.fitting.filling = value)),
    },
    HandleField {
        name: "camera_frame",
        comment: "The frame of the movement of the camera of a scene, or nothing.",
        read: |layer| match layer.camera {
            LayerCamera::Scene { frame, .. } => frame.into(),
            LayerCamera::Flat | LayerCamera::Free { .. } => Dynamic::UNIT,
        },
        write: Some(|layer, value| {
            let value = number(value)?;
            if let LayerCamera::Scene { frame, .. } = &mut layer.camera {
                *frame = value;
            }
            Ok(())
        }),
    },
    HandleField {
        name: "camera_shift",
        comment: "How far the camera of a scene is from its movement on each axis, or nothing.",
        read: |layer| match layer.camera {
            LayerCamera::Scene { shift, .. } => axes(Some(shift)),
            LayerCamera::Flat | LayerCamera::Free { .. } => axes(None),
        },
        write: Some(|layer, value| {
            let value = value.clone().try_cast().and_then(|value| vector(&value).ok());
            let value = value.ok_or("how far the camera is from its movement on each axis")?;
            if let LayerCamera::Scene { shift, .. } = &mut layer.camera {
                *shift = value;
            }
            Ok(())
        }),
    },
    HandleField {
        name: "camera_eye",
        comment: "Where the camera is now, on each axis, or nothing in a flat layer.",
        read: |layer| axes(layer.camera.moment().map(|moment| moment.eye)),
        write: None,
    },
    HandleField {
        name: "camera_focus",
        comment: "What the camera looks at now, on each axis, or nothing in a flat layer.",
        read: |layer| axes(layer.camera.moment().map(|moment| moment.focus)),
        write: None,
    },
    HandleField {
        name: "camera_length",
        comment: "Length of the movement of the camera, in frames.",
        read: |layer| layer.camera.length().into(),
        write: None,
    },
    HandleField {
        name: "field_of_view",
        comment: "Field of view of the camera now, in degrees, or nothing in a flat layer.",
        read: |layer| match layer.camera.moment() {
            Some(moment) => moment.field_of_view.into(),
            None => Dynamic::UNIT,
        },
        write: None,
    },
    HandleField {
        name: "camera_animation",
        comment: "Position of the movement of the camera of a scene, or nothing.",
        read: |layer| match layer.camera {
            LayerCamera::Scene { animation, .. } => (animation as INT).into(),
            LayerCamera::Flat | LayerCamera::Free { .. } => Dynamic::UNIT,
        },
        write: Some(|layer, value| {
            let value = usize::try_from(whole_number(value)?).map_err(|_| "the position of a movement")?;
            if let LayerCamera::Scene { animation, .. } = &mut layer.camera {
                *animation = value;
            }
            Ok(())
        }),
    },
];

/// A layer, and the screen it belongs to.
#[derive(Debug, Clone)]
pub(super) struct LayerHandle {
    pub(super) layer: Shared<Layer>,
    pub(super) screen: Shared<ScreenState>,
    /// Where what is added through it goes on a picture of another shape.
    pub(super) fitting: OwnFitting,
}

/// Gives the scripts what they need to fill a layer.
pub(super) fn register(engine: &mut Engine) {
    engine
        .register_type_with_name::<LayerHandle>("Layer")
        .describe_get("spread", "Width and height of what the layer shows, 1 being those of what the original shows.", |handle: &mut LayerHandle| {
            let whole = handle.screen.lock().spread;
            let layer = handle.layer.lock();
            if !layer.is_alone {
                return told(whole);
            }
            let picture = Framing::ORIGINAL_ASPECT_RATIO * whole.x / whole.y;
            told(Framing::alone(layer.part, picture).spread)
        })
        .describe_fn("held", ["layer", "sides"], "The same layer, what is added through it going with the sides of a wider picture.\n`sides` tells how much, across then upwards, from -1 to 1.", |handle: &mut LayerHandle, sides: Dynamic| {
            let hold = own(&sides, hold).map_err(|expected| mismatch(expected, sides.type_name()))?;
            let fitting = OwnFitting {
                hold,
                ..handle.fitting
            };
            Outcome::Ok(LayerHandle {
                fitting,
                ..handle.clone()
            })
        })
        .describe_fn("fitted", ["layer", "filling"], "The same layer, what is added through it taking the room around it in a way: `whole`, `reaching`, `across`, `upwards`, `stretched` or `covering`.", |handle: &mut LayerHandle, name: Dynamic| {
            let filling = own(&name, filling).map_err(|expected| mismatch(expected, name.type_name()))?;
            let fitting = OwnFitting {
                filling,
                ..handle.fitting
            };
            Outcome::Ok(LayerHandle {
                fitting,
                ..handle.clone()
            })
        })
        .describe_fn("opened", ["layer", "seam"], "The same layer, what is added through it reaching the sides of the picture by opening at a place across.", |handle: &mut LayerHandle, seam: Dynamic| {
            let fitting = OwnFitting {
                filling: Some(Filling::Reaching),
                seam: Some(decimal(&seam)?),
                ..handle.fitting
            };
            Outcome::Ok(LayerHandle {
                fitting,
                ..handle.clone()
            })
        })
        .describe_fn("opened_upwards", ["layer", "seam"], "The same layer, what is added through it reaching the sides of the picture by opening at a place upwards.", |handle: &mut LayerHandle, seam: Dynamic| {
            let fitting = OwnFitting {
                filling: Some(Filling::Reaching),
                seam_upwards: Some(decimal(&seam)?),
                ..handle.fitting
            };
            Outcome::Ok(LayerHandle {
                fitting,
                ..handle.clone()
            })
        })
        .describe_fn("reaching_from", ["layer", "rim"], "The same layer, what is added through it reaching the sides of the picture from a distance to its middle.", |handle: &mut LayerHandle, rim: Dynamic| {
            let fitting = OwnFitting {
                filling: Some(Filling::Reaching),
                rim: Some(decimal(&rim)?),
                ..handle.fitting
            };
            Outcome::Ok(LayerHandle {
                fitting,
                ..handle.clone()
            })
        })
        .describe_fn("actor", ["layer", "scene", "piece"], "Adds a piece of a scene over the others.\n`scene` is one of those of the screen, and `piece` a position in it.", |handle: &mut LayerHandle, scene: &str, piece: INT| {
            actor(handle, scene, piece)
        })
        .describe_fn("actor", ["layer", "scene", "piece", "picture"], "Adds a piece of a scene over the others, with another picture on it.", |handle: &mut LayerHandle, scene: &str, piece: INT, picture: Dynamic| {
                repainted(handle, scene, piece, &picture)
            },
        )
        .describe_fn("picture", ["layer", "picture"], "Adds a picture that a definition names, over the others.", |handle: &mut LayerHandle, picture: Dynamic| {
            let picture: PictureReference = rhai::serde::from_dynamic(&picture)?;
            let scene = scene_of(handle, &picture.scene)?;
            add_actor(handle, picture.scene.into(), scene, picture.piece)
        })
        .describe_fn("picture", ["layer", "picture", "area"], "Adds a part of a picture over the others: its left, its top, its width and its height in pixels.", |handle: &mut LayerHandle, picture: Dynamic, area: Array| {
                let picture: PictureReference = rhai::serde::from_dynamic(&picture)?;
                let area = picture_area(area)?;
                let made = handle.screen.lock().shelf.picture_area(picture, area);
                let (source, scene) = made.map_err(failure)?;
                add_actor(handle, source, scene, 0)
            },
        )
        .describe_fn("plain", ["layer"], "Adds a plain square over the others, to give it a size and a colour.", |handle: &mut LayerHandle| {
            let (source, scene) = handle.screen.lock().shelf.plain();
            add_actor(handle, source, scene, 0)
        })
        .describe_fn("shade", ["layer", "top", "bottom"], "Adds a square whose opacity goes from one at its top to another at its bottom, from 0 to 255.", |handle: &mut LayerHandle, top: INT, bottom: INT| {
            let top = u8::try_from(top).map_err(failure)?;
            let bottom = u8::try_from(bottom).map_err(failure)?;
            let (source, scene) = handle.screen.lock().shelf.shade(top, bottom);
            add_actor(handle, source, scene, 0)
        })
        .describe_fn("pictures", ["layer", "scene"], "Adds every piece of a scene of the screen over the others.", |handle: &mut LayerHandle, scene: &str| {
            let (asset, scene) = handle.screen.lock().scene(scene)?;
            pictures(handle, asset, &scene)
        })
        .describe_fn("pictures", ["layer", "scene"], "Adds every piece of a scene that a definition names over the others.", |handle: &mut LayerHandle, scene: Map| {
            let asset: AssetReference = rhai::serde::from_dynamic(&scene.into())?;
            let scene = scene_of(handle, &asset)?;
            pictures(handle, asset, &scene)
        })
        .describe_fn("borg", ["layer", "borg", "colour", "movement", "rules"], "Adds a borg that acts as in a battle, starting with a movement.", |handle: &mut LayerHandle, borg: &str, colour: &str, movement: &str, rules: &str| {
                let borg = BorgOnShow {
                    borg: borg.parse().map_err(failure)?,
                    colour: colour.to_owned(),
                    movement: movement.to_owned(),
                    movement_of: None,
                    rules: rules.parse().map_err(failure)?,
                };
                let read = handle.screen.lock().shelf.borg(&borg);
                let (source, scene, shown) = read.map_err(failure)?;
                let actor = add_actor(handle, source, scene, 0)?;
                actor.lock().borg = Some(Shared::new(shown));
                Outcome::Ok(actor)
            },
        )
        .describe_fn("trail", ["layer", "carrier", "trail", "rules"], "Adds the trail that a piece leaves behind it.", |handle: &mut LayerHandle, carrier: Shared<Actor>, trail: Dynamic, rules: &str| {
                let definition: TrailDefinition = rhai::serde::from_dynamic(&trail)?;
                let rules: DefinitionId = rules.parse().map_err(failure)?;
                let made = handle.screen.lock().shelf.ribbon(&rules, definition.picture);
                let (source, scene) = made.map_err(failure)?;
                let ribbon = add_actor(handle, source, scene, 0)?;
                ribbon.lock().trail = Some(ActorTrail::new(carrier, definition));
                Outcome::Ok(ribbon)
            },
        )
        .describe_fn("remove", ["layer", "actor"], "Takes a piece away from the layer.", |handle: &mut LayerHandle, actor: Shared<Actor>| {
            handle.layer.lock().actors.retain(|other| !other.is(&actor));
        })
        .describe_fn("remove", ["layer", "text"], "Takes a text away from the layer.", |handle: &mut LayerHandle, text: Shared<Text>| {
            handle.layer.lock().texts.retain(|other| !other.is(&text));
        })
        .describe_fn("clear", ["layer"], "Takes everything away from the layer.", |handle: &mut LayerHandle| {
            handle.layer.lock().clear();
        })
        .describe_fn("text", ["layer", "file", "group", "number"], "Adds a text of a file of the screen, by its group and its number.", |handle: &mut LayerHandle, file: &str, group: INT, number: INT| {
                let text = handle.screen.lock().text(file, [group, number])?;
                Outcome::Ok(add_text(handle, text))
            },
        )
        .describe_fn("has_text", ["layer", "file", "group", "number"], "Whether a file of the screen has a text, by its group and its number.", |handle: &mut LayerHandle, file: &str, group: INT, number: INT| {
            handle.screen.lock().has_text(file, [group, number])
        })
        .describe_fn("write", ["layer", "file", "written"], "Adds a text that the script writes with the letters of a file of the screen, `{0}` being a variable and `{colour 21}` giving its colour to what follows.", |handle: &mut LayerHandle, file: &str, written: &str| {
            let text = handle.screen.lock().written(file, written)?;
            Outcome::Ok(add_text(handle, text))
        })
        .describe_fn("letter", ["layer", "style", "name"], "Adds a drawn letter, by the name it has in its style.", |handle: &mut LayerHandle, style: &str, name: &str| {
            let style: DefinitionId = style.parse().map_err(failure)?;
            let made = handle.screen.lock().shelf.lettering(&style, name);
            let (source, scene) = made.map_err(failure)?;
            add_actor(handle, source, scene, 0)
        })
        .describe_fn("letter_width", ["layer", "style", "name"], "How wide a drawn letter is at its usual size.", |handle: &mut LayerHandle, style: &str, name: &str| {
            let style: DefinitionId = style.parse().map_err(failure)?;
            let width = handle.screen.lock().shelf.lettering_width(&style, name);
            width.map_err(failure)
        })
        .describe_fn("raise", ["layer", "actor"], "Draws a piece over all the others.", |handle: &mut LayerHandle, actor: Shared<Actor>| {
            let mut layer = handle.layer.lock();
            layer.actors.retain(|other| !other.is(&actor));
            layer.actors.push(actor);
        })
        .describe_fn("look_with", ["layer", "scene"], "Sees the layer from the camera of a scene, from its first movement.", |handle: &mut LayerHandle, scene: &str| {
            look_with(handle, scene, None)
        })
        .describe_fn("look_with", ["layer", "scene", "field_of_view"], "Sees the layer from the camera of a scene, with another field of view in degrees.", |handle: &mut LayerHandle, scene: &str, field_of_view: Dynamic| {
                look_with(handle, scene, Some(decimal(&field_of_view)?))
            },
        )
        .describe_fn("look", ["layer", "eye", "focus", "field_of_view"], "Sees the layer from a place to another one, with a field of view in degrees.", |handle: &mut LayerHandle, eye: Array, focus: Array, field_of_view: Dynamic| {
                look(handle, &eye, &focus, [decimal(&field_of_view)?, 0.0])
            },
        )
        .describe_fn("look", ["layer", "eye", "focus", "field_of_view", "roll"], "Sees the layer from a place to another one, the camera leaning by some degrees.", |handle: &mut LayerHandle, eye: Array, focus: Array, field_of_view: Dynamic, roll: Dynamic| {
                look(handle, &eye, &focus, [decimal(&field_of_view)?, decimal(&roll)?])
            },
        )
        .describe_fn("light_with", ["layer", "scene"], "Lights the layer with the lights of a scene of the screen.", |handle: &mut LayerHandle, scene: &str| {
            let scene = scene_named(handle, scene)?;
            handle.layer.lock().lights = Some(scene);
            Outcome::Ok(())
        })
        .describe_fn("light_with", ["layer", "scene"], "Lights the layer with the lights of a scene that a definition names.", |handle: &mut LayerHandle, scene: Map| {
            let scene: AssetReference = rhai::serde::from_dynamic(&scene.into())?;
            let scene = scene_of(handle, &scene)?;
            handle.layer.lock().lights = Some(scene);
            Outcome::Ok(())
        })
        .describe_fn("haze_with", ["layer", "scene"], "Gives the layer the haze of a scene, instead of the one of its lights.", |handle: &mut LayerHandle, scene: &str| {
            let scene = scene_named(handle, scene)?;
            handle.layer.lock().haze = Some(scene);
            Outcome::Ok(())
        })
        .describe_fn("share_lights", ["layer", "shares"], "Tells which light reaches each piece: a list of `light` with groups of `pieces`, from the first to the last.", |handle: &mut LayerHandle, shares: Array| {
            let shares: Vec<LightShare> = rhai::serde::from_dynamic(&shares.into())?;
            handle.layer.lock().light_shares = Some(shares);
            Outcome::Ok(())
        })
        .describe_fn("change_lights", ["layer", "colours", "share"], "Makes the lights go some of the way to other colours, `share` going from 0 to 1.", |handle: &mut LayerHandle, colours: Array, share: Dynamic| change_lights(handle, colours, &share),
        )
        .describe_fn("shade", ["layer", "colour", "opacity"], "Covers the layers before this one with a colour.", |handle: &mut LayerHandle, colour: Array, opacity: Dynamic| {
                let shade = vector(&colour)?.extend(decimal(&opacity)?);
                handle.layer.lock().shade = shade;
                Outcome::Ok(())
            },
        )
        .describe_fn("project", ["layer", "actor"], "Where a flat layer shows a piece of this one: `x`, `y`, and `z` from 0 near the camera to 1 far away.", |handle: &mut LayerHandle, actor: Shared<Actor>| {
            let place = actor.lock().place();
            project(handle, place)
        });
    register_fields(engine, FIELDS, |handle: &LayerHandle| &handle.layer);
}

fn scene_named(handle: &LayerHandle, name: &str) -> Outcome<Arc<SceneFile>> {
    let (_, scene) = handle.screen.lock().scene(name)?;
    Ok(scene)
}

/// A scene a definition names.
fn scene_of(handle: &LayerHandle, asset: &AssetReference) -> Outcome<Arc<SceneFile>> {
    handle.screen.lock().shelf.scene(asset).map_err(failure)
}

/// Adds every piece of a scene over the others.
fn pictures(handle: &LayerHandle, asset: AssetReference, scene: &Arc<SceneFile>) -> Outcome<Array> {
    let source = ModelSource::from(asset);
    (0..scene.pieces.len())
        .map(|piece| add_actor(handle, source.clone(), Arc::clone(scene), piece).map(Dynamic::from))
        .collect()
}

/// Adds a piece of a scene over the others.
fn actor(handle: &LayerHandle, scene: &str, piece: INT) -> Outcome<Shared<Actor>> {
    let (asset, scene) = handle.screen.lock().scene(scene)?;
    add_actor(handle, asset.into(), scene, position(piece)?)
}

/// Adds a piece of a scene over the others, with another picture on it.
fn repainted(handle: &LayerHandle, scene: &str, piece: INT, picture: &Dynamic) -> Outcome<Shared<Actor>> {
    let picture: PictureReference = rhai::serde::from_dynamic(picture)?;
    let piece = position(piece)?;
    let (source, scene) = {
        let screen = handle.screen.lock();
        let (asset, _) = screen.scene(scene)?;
        screen.shelf.repainted(&asset, piece, picture).map_err(failure)?
    };
    add_actor(handle, source, scene, 0)
}

fn picture_area(area: Array) -> Outcome<PictureArea> {
    let pixels = area.into_iter().map(|value| {
        let pixels = whole_number(&value)
            .ok()
            .and_then(|value| u32::try_from(value).ok());
        pixels.ok_or_else(|| mismatch(AREA, value.type_name()))
    });
    let pixels: Vec<u32> = pixels.collect::<Outcome<_>>()?;
    let [left, top, width, height] = pixels[..] else {
        return Err(mismatch(AREA, "a list of another length"));
    };
    Ok(PictureArea {
        corner: UVec2::new(left, top),
        size: UVec2::new(width, height),
    })
}

fn position(piece: INT) -> Outcome<usize> {
    usize::try_from(piece).map_err(|_| mismatch("the position of a piece", "a negative number"))
}

fn add_actor(
    handle: &LayerHandle,
    source: ModelSource,
    scene: Arc<SceneFile>,
    piece: usize,
) -> Outcome<Shared<Actor>> {
    let count = scene.pieces.len();
    if piece >= count {
        let expected = format!("a piece among the {count} of {source}");
        return Err(mismatch(&expected, "none"));
    }
    let actor = Shared::new(Actor {
        fitting: handle.fitting,
        ..Actor::new(source, scene, piece)
    });
    handle.layer.lock().actors.push(actor.clone());
    Ok(actor)
}

/// Adds a text over the others.
fn add_text(handle: &LayerHandle, text: Text) -> Shared<Text> {
    let text = Shared::new(Text {
        fitting: handle.fitting,
        ..text
    });
    handle.layer.lock().texts.push(text.clone());
    text
}

/// Makes the lights of a layer go some of the way to other colours.
fn change_lights(handle: &LayerHandle, colours: Array, share: &Dynamic) -> Outcome<()> {
    let colours = colours.into_iter().map(|colour| {
        let channels = colour.into_array().map_err(|actual| mismatch(COLOUR, actual))?;
        vector(&channels)
    });
    let change = LightChange {
        colours: colours.collect::<Outcome<_>>()?,
        share: decimal(share)?.clamp(0.0, 1.0),
    };
    handle.layer.lock().light_change = change;
    Ok(())
}

/// Sees a layer from the camera of a scene.
fn look_with(handle: &LayerHandle, scene: &str, field_of_view: Option<f32>) -> Outcome<()> {
    let camera = LayerCamera::Scene {
        scene: scene_named(handle, scene)?,
        animation: 0,
        frame: 0.0,
        field_of_view,
        shift: Vec3::ZERO,
    };
    handle.layer.lock().camera = camera;
    Ok(())
}

fn look(handle: &LayerHandle, eye: &Array, focus: &Array, [field_of_view, roll]: [f32; 2]) -> Outcome<()> {
    let camera = LayerCamera::Free {
        eye: vector(eye)?,
        focus: vector(focus)?,
        field_of_view,
        roll,
    };
    handle.layer.lock().camera = camera;
    Ok(())
}

/// Where a flat layer shows a place of this one.
fn project(handle: &LayerHandle, place: Vec3) -> Map {
    let seen = {
        let layer = handle.layer.lock();
        layer.camera.project(place, layer.part)
    };
    told_place(seen)
}

/// The three parts of something of a camera, or nothing without any.
fn axes(parts: Option<Vec3>) -> Dynamic {
    parts.map_or(Dynamic::UNIT, |parts| {
        Array::from(parts.to_array().map(Dynamic::from)).into()
    })
}

/// A place, as the scripts read it.
pub(super) fn told_place(place: Vec3) -> Map {
    [("x", place.x), ("y", place.y), ("z", place.z)]
        .into_iter()
        .map(|(axis, value)| (axis.into(), value.into()))
        .collect()
}
