//! The trims in the glTF export (v2 ticket 17): buttons, zippers and topstitch as meshes on the
//! positions of their piece. Each is its own mesh and material, "<piece> buttons", "<piece>
//! zipper", "<piece> topstitch" (the thread as small quads, one per stitch). The same anchors and
//! the same shapes as the 3D view (`toile_render::trim`).

use glam::Vec3;
use toile_avatar::scene::{Material, SceneMesh};
use toile_engine::{STITCH_DASH, STITCH_GAP, STITCH_WIDTH};
use toile_render::look::Stitching;
use toile_render::trim::{Anchor, Shape, TrimRun};

/// How far above the cloth a stitch of the export is, metres.
const THREAD_LIFT: f32 = 0.0004;

/// Triangles of one material, built up.
struct Builder {
    what: &'static str,
    color: [f32; 3],
    roughness: f32,
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    indices: Vec<u32>,
}

impl Builder {
    /// The one with this name and color, added if there is none.
    fn of<'a>(
        all: &'a mut Vec<Builder>,
        what: &'static str,
        color: [f32; 3],
        roughness: f32,
    ) -> &'a mut Builder {
        let found = all.iter().position(|b| b.what == what && b.color == color);
        let index = found.unwrap_or_else(|| {
            all.push(Builder {
                what,
                color,
                roughness,
                positions: Vec::new(),
                normals: Vec::new(),
                indices: Vec::new(),
            });
            all.len() - 1
        });
        &mut all[index]
    }

    /// Adds triangles, each wound counterclockwise seen from the side of its normals.
    fn add(&mut self, vertices: &[(Vec3, Vec3)], indices: &[u32]) {
        let first = self.positions.len() as u32;
        for &(position, normal) in vertices {
            self.positions.push(position.to_array());
            self.normals.push(normal.normalize_or(Vec3::Z).to_array());
        }
        for t in indices.chunks_exact(3) {
            let [(a, na), (b, nb), (c, nc)] = [0, 1, 2].map(|i| vertices[t[i] as usize]);
            let front = (b - a).cross(c - a).dot(na + nb + nc) >= 0.0;
            let [x, y, z] = [0, 1, 2].map(|i| first + t[i]);
            self.indices
                .extend(if front { [x, y, z] } else { [x, z, y] });
        }
    }

    fn run(&mut self, run: &TrimRun, position: &impl Fn(u32) -> Vec3) {
        let shape = run.shape.mesh();
        for i in 0..run.instances() {
            let a = run.anchors[i].frame(position);
            let b = match run.shape {
                Shape::Tape => run.anchors[i + 1].frame(position),
                _ => a,
            };
            let vertices: Vec<(Vec3, Vec3)> = shape
                .positions
                .iter()
                .zip(&shape.normals)
                .map(|(&p, &n)| run.shape.vertex(&a, &b, run.size, p, n))
                .collect();
            self.add(&vertices, &shape.indices);
        }
    }
}

/// The anchors of the two ends of each stitch of `lines` (pattern mm).
pub(crate) fn stitches(
    lines: &[Vec<[f32; 2]>],
    pattern: &[[f32; 2]],
    triangles: &[[u32; 3]],
    flip: bool,
) -> Vec<[Anchor; 2]> {
    let mut out = Vec::new();
    for line in lines {
        let lengths: Vec<f64> = line
            .windows(2)
            .map(|p| f64::from((p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1])))
            .collect();
        let total: f64 = lengths.iter().sum();
        // The point and the direction at a length along the line.
        let sample = |mut s: f64| {
            let mut i = 0;
            while i + 1 < lengths.len() && s > lengths[i] {
                s -= lengths[i];
                i += 1;
            }
            let [a, b] = [line[i], line[i + 1]].map(|p| p.map(f64::from));
            let length = lengths[i].max(1e-9);
            let along = [(b[0] - a[0]) / length, (b[1] - a[1]) / length];
            let t = s.min(length);
            ([a[0] + along[0] * t, a[1] + along[1] * t], along)
        };
        let mut start = 0.0;
        while !lengths.is_empty() && start + STITCH_DASH / 2.0 < total {
            let end = (start + STITCH_DASH).min(total);
            let ends = [start, end].map(|s| {
                let (at, along) = sample(s);
                Anchor::find(
                    pattern,
                    triangles.iter().copied(),
                    at,
                    along,
                    [-along[1], along[0]],
                    flip,
                )
            });
            if let [Some(a), Some(b)] = ends {
                out.push([a, b]);
            }
            start += STITCH_DASH + STITCH_GAP;
        }
    }
    out
}

/// The meshes and materials of the trims of one piece: `runs` (buttons and zippers) and
/// `stitching` (topstitch) on the positions of its mesh.
#[allow(clippy::too_many_arguments)] // one piece's mesh and what goes on it
pub(crate) fn add_trims(
    meshes: &mut Vec<SceneMesh>,
    materials: &mut Vec<Material>,
    piece: &str,
    runs: &[TrimRun],
    stitching: &[Stitching],
    positions: &[[f32; 3]],
    pattern: &[[f32; 2]],
    indices: &[u32],
    flip: bool,
) {
    let position = |v: u32| Vec3::from_array(positions[v as usize]);
    let mut builders = Vec::new();
    for run in runs {
        let (what, roughness) = match run.shape {
            Shape::Button => ("buttons", 0.4),
            Shape::Slider | Shape::Tab => ("zipper pull", 0.35),
            Shape::Tape => ("zipper", 0.8),
        };
        Builder::of(&mut builders, what, run.color, roughness).run(run, &position);
    }
    let triangles: Vec<[u32; 3]> = indices
        .chunks_exact(3)
        .map(|t| [t[0], t[1], t[2]])
        .collect();
    for thread in stitching {
        let [r, g, b, _] = thread.color;
        let builder = Builder::of(&mut builders, "topstitch", [r, g, b], 0.7);
        for [a, b] in stitches(&thread.lines, pattern, &triangles, flip) {
            let [a, b] = [a, b].map(|anchor| anchor.frame(position));
            let half = (STITCH_WIDTH / 2000.0) as f32;
            let vertices: Vec<(Vec3, Vec3)> = [(a, -half), (a, half), (b, half), (b, -half)]
                .iter()
                .map(|(f, side)| {
                    (
                        f.point + f.normal * THREAD_LIFT + f.across * *side,
                        f.normal,
                    )
                })
                .collect();
            builder.add(&vertices, &[0, 1, 2, 0, 2, 3]);
        }
    }
    for builder in builders.into_iter().filter(|b| !b.indices.is_empty()) {
        let name = format!("{piece} {}", builder.what);
        let [r, g, b] = builder.color;
        materials.push(Material {
            name: name.clone(),
            base_color: [r, g, b, 1.0],
            double_sided: true,
            roughness: builder.roughness,
            texture: None,
            blend: false,
            cutoff: None,
        });
        meshes.push(SceneMesh {
            name,
            positions: builder.positions,
            normals: builder.normals,
            uvs: None,
            uvs1: None,
            indices: builder.indices,
            material: materials.len() - 1,
        });
    }
}
