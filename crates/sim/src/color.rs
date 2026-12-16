//! Graph colouring for the Gauss–Seidel order of the solver: two vertices that share an element
//! (a triangle, a bending hinge, later a seam spring) never have the same colour, so all the
//! vertices of one colour can move at the same time (one GPU dispatch) and each one reads only
//! vertices of other colours.

/// A greedy colouring of the vertices `0..count`: each vertex gets the smallest colour that none
/// of its neighbours (vertices that share one of `elements` with it) has, in smallest-last order
/// (Matula & Beck 1983: the vertex of least degree goes last, recursively). On cloth meshes with
/// bending hinges that gives 7 colours where the index order gives 9: fewer GPU dispatches per
/// iteration. Returns the colour of each vertex. Elements may have 2 to 4 vertices here.
pub fn color_vertices<'a>(count: usize, elements: impl Iterator<Item = &'a [u32]>) -> Vec<u32> {
    let neighbors = neighbor_lists(count, elements);
    let mut colors = vec![u32::MAX; count];
    let mut taken: Vec<bool> = Vec::new();
    for v in smallest_last_order(&neighbors) {
        taken.clear();
        for &n in &neighbors[v] {
            let c = colors[n as usize];
            if c != u32::MAX {
                if taken.len() <= c as usize {
                    taken.resize(c as usize + 1, false);
                }
                taken[c as usize] = true;
            }
        }
        colors[v] = taken.iter().position(|&t| !t).unwrap_or(taken.len()) as u32;
    }
    colors
}

/// The smallest-last order: repeatedly takes out a vertex of least degree among the vertices
/// left, and returns them in the reverse order (buckets by degree: linear time). Deterministic.
fn smallest_last_order(neighbors: &[Vec<u32>]) -> Vec<usize> {
    let count = neighbors.len();
    let mut degree: Vec<usize> = neighbors.iter().map(Vec::len).collect();
    let max = degree.iter().copied().max().unwrap_or(0);
    let mut buckets: Vec<Vec<usize>> = vec![Vec::new(); max + 1];
    for v in (0..count).rev() {
        buckets[degree[v]].push(v);
    }
    let mut removed = vec![false; count];
    let mut order = Vec::with_capacity(count);
    let mut low = 0;
    while order.len() < count {
        // A bucket may hold stale entries (a vertex whose degree went down since): skip them.
        let Some(v) = buckets[low].pop() else {
            low += 1;
            continue;
        };
        if removed[v] || degree[v] != low {
            continue;
        }
        removed[v] = true;
        order.push(v);
        for &n in &neighbors[v] {
            let n = n as usize;
            if !removed[n] {
                degree[n] -= 1;
                buckets[degree[n]].push(n);
                low = low.min(degree[n]);
            }
        }
    }
    order.reverse();
    order
}

/// For each vertex, the other vertices that share an element with it (sorted, no repeats).
pub fn neighbor_lists<'a>(
    count: usize,
    elements: impl Iterator<Item = &'a [u32]>,
) -> Vec<Vec<u32>> {
    let mut neighbors: Vec<Vec<u32>> = vec![Vec::new(); count];
    for element in elements {
        for &a in element {
            for &b in element {
                if a != b {
                    neighbors[a as usize].push(b);
                }
            }
        }
    }
    for list in &mut neighbors {
        list.sort_unstable();
        list.dedup();
    }
    neighbors
}

/// True if no element has two vertices of the same colour.
pub fn is_valid_coloring<'a>(colors: &[u32], elements: impl Iterator<Item = &'a [u32]>) -> bool {
    elements.into_iter().all(|element| {
        element.iter().enumerate().all(|(i, &a)| {
            element[i + 1..]
                .iter()
                .all(|&b| colors[a as usize] != colors[b as usize])
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_triangle_strip_gets_three_colours() {
        let triangles: Vec<[u32; 3]> = vec![[0, 1, 2], [1, 3, 2], [2, 3, 4], [3, 5, 4]];
        let colors = color_vertices(6, triangles.iter().map(|t| &t[..]));
        assert!(is_valid_coloring(&colors, triangles.iter().map(|t| &t[..])));
        assert_eq!(colors.iter().max(), Some(&2));
    }

    #[test]
    fn a_wrong_colouring_is_found() {
        let elements: Vec<[u32; 2]> = vec![[0, 1], [1, 2]];
        assert!(!is_valid_coloring(
            &[0, 0, 1],
            elements.iter().map(|e| &e[..])
        ));
        assert!(is_valid_coloring(
            &[0, 1, 0],
            elements.iter().map(|e| &e[..])
        ));
    }
}
