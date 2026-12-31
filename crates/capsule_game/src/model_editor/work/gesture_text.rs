use capsule_modelling::session::{GestureEffect, LiveGesture};
use capsule_modelling::transform::{GestureKind, GestureView};

use crate::free_view::{gesture_number, gesture_values};
use crate::interface::InterfaceTexts;

/// Decimals of the distance of what follows.
const DECIMALS: usize = 3;

/// What a gesture does and its values.
pub(super) fn gesture_text(live: &LiveGesture, view: &GestureView, texts: &InterfaceTexts) -> String {
    let gesture = &live.gesture;
    let title = match (live.effect(), gesture.kind) {
        (GestureEffect::Extrude(_), _) => "extrude",
        (GestureEffect::Duplicate, _) => "duplicate",
        (GestureEffect::Inset { .. }, _) => "inset",
        (GestureEffect::Slide(_), _) => "loop_cut",
        (GestureEffect::Transform, GestureKind::Move) => "move",
        (GestureEffect::Transform, GestureKind::Turn) => "turn",
        (GestureEffect::Transform, GestureKind::Scale) => "resize",
    };
    let values = match live.effect() {
        GestureEffect::Inset { .. } => vec![gesture_number(gesture, gesture.approach(view).max(0.0))],
        GestureEffect::Slide(cut) => vec![cut.cuts.to_string()],
        _ => gesture_values(gesture, view),
    };
    let reach = live
        .reach
        .map(|reach| format!("{} {reach:.DECIMALS$}", texts.interface("proportional")));
    let parts = [texts.interface(title).to_owned()]
        .into_iter()
        .chain(values)
        .chain(reach);
    parts.collect::<Vec<_>>().join("   ")
}
