use capsule_content::definition::audio::SoundName;
use capsule_script::engine::DescribedFunctions as _;
use rhai::{Dynamic, Engine, INT, ImmutableString, Map};

use super::ScreenState;
use super::failure::{Outcome, decimal, mismatch};
use crate::board::{Shared, SoundMix, SoundOrder};

/// Makes an order from the name of what it is about.
type OrderMaker = fn(SoundName) -> SoundOrder;

/// Lets the scripts order what is heard.
pub(super) fn register(engine: &mut Engine) {
    let kinds: [(&str, &str, OrderMaker); 3] = [
        (
            "sound",
            "Plays a short sound, by its number or its name.",
            SoundOrder::Effect,
        ),
        (
            "music",
            "Plays a music instead of the one there is, by its number or its name.",
            SoundOrder::Music,
        ),
        (
            "jingle",
            "Plays a recorded piece once over the music, by its number or its name.",
            SoundOrder::Jingle,
        ),
    ];
    for (function, comment, order) in kinds {
        engine.describe_fn(
            function,
            ["screen", "sound"],
            comment,
            move |screen: &mut Shared<ScreenState>, name: Dynamic| -> Outcome<()> {
                screen.lock().hear(order(sound_name(&name)?));
                Ok(())
            },
        );
    }
    let voices = [
        (
            "voice",
            "Lets somebody say something, both by their number or their name.",
            false,
        ),
        (
            "voice_with_face",
            "The same, the face of who speaks being shown.",
            true,
        ),
    ];
    for (function, comment, shows_face) in voices {
        engine.describe_fn(
            function,
            ["screen", "speaker", "clip"],
            comment,
            move |screen: &mut Shared<ScreenState>, speaker: Dynamic, clip: Dynamic| -> Outcome<()> {
                screen.lock().hear(SoundOrder::Voice {
                    speaker: sound_name(&speaker)?,
                    clip: sound_name(&clip)?,
                    shows_face,
                });
                Ok(())
            },
        );
    }
    engine.describe_fn(
        "music",
        ["screen", "sound", "ticks"],
        "Plays a music once the one there is has faded for some ticks.",
        |screen: &mut Shared<ScreenState>, name: Dynamic, ticks: INT| -> Outcome<()> {
            let music = sound_name(&name)?;
            screen.lock().hear(SoundOrder::ChangeMusic { music, ticks });
            Ok(())
        },
    );
    engine
        .describe_get("voices", "What is being said.", |screen: &mut Shared<ScreenState>| {
            screen.lock().voices.clone()
        })
        .describe_fn("say", ["screen", "unit", "occasion"], "Lets a unit of the battle say something on an occasion.", |screen: &mut Shared<ScreenState>, unit: INT, occasion: ImmutableString| -> Outcome<()> {
                screen.lock().hear(speech(unit, &occasion, None)?);
                Ok(())
            },
        )
        .describe_fn("say", ["screen", "unit", "occasion", "variant"], "Lets a unit of the battle say one of its sentences on an occasion.", |screen: &mut Shared<ScreenState>,
             unit: INT,
             occasion: ImmutableString,
             variant: INT|
             -> Outcome<()> {
                screen.lock().hear(speech(unit, &occasion, Some(variant))?);
                Ok(())
            },
        )
        .describe_fn("mix_sounds", ["screen", "mix"], "Tells how loud everything is from now on: `music`, `effects` and `voices` from 0 to 1, and `is_mono`.", |screen: &mut Shared<ScreenState>, mix: Map| -> Outcome<()> {
                screen.lock().hear(SoundOrder::Mix(sound_mix(&mix)?));
                Ok(())
            },
        )
        .describe_fn("silence", ["screen", "ticks"], "Ends the music, which fades for some ticks.", |screen: &mut Shared<ScreenState>, ticks: INT| {
            screen.lock().hear(SoundOrder::Silence(ticks));
        })
        .describe_fn("end_sounds", ["screen"], "Ends every short sound at once.", |screen: &mut Shared<ScreenState>| {
            screen.lock().hear(SoundOrder::EndSounds);
        })
        .describe_fn("end_voices", ["screen", "ticks"], "Ends every voice, which fades for some ticks.", |screen: &mut Shared<ScreenState>, ticks: INT| {
            screen.lock().hear(SoundOrder::EndVoices(ticks));
        })
        .describe_fn("hush", ["screen"], "Makes everything quiet as during a pause, the music going on far away.", |screen: &mut Shared<ScreenState>| {
            screen.lock().hear(SoundOrder::Hush);
        })
        .describe_fn("unhush", ["screen"], "Ends the quiet of a pause.", |screen: &mut Shared<ScreenState>| {
            screen.lock().hear(SoundOrder::Unhush);
        });
}

/// How the player wants to hear the game, from the fields of a table.
fn sound_mix(mix: &Map) -> Outcome<SoundMix> {
    let field = |name: &str| {
        mix.get(name)
            .ok_or_else(|| mismatch(&format!("a table with the field `{name}`"), "another table"))
    };
    let volume = |name: &str| decimal(field(name)?);
    let is_mono = field("is_mono")?;
    Ok(SoundMix {
        music: volume("music")?,
        effects: volume("effects")?,
        voices: volume("voices")?,
        is_mono: is_mono
            .as_bool()
            .map_err(|actual| mismatch("true or false", actual))?,
    })
}

fn speech(unit: INT, occasion: &str, variant: Option<INT>) -> Outcome<SoundOrder> {
    Ok(SoundOrder::Speech {
        unit: position(unit)?,
        occasion: occasion.to_owned(),
        variant: variant.map(position).transpose()?,
    })
}

fn position(number: INT) -> Outcome<usize> {
    usize::try_from(number).map_err(|_| mismatch("a position", "a number under 0"))
}

/// The number or the identifier a script gives.
fn sound_name(value: &Dynamic) -> Outcome<SoundName> {
    if let Ok(number) = value.as_int() {
        return Ok(SoundName::Number(number));
    }
    let text = value.read_lock::<rhai::ImmutableString>();
    text.map(|text| SoundName::Named(text.to_string()))
        .ok_or_else(|| mismatch("the number or the identifier of a sound", value.type_name()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sound_has_a_number_or_an_identifier() {
        let name = |value: Dynamic| sound_name(&value).ok();
        assert_eq!(name(Dynamic::from(119_i64)), Some(SoundName::Number(119)));
        assert_eq!(
            name(Dynamic::from("menu_move")),
            Some(SoundName::Named("menu_move".to_owned()))
        );
        assert_eq!(name(Dynamic::from(1.5)), None);
    }

    #[test]
    fn the_player_chooses_every_volume() {
        let mut mix = Map::from([
            ("music".into(), Dynamic::from(0.5_f32)),
            ("effects".into(), Dynamic::from(0_i64)),
            ("voices".into(), Dynamic::from(1_i64)),
            ("is_mono".into(), Dynamic::from(true)),
        ]);
        let expected = SoundMix {
            music: 0.5,
            effects: 0.0,
            voices: 1.0,
            is_mono: true,
        };
        assert_eq!(sound_mix(&mix).ok(), Some(expected));
        mix.remove("voices");
        assert!(sound_mix(&mix).is_err());
    }
}
