use std::collections::BTreeMap;
use std::sync::Arc;

use capsule_model::edit::SourceVertex;

/// What a corner comes from, so that only what the player has changed has to be kept.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum CornerOrigin {
    /// The player has made it.
    #[default]
    Own,
    /// It was a vertex of the model.
    Copy(SourceVertex),
    /// It has been put between vertices of the model, whose shares add up to 1.
    Blend(Arc<[(SourceVertex, f32)]>),
}

impl CornerOrigin {
    /// The vertices of the model it comes from, with their shares.
    pub fn shares(&self) -> impl Iterator<Item = (SourceVertex, f32)> {
        let (copy, blend) = match self {
            Self::Own => (None, &[][..]),
            Self::Copy(source) => (Some((*source, 1.0)), &[][..]),
            Self::Blend(shares) => (None, &shares[..]),
        };
        copy.into_iter().chain(blend.iter().copied())
    }

    /// What a corner made of others comes from, given their shares.
    #[must_use]
    pub fn blend<'a>(corners: impl IntoIterator<Item = (&'a Self, f32)>) -> Self {
        let mut shares = BTreeMap::new();
        for (origin, weight) in corners {
            for (source, share) in origin.shares() {
                *shares.entry(source).or_insert(0.0) += share * weight;
            }
        }
        shares.retain(|_, share| *share != 0.0);
        let whole: f32 = shares.values().sum();
        let mut shares = shares.into_iter();
        match (shares.next(), shares.next()) {
            (None, _) => Self::Own,
            (Some((source, _)), None) => Self::Copy(source),
            (Some(first), Some(second)) => {
                let shares = [first, second].into_iter().chain(shares);
                Self::Blend(shares.map(|(source, share)| (source, share / whole)).collect())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn vertex(vertex: u32) -> SourceVertex {
        SourceVertex { surface: 2, vertex }
    }

    #[test]
    fn a_corner_between_others_comes_from_all_of_them() {
        let [first, second] = [vertex(4), vertex(1)].map(CornerOrigin::Copy);
        let middle = CornerOrigin::blend([(&first, 0.5), (&second, 0.5)]);
        let shares: Vec<_> = middle.shares().collect();
        assert_eq!(shares, [(vertex(1), 0.5), (vertex(4), 0.5)]);
        let quarter = CornerOrigin::blend([(&middle, 0.5), (&second, 0.5)]);
        let shares: Vec<_> = quarter.shares().collect();
        assert_eq!(shares, [(vertex(1), 0.75), (vertex(4), 0.25)]);
        assert_eq!(CornerOrigin::blend([(&first, 1.0), (&second, 0.0)]), first);
    }

    #[test]
    fn what_the_player_has_made_does_not_count() {
        let source = CornerOrigin::Copy(vertex(3));
        assert_eq!(
            CornerOrigin::blend([(&source, 0.25), (&CornerOrigin::Own, 0.75)]),
            source
        );
        let own = CornerOrigin::blend([(&CornerOrigin::Own, 1.0)]);
        assert_eq!(own, CornerOrigin::Own);
        assert_eq!(own.shares().count(), 0);
    }
}
