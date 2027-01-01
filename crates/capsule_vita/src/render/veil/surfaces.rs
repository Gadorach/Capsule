//! Some floors, stairs and walls have no camera volume at all. Test only
//! the triangles of the drawn stage, in the same space as its static VBOs.
use super::{Lines, Model, NEAR};
use capsule_content::definition::StageDefinition;
use glam::Vec3;

#[derive(Clone, Copy)]
struct Face {
    a: Vec3,
    ab: Vec3,
    ac: Vec3,
}

impl Face {
    // Test a sphere around the camera so a sloped surface can clip a
    // corner of the near plane even when it misses the centre ray.
    fn clips(&self, eye: Vec3) -> bool {
        let normal = self.ab.cross(self.ac);
        let d = (eye - self.a).dot(normal);
        if d * d > normal.length_squared() * NEAR * NEAR || normal == Vec3::ZERO {
            return false;
        }
        let mut inside = true;
        for (a, edge) in [
            (self.a, self.ab),
            (self.a + self.ab, self.ac - self.ab),
            (self.a + self.ac, -self.ac),
        ] {
            let v = eye - a;
            if edge.cross(v).dot(normal) < 0. {
                inside = false;
                let t = (v.dot(edge) / edge.length_squared()).clamp(0., 1.);
                if (v - edge * t).length_squared() <= NEAR * NEAR {
                    return true;
                }
            }
        }
        inside
    }

    fn crosses(self, from: Vec3, to: Vec3) -> bool {
        // Two-sided segment/triangle intersection. An endpoint resting on
        // the floor isn't a reason to make that floor transparent.
        let direction = to - from;
        let p = direction.cross(self.ac);
        let det = self.ab.dot(p);
        if det.abs() < 1e-5 {
            return false;
        }
        let offset = from - self.a;
        let u = offset.dot(p) / det;
        if !(0.0..=1.0).contains(&u) {
            return false;
        }
        let q = offset.cross(self.ab);
        let v = direction.dot(q) / det;
        if v < 0.0 || u + v > 1.0 {
            return false;
        }
        let t = self.ac.dot(q) / det;
        (0.0..1.0).contains(&t)
    }
}

struct Group {
    low: Vec3,
    high: Vec3,
    first: usize,
    end: usize,
    piece: usize,
}

#[derive(Default)]
pub(super) struct Surfaces {
    faces: Vec<Face>,
    groups: Vec<Group>,
}

impl Surfaces {
    pub(super) fn new(stage: &StageDefinition, model: &Model) -> Self {
        let solid = model.meshes.iter().filter(|mesh| {
            Some(mesh.part) != stage.sky && model.materials.get(mesh.material).is_some_and(|m| m.writes_depth)
        });
        let count: usize = solid.clone().map(|m| m.indices.len() / 3).sum();
        let mut result = Self {
            faces: Vec::with_capacity(count),
            groups: Vec::with_capacity(count / 16 + model.meshes.len()),
        };
        for mesh in solid {
            // Keep small spatial groups from the source mesh. Check their
            // bounds first so a camera update needs no allocations.
            for indices in mesh.indices.chunks(3 * 16) {
                let mut low = Vec3::splat(f32::INFINITY);
                let mut high = Vec3::splat(f32::NEG_INFINITY);
                let first = result.faces.len();
                for triangle in indices.chunks_exact(3) {
                    let [a, b, c] =
                        [triangle[0], triangle[1], triangle[2]].map(|i| mesh.vertices.get(i as usize));
                    let (Some(a), Some(b), Some(c)) = (a, b, c) else {
                        continue;
                    };
                    let [a, b, c] = [a.position, b.position, c.position];
                    low = low.min(a).min(b).min(c);
                    high = high.max(a).max(b).max(c);
                    result.faces.push(Face {
                        a,
                        ab: b - a,
                        ac: c - a,
                    });
                }
                result.groups.push(Group {
                    low,
                    high,
                    first,
                    end: result.faces.len(),
                    piece: mesh.part,
                });
            }
        }
        result
    }

    pub(super) fn mark(&self, lines: &Lines, pieces: &mut [Option<i32>]) -> bool {
        let mut active = false;
        for g in &self.groups {
            if pieces[g.piece].is_some() || lines.low.cmpgt(g.high).any() || lines.high.cmplt(g.low).any() {
                continue;
            }
            let faces = &self.faces[g.first..g.end];
            let count = if lines.lock.is_some() { 3 } else { 1 };
            let near = lines.eye.cmpge(g.low - NEAR).all()
                && lines.eye.cmple(g.high + NEAR).all()
                && faces.iter().any(|f| f.clips(lines.eye));
            if near
                || lines.rays[..count].iter().any(|&(a, b)| {
                    !a.min(b).cmpgt(g.high).any()
                        && !a.max(b).cmplt(g.low).any()
                        && faces.iter().any(|f| f.crosses(a, b))
                })
            {
                pieces[g.piece] = Some(0);
                active = true;
            }
        }
        active
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::Sight;

    #[test]
    fn floors_block_camera_or_local_lock_but_not_a_distant_target() {
        let a = Vec3::new(-200., 0., -200.);
        let floor = Surfaces {
            faces: vec![Face {
                a,
                ab: Vec3::X * 600.,
                ac: Vec3::Z * 600.,
            }],
            groups: vec![Group {
                low: a,
                high: Vec3::new(400., 0., 400.),
                first: 0,
                end: 1,
                piece: 1,
            }],
        };
        let check = |eye, player, enemy| {
            let sight = Sight {
                player,
                enemy,
                reach: 350.,
            };
            let lines = Lines::new(eye, sight);
            let mut pieces = [None; 2];
            floor.mark(&lines, &mut pieces);
            assert!(pieces[0].is_none());
            pieces[1]
        };
        let up = Vec3::Y * 90.;
        assert_eq!(check(-up, up, None), Some(0));
        assert_eq!(check(up * 2., up, Some(-up)), Some(0));
        assert_eq!(check(up * 2., up, None), None);
        assert_eq!(check(up * 7., up * 6., Some(-up)), None);
        assert_eq!(check(up, Vec3::ZERO, None), None);
        assert_eq!(check(Vec3::Y * 5., up, None), Some(0));
    }

    #[test]
    fn near_plane_can_clip_the_edge_of_an_oblique_wall() {
        let wall = Face {
            a: Vec3::new(6., 6., 6.),
            ab: Vec3::new(80., -80., 0.),
            ac: Vec3::new(80., 0., -80.),
        };
        assert!(wall.clips(Vec3::ZERO));
        assert!(!wall.clips(Vec3::splat(-1.)));
        assert!(!wall.clips(Vec3::new(-40., 40., 18.)));
    }
}
