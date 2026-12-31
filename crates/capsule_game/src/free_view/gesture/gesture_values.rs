use capsule_modelling::transform::{GestureKind, GestureView, TransformGesture};

const AXES: [&str; 3] = ["X", "Y", "Z"];
/// Decimals of a value.
const DECIMALS: usize = 3;

/// The values of a gesture as the player reads them, the number that has been typed taking the place of all of them.
pub fn gesture_values(gesture: &TransformGesture, view: &GestureView) -> Vec<String> {
    let axes = (0..AXES.len()).filter(|axis| gesture.constraint.allows(*axis));
    match gesture.kind {
        GestureKind::Turn => {
            let axes: Vec<_> = axes.map(|axis| AXES[axis]).collect();
            let axis = if axes.len() == 1 { axes[0] } else { "" };
            let angle = gesture.values(view).first().copied().unwrap_or_default();
            let angle = gesture_number(gesture, angle);
            vec![format!("{axis} {angle}\u{b0}").trim().to_owned()]
        }
        GestureKind::Move | GestureKind::Scale => {
            let values = axes.zip(gesture.values(view));
            values
                .map(|(axis, value)| format!("{} {}", AXES[axis], gesture_number(gesture, value)))
                .collect()
        }
    }
}

/// A value of a gesture, or the number that has been typed.
pub fn gesture_number(gesture: &TransformGesture, value: f32) -> String {
    let typed = gesture.number.text();
    if typed.is_empty() {
        format!("{value:.DECIMALS$}")
    } else {
        typed
    }
}
