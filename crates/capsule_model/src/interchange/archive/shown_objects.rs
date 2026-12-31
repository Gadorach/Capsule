use crate::scene::{WrittenJoint, WrittenObject};

/// The polygons that hang from a joint, those that follow one another with the same material being shown together.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct ShownObjects {
    /// For each object of the joint, where its polygons are in the file.
    pub(super) polygons: Vec<Vec<usize>>,
}

impl ShownObjects {
    /// Adds the polygons of a surface to those of a joint, `material` being the position of its material in the model.
    pub(super) fn add(
        &mut self,
        joint: &mut WrittenJoint,
        surface: usize,
        material: usize,
        polygons: &[usize],
    ) {
        let is_same = joint.objects.last().is_some_and(|last| last.material == material);
        if !is_same {
            joint.objects.push(WrittenObject {
                material,
                surfaces: Vec::new(),
            });
            self.polygons.push(Vec::new());
        }
        if let Some((object, own)) = joint.objects.last_mut().zip(self.polygons.last_mut()) {
            object.surfaces.extend(polygons.iter().map(|_| surface));
            own.extend(polygons);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surfaces_that_follow_one_another_with_a_material_are_together() {
        let mut joint = WrittenJoint::default();
        let mut shown = ShownObjects::default();
        for (surface, material, polygons) in
            [(0, 5, &[10, 11][..]), (1, 5, &[12]), (2, 6, &[13]), (4, 5, &[14])]
        {
            shown.add(&mut joint, surface, material, polygons);
        }
        assert_eq!(shown.polygons, [vec![10, 11, 12], vec![13], vec![14]]);
        let object = |material, surfaces: &[usize]| WrittenObject {
            material,
            surfaces: surfaces.to_vec(),
        };
        let objects = [object(5, &[0, 0, 1]), object(6, &[2]), object(5, &[4])];
        assert_eq!(joint.objects, objects);
    }
}
