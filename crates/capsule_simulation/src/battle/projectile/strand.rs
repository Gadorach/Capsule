use glam::Vec3;

/// The way what links a projectile to its unit goes, when its behaviour changes it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Strand {
    /// Where it starts, or nothing for the usual place.
    pub(super) start: Option<Vec3>,
    /// Where it bends, from its start to its end.
    pub(super) bends: Vec<Vec3>,
    /// Where it ends, or nothing for where the projectile is.
    pub(super) end: Option<Vec3>,
}

impl Strand {
    /// Every place it goes through, from the usual start and to the usual end unless it has its own.
    pub(super) fn places(&self, start: Vec3, end: Vec3) -> Vec<Vec3> {
        let mut places = vec![self.start.unwrap_or(start)];
        places.extend(&self.bends);
        places.push(self.end.unwrap_or(end));
        places
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_straight_to_the_projectile_unless_something_bends_it() {
        let straight = Strand::default().places(Vec3::ZERO, Vec3::X);
        assert_eq!(straight, [Vec3::ZERO, Vec3::X]);
        let bent = Strand {
            start: Some(Vec3::Y),
            bends: vec![Vec3::Z],
            end: Some(Vec3::ONE),
        };
        assert_eq!(bent.places(Vec3::ZERO, Vec3::X), [Vec3::Y, Vec3::Z, Vec3::ONE]);
    }
}
