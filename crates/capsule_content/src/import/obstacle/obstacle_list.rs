use capsule_disc::bytes::{ByteView, OutOfBounds};

const FIRST_RECORD: usize = 4;
const RECORD_SIZE: usize = 28;
const KIND: usize = 0;
const NUMBER: usize = 1;
const PART: usize = 2;
const SCENE: usize = 3;
const POSITION: usize = 4;
const ROTATION: usize = 16;

/// A part of an obstacle, at its place on a stage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ObstaclePart {
    pub(super) kind: u8,
    /// Tells it from the other obstacles of its kind.
    pub(super) number: u8,
    /// Piece of its scene.
    pub(super) piece: usize,
    /// Position of its scene among those of the file.
    pub(super) scene: usize,
    pub(super) position: [f32; 3],
    /// Angles around the three axes, in radians.
    pub(super) rotation: [f32; 3],
}

/// Reads the list of what stands on a stage.
pub(super) fn read_list(file: &[u8]) -> Result<Vec<ObstaclePart>, OutOfBounds> {
    let file = ByteView::new(file);
    let records = (0..file.size(0)?).map(|index| FIRST_RECORD + index * RECORD_SIZE);
    records
        .map(|record| {
            Ok(ObstaclePart {
                kind: file.u8(record + KIND)?,
                number: file.u8(record + NUMBER)?,
                piece: file.u8(record + PART)?.into(),
                scene: file.u8(record + SCENE)?.into(),
                position: file.vector3(record + POSITION)?,
                rotation: file.vector3(record + ROTATION)?,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_has_as_many_parts_as_it_says() {
        let mut file = vec![0; FIRST_RECORD + 2 * RECORD_SIZE];
        file[3] = 2;
        let second = FIRST_RECORD + RECORD_SIZE;
        file[second..second + 4].copy_from_slice(&[7, 1, 0, 2]);
        file[second + POSITION..second + POSITION + 4].copy_from_slice(&1500f32.to_be_bytes());
        let parts = read_list(&file).expect("a valid file");
        assert_eq!(parts.len(), 2);
        let part = ObstaclePart {
            kind: 7,
            number: 1,
            piece: 0,
            scene: 2,
            position: [1500.0, 0.0, 0.0],
            rotation: [0.0; 3],
        };
        assert_eq!(parts[1], part);
        assert!(read_list(&file[..second]).is_err());
    }
}
