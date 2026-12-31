/// The axes of a joint.
const AXES: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// Direction of an axis of a joint, by its number.
pub(super) fn joint_axis(number: u8, is_reversed: bool) -> Option<[f32; 3]> {
    let sign = if is_reversed { -1.0 } else { 1.0 };
    let axis = AXES.get(usize::from(number))?;
    Some(axis.map(|share| share * sign))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_axis_can_be_reversed() {
        assert_eq!(joint_axis(2, false), Some([0.0, 0.0, 1.0]));
        assert_eq!(joint_axis(0, true).map(|axis| axis[0]), Some(-1.0));
        assert_eq!(joint_axis(3, false), None);
    }
}
