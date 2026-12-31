use std::collections::{BTreeMap, BTreeSet};

use crate::mesh::element::{EdgeKey, VertexKey};

/// Vertices that follow one another along edges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdgeChain {
    /// The vertices, once each.
    pub vertices: Vec<VertexKey>,
    /// Whether an edge goes from the last one to the first one.
    pub is_closed: bool,
}

impl EdgeChain {
    /// The chains some edges make, cut where more than two of them meet.
    #[must_use]
    pub fn all(edges: &BTreeSet<EdgeKey>) -> Vec<Self> {
        let mut around: BTreeMap<VertexKey, Vec<EdgeKey>> = BTreeMap::new();
        for edge in edges {
            for end in edge.ends() {
                around.entry(end).or_default().push(*edge);
            }
        }
        let is_end = |vertex: VertexKey| around.get(&vertex).is_none_or(|edges| edges.len() != 2);
        let mut left = edges.clone();
        let mut chains = Vec::new();
        let ends = around.keys().copied().filter(|vertex| is_end(*vertex));
        for start in ends.chain(around.keys().copied()) {
            while let Some(first) = around[&start].iter().find(|edge| left.contains(edge)).copied() {
                left.remove(&first);
                let mut vertices = vec![start, first.other(start)];
                while let Some(last) = vertices.last().copied().filter(|last| !is_end(*last)) {
                    let next = around[&last].iter().find(|edge| left.contains(edge)).copied();
                    let Some(next) = next else {
                        break;
                    };
                    left.remove(&next);
                    vertices.push(next.other(last));
                }
                let is_closed = vertices.len() > 2 && vertices.last() == Some(&start);
                if is_closed {
                    vertices.pop();
                }
                chains.push(Self { vertices, is_closed });
            }
        }
        chains
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::testing::grid;

    #[test]
    fn edges_make_chains_in_their_order() {
        let (_, vertices) = grid(3, 1);
        let edge = |first: usize, second: usize| EdgeKey::new(vertices[first], vertices[second]);
        let line = EdgeChain::all(&[edge(2, 1), edge(0, 1), edge(2, 3)].into());
        assert_eq!(line.len(), 1);
        assert!(!line[0].is_closed);
        assert!(line[0].vertices == vertices[..4] || line[0].vertices.iter().rev().eq(&vertices[..4]));
        let square = EdgeChain::all(&[edge(0, 1), edge(1, 5), edge(5, 4), edge(4, 0)].into());
        assert_eq!(square.len(), 1);
        assert!(square[0].is_closed);
        assert_eq!(square[0].vertices.len(), 4);
    }

    #[test]
    fn a_crossing_cuts_the_chains() {
        let (_, vertices) = grid(2, 2);
        let edge = |first: usize, second: usize| EdgeKey::new(vertices[first], vertices[second]);
        let cross = EdgeChain::all(&[edge(4, 1), edge(4, 3), edge(4, 5), edge(4, 7)].into());
        assert_eq!(cross.len(), 4);
        assert!(
            cross
                .iter()
                .all(|chain| !chain.is_closed && chain.vertices.len() == 2)
        );
    }
}
