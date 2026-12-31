use glam::Vec3;

/// The forms a mesh takes one after the other, without which it never changes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MeshShapes {
    /// For each form, the position of each vertex.
    pub forms: Vec<Vec<Vec3>>,
}

impl MeshShapes {
    /// Positions of the vertices at one moment, 1.5 being halfway between the second form and the third one.
    #[must_use]
    pub fn blend(&self, moment: f32) -> Vec<Vec3> {
        let last = self.forms.len().saturating_sub(1);
        let moment = moment.clamp(0.0, last as f32);
        let before = moment as usize;
        let after = (before + 1).min(last);
        let (Some(before), Some(after)) = (self.forms.get(before), self.forms.get(after)) else {
            return Vec::new();
        };
        let places = before.iter().zip(after);
        places
            .map(|(before, after)| before.lerp(*after, moment.fract()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mesh_goes_from_one_form_to_the_next() {
        let shapes = MeshShapes {
            forms: vec![vec![Vec3::ZERO], vec![Vec3::X], vec![Vec3::Y]],
        };
        assert_eq!(shapes.blend(0.25), [Vec3::X * 0.25]);
        assert_eq!(shapes.blend(1.5), [(Vec3::X + Vec3::Y) / 2.0]);
        assert_eq!(shapes.blend(9.0), [Vec3::Y]);
    }

    #[test]
    fn a_mesh_without_forms_has_nothing_to_change() {
        assert!(MeshShapes::default().blend(1.0).is_empty());
    }
}
