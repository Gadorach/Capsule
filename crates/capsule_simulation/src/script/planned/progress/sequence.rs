//! A new attack sequence supplies timing, marks and sometimes a change of
//! footing. Read just the first step without copying every step of the clip.
use super::*;

pub(super) fn name(s: &UnitScope) -> Option<Dynamic> {
    let m = s.memory();
    let borg = s.borg_value()?.read_lock::<Map>()?;
    let attacks = borg.get("attacks")?.as_map_ref().ok()?;
    if !flag(m, "changes")? {
        return Some(attacks.get("").cloned().unwrap_or_else(|| "".into()));
    }
    let stage = m.get("stage")?.as_map_ref().ok()?;
    // Leave pitch variants and the ordered search through sided leg and
    // power overrides to Rhai. Most stages name a single sequence.
    if !stage.get("lower")?.as_array_ref().ok()?.is_empty()
        || !stage.get("sequences")?.as_map_ref().ok()?.is_empty()
    {
        return None;
    }
    let selected = stage.get("sequence")?;
    if selected.is_unit() {
        return Some(attacks.get("").cloned().unwrap_or_else(|| "".into()));
    }
    let name = selected.as_immutable_string_ref().ok()?;
    Some(attacks.get(name.as_str()).unwrap_or(selected).clone())
}

// None from this helper means run the script. A sequence without a definition
// is a normal case: it has no step overrides.
pub(super) fn first<T>(s: &UnitScope, read: impl FnOnce(Option<&Map>) -> Option<T>) -> Option<T> {
    let name = s.memory().get("sequence")?.as_immutable_string_ref().ok()?;
    let borg = s.borg_value()?.read_lock::<Map>()?;
    let sequences = borg.get("sequences")?.as_map_ref().ok()?;
    let Some(sequence) = sequences.get(name.as_str()).filter(|v| !v.is_unit()) else {
        return read(None);
    };
    let sequence = sequence.as_map_ref().ok()?;
    let steps = sequence.get("steps")?.as_array_ref().ok()?;
    let step = steps.first()?.as_map_ref().ok()?;
    read(Some(&step))
}

pub(super) fn time(s: &UnitScope) -> Option<Dynamic> {
    if equals(s.memory(), "sequence", "")? {
        return Some(clip_time(s).into());
    }
    first(s, |step| {
        if let Some(clip) = step.and_then(|m| m.get("clip")) {
            let clip = clip.as_map_ref().ok()?;
            if let Some(speed) = clip.get("speed").filter(|v| !v.is_unit()) {
                return Some((s.unit().clip_tempo * speed.as_float().ok()?).into());
            }
        }
        Some(clip_time(s).into())
    })
}

pub(super) fn said(s: &UnitScope) -> Option<Dynamic> {
    let seq = &s.unit().layer().sequence;
    let read = |step: Option<&Map>| {
        let value = |key: &str, default: INT| {
            step.and_then(|m| m.get(key))
                .cloned()
                .unwrap_or_else(|| default.into())
        };
        Some(Dynamic::from_map(Map::from([
            ("mark".into(), value("mark", seq.mark)),
            ("link".into(), value("link", seq.link)),
        ])))
    };
    if flag(s.memory(), "is_new")? {
        first(s, read)
    } else {
        read(None)
    }
}
