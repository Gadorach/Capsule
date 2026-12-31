use super::VertexKey;

/// An edge, given by its two vertices, which are always in the same order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EdgeKey([VertexKey; 2]);

impl EdgeKey {
    /// The edge between two vertices, whichever comes first.
    #[must_use]
    pub fn new(first: VertexKey, second: VertexKey) -> Self {
        Self(if first < second {
            [first, second]
        } else {
            [second, first]
        })
    }

    /// Its vertices.
    #[must_use]
    pub const fn ends(self) -> [VertexKey; 2] {
        self.0
    }

    /// Whether a vertex is one of its ends.
    #[must_use]
    pub fn has(self, vertex: VertexKey) -> bool {
        self.0.contains(&vertex)
    }

    /// Its other end.
    #[must_use]
    pub fn other(self, vertex: VertexKey) -> VertexKey {
        let [first, second] = self.0;
        if vertex == first { second } else { first }
    }
}

#[cfg(test)]
mod tests {
    use slotmap::SlotMap;

    use super::*;

    #[test]
    fn an_edge_is_the_same_from_both_ends() {
        let mut vertices = SlotMap::<VertexKey, ()>::with_key();
        let [first, second, third] = [(); 3].map(|()| vertices.insert(()));
        assert_eq!(EdgeKey::new(first, second), EdgeKey::new(second, first));
        assert_ne!(EdgeKey::new(first, second), EdgeKey::new(first, third));
        assert_eq!(EdgeKey::new(second, first).other(first), second);
        assert!(!EdgeKey::new(second, first).has(third));
    }
}
