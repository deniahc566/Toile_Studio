//! The look of a fabric in the 3D view (v2 ticket 11): its weave or knit, its shine, and the
//! images on it (a print, logos). Pure data; the cloth pipeline of [`crate::viewport`] draws it.
//!
//! - [`FabricLook`]: a procedural surface for each fabric preset (and each fabric type of a
//!   measured fabric): the structure (plain weave, twill, satin, knit, rib …), its size, its
//!   relief and color contrast, slubs, fuzz, the specular light and the sheen along the threads.
//!   The shader makes it from the fabric's grain coordinates: no texture, no download. The
//!   structure is larger than real threads (about 1 to 3 mm), so that it shows at a garment's
//!   distance; where a cell is smaller than about 2 px it fades to its average, without moiré.
//! - [`TextureMap`]: where an image goes on a piece, an affine map from the vertex's UV (grain
//!   metres and pattern mm) to texture coordinates. [`print_map`]: a repeat along the grain;
//!   [`logo_map`]: one image at a place of the piece.
//! - [`Surface`]: what one piece (or part of the cloth) shows: its color, look, print and logos.

/// The structure of a fabric's surface. The shader reads it as a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Weave {
    /// Smooth (scuba, velvet): only the shine and the fuzz.
    None = 0,
    Plain = 1,
    Twill = 2,
    Satin = 3,
    /// Single jersey: columns of V-shaped loops along the warp.
    Knit = 4,
    /// Rib knit: knit columns, every second one lower.
    Rib = 5,
    /// Crepe: a fine pebbly noise.
    Crepe = 6,
    /// Basket (oxford, canvas): plain weave with pairs of threads.
    Basket = 7,
    /// Piqué: a raised diamond grid.
    Pique = 8,
    /// Corduroy: raised cords along the warp.
    Cord = 9,
    /// Brushed (fleece, flannel): a soft mottled noise.
    Brushed = 10,
    /// Leather: pebbled grain, wrinkles, a broad soft highlight (v2 ticket 36; this and the next
    /// three are the thick materials, `material.wgsl`).
    Leather = 11,
    /// Faux leather (a coated cloth): a finer, even grain, shinier.
    FauxLeather = 12,
    /// Wool coating: matte, melange, a felted edge.
    Felt = 13,
    /// Quilted: puffed cells between stitched seams ([`FabricLook::quilted`]).
    Quilted = 14,
}

/// The procedural look of a fabric. Lengths in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FabricLook {
    pub weave: Weave,
    /// The size of one cell of the structure (one thread pair, one loop), m.
    pub period: f32,
    /// How deep the relief is, relative to the cell (0 to 1).
    pub relief: f32,
    /// How much lighter the weft is where it is on top (denim: white weft, blue warp).
    pub contrast: f32,
    /// Slubs and mottle: how strong (0 to 1) and their length along the warp, m.
    pub slub: f32,
    pub slub_length: f32,
    /// Twill direction: 1 for a right-hand twill (/), −1 for a left-hand twill (\).
    pub twill: f32,
    /// Light from fibres at grazing angles (velvet, fleece).
    pub fuzz: f32,
    /// The specular light (strength, power).
    pub specular: f32,
    pub power: f32,
    /// The sheen along the threads (strength, power) and along which: `false` the warp (satin),
    /// `true` both directions.
    pub sheen: f32,
    pub sheen_power: f32,
    pub sheen_both: bool,
    /// A quilt's cells (v2 ticket 36): their size (m) and their pattern (1 diamonds, 2 squares,
    /// 3 channels); 0 for another fabric.
    pub quilt_size: f32,
    pub quilt_pattern: u32,
}

impl FabricLook {
    const BASE: Self = Self {
        weave: Weave::Plain,
        period: 0.0008,
        relief: 0.4,
        contrast: 0.05,
        slub: 0.0,
        slub_length: 0.01,
        twill: 1.0,
        fuzz: 0.0,
        specular: 0.04,
        power: 12.0,
        sheen: 0.0,
        sheen_power: 16.0,
        sheen_both: true,
        quilt_size: 0.0,
        quilt_pattern: 0,
    };

    /// The look of the placed pieces of the older tickets (the avatar's muslin): plain weave.
    pub const DEFAULT: Self = Self::BASE;

    /// A thick material (v2 ticket 36): it has its own stages in the shader.
    pub fn is_material(&self) -> bool {
        matches!(
            self.weave,
            Weave::Leather | Weave::FauxLeather | Weave::Felt | Weave::Quilted
        )
    }

    /// The quilt's cells: `size` m, in `pattern` (1 diamonds, 2 squares, 3 channels).
    pub fn quilted(self, pattern: u32, size: f32) -> Self {
        Self {
            quilt_size: size,
            quilt_pattern: pattern,
            ..self
        }
    }

    /// How high a quilt stands over its seams at the grain coordinates `u`, `v` (m); 0 for another
    /// fabric. The same shape as `material.wgsl`'s `quilt`.
    pub fn puff_at(&self, u: f32, v: f32) -> f32 {
        if self.weave != Weave::Quilted {
            return 0.0;
        }
        let pattern = self.quilt_pattern;
        let (mut a, mut b) = (u / self.quilt_size, v / self.quilt_size);
        if pattern == 1 {
            let turn = std::f32::consts::FRAC_1_SQRT_2;
            (a, b) = ((a + b) * turn, (b - a) * turn);
        }
        let across = |t: f32| {
            let t = (2.0 * (t - t.floor()) - 1.0).abs();
            (1.0 - t.powf(2.4)).max(0.04).sqrt()
        };
        let first = if pattern == 3 { 1.0 } else { across(a) };
        // On a seam the profile is 0.2 (the floor above): take it off.
        self.puff() * ((first * across(b) - 0.2) / 0.8).max(0.0)
    }

    /// How high final pictures lift the middle of a quilt's cell, m; 0 for
    /// another fabric. Under the preset's 8 mm thickness, so layers do not cross (the light of
    /// `material.wgsl` is shaped for up to 9 mm).
    pub fn puff(&self) -> f32 {
        if self.weave == Weave::Quilted {
            (0.13 * self.quilt_size).min(0.006)
        } else {
            0.0
        }
    }
}

/// The look of a fabric preset (its key, `toile_engine::PRESETS`), or `None` for an unknown key.
pub fn preset_look(key: &str) -> Option<FabricLook> {
    use Weave::*;
    let b = FabricLook::BASE;
    let mm = |v: f32| v / 1000.0;
    Some(match key {
        "silk-organza" => FabricLook {
            period: mm(0.6),
            relief: 0.3,
            specular: 0.22,
            power: 40.0,
            sheen: 0.25,
            sheen_power: 24.0,
            ..b
        },
        "polyester-chiffon" => FabricLook {
            weave: Crepe,
            period: mm(0.6),
            relief: 0.35,
            specular: 0.12,
            power: 24.0,
            sheen: 0.1,
            ..b
        },
        "cotton-voile" => FabricLook {
            period: mm(0.7),
            slub: 0.06,
            specular: 0.03,
            ..b
        },
        "polyester-taffeta" => FabricLook {
            period: mm(0.5),
            relief: 0.3,
            specular: 0.3,
            power: 30.0,
            sheen: 0.4,
            sheen_power: 20.0,
            ..b
        },
        "polyester-georgette" => FabricLook {
            weave: Crepe,
            period: mm(0.7),
            relief: 0.5,
            specular: 0.06,
            ..b
        },
        "silk-satin" => FabricLook {
            weave: Satin,
            period: mm(0.6),
            relief: 0.15,
            contrast: 0.02,
            specular: 0.45,
            power: 60.0,
            sheen: 0.9,
            sheen_power: 40.0,
            sheen_both: false,
            ..b
        },
        "polyester-crepe" => FabricLook {
            weave: Crepe,
            period: mm(0.9),
            relief: 0.6,
            specular: 0.05,
            ..b
        },
        "viscose-challis" => FabricLook {
            period: mm(0.8),
            relief: 0.35,
            specular: 0.08,
            sheen: 0.12,
            ..b
        },
        "cotton-poplin" | "stretch-poplin" => FabricLook {
            period: mm(0.7),
            relief: 0.4,
            specular: if key == "stretch-poplin" { 0.08 } else { 0.05 },
            ..b
        },
        "cotton-oxford" => FabricLook {
            weave: Basket,
            period: mm(1.4),
            relief: 0.55,
            contrast: 0.25,
            slub: 0.05,
            ..b
        },
        "linen" => FabricLook {
            period: mm(1.1),
            relief: 0.6,
            contrast: 0.08,
            slub: 0.4,
            slub_length: mm(12.0),
            specular: 0.04,
            ..b
        },
        "cotton-jersey" => FabricLook {
            weave: Knit,
            period: mm(1.8),
            relief: 0.7,
            contrast: 0.06,
            specular: 0.02,
            fuzz: 0.08,
            ..b
        },
        "cotton-spandex-jersey" => FabricLook {
            weave: Knit,
            period: mm(1.5),
            relief: 0.6,
            specular: 0.05,
            fuzz: 0.05,
            ..b
        },
        "cotton-pique" => FabricLook {
            weave: Pique,
            period: mm(2.6),
            relief: 0.9,
            specular: 0.02,
            ..b
        },
        "rib-knit" => FabricLook {
            weave: Rib,
            period: mm(2.2),
            relief: 1.0,
            specular: 0.03,
            fuzz: 0.05,
            ..b
        },
        "cotton-interlock" => FabricLook {
            weave: Knit,
            period: mm(1.3),
            relief: 0.45,
            specular: 0.03,
            fuzz: 0.06,
            ..b
        },
        "french-terry" => FabricLook {
            weave: Knit,
            period: mm(1.8),
            relief: 0.6,
            slub: 0.05,
            fuzz: 0.15,
            ..b
        },
        "fleece" => FabricLook {
            weave: Brushed,
            period: mm(3.0),
            relief: 0.5,
            slub: 0.12,
            slub_length: mm(6.0),
            specular: 0.0,
            fuzz: 0.45,
            ..b
        },
        "scuba" => FabricLook {
            weave: None,
            relief: 0.0,
            specular: 0.12,
            power: 18.0,
            sheen: 0.05,
            fuzz: 0.02,
            ..b
        },
        "wool-crepe" => FabricLook {
            weave: Crepe,
            period: mm(1.1),
            relief: 0.7,
            fuzz: 0.12,
            ..b
        },
        "wool-suiting" => FabricLook {
            weave: Twill,
            period: mm(1.1),
            relief: 0.45,
            contrast: 0.08,
            specular: 0.1,
            power: 20.0,
            sheen: 0.15,
            sheen_both: false,
            ..b
        },
        "wool-flannel" => FabricLook {
            weave: Brushed,
            period: mm(1.8),
            relief: 0.25,
            slub: 0.1,
            slub_length: mm(5.0),
            fuzz: 0.4,
            specular: 0.01,
            ..b
        },
        "wool-coating" => FabricLook {
            weave: Felt,
            period: mm(3.0),
            relief: 0.5,
            fuzz: 0.55,
            specular: 0.0,
            ..b
        },
        "leather" => FabricLook {
            weave: Leather,
            period: mm(2.0),
            relief: 0.4,
            specular: 0.34,
            power: 14.0,
            ..b
        },
        "faux-leather" => FabricLook {
            weave: FauxLeather,
            period: mm(1.3),
            relief: 0.3,
            specular: 0.55,
            power: 45.0,
            ..b
        },
        "quilted" => FabricLook {
            weave: Quilted,
            period: mm(0.7),
            specular: 0.14,
            power: 14.0,
            ..b
        }
        .quilted(1, mm(60.0)),
        "stretch-twill" => FabricLook {
            weave: Twill,
            period: mm(1.5),
            relief: 0.55,
            contrast: 0.12,
            specular: 0.05,
            ..b
        },
        "cotton-twill" => FabricLook {
            weave: Twill,
            period: mm(1.7),
            relief: 0.6,
            contrast: 0.14,
            specular: 0.04,
            ..b
        },
        "corduroy" => FabricLook {
            weave: Cord,
            period: mm(3.4),
            relief: 1.0,
            contrast: 0.1,
            fuzz: 0.35,
            specular: 0.0,
            sheen: 0.2,
            sheen_both: false,
            ..b
        },
        "velvet" => FabricLook {
            weave: None,
            relief: 0.0,
            slub: 0.06,
            slub_length: mm(40.0),
            fuzz: 0.8,
            specular: 0.0,
            sheen: 0.35,
            sheen_power: 6.0,
            ..b
        },
        "denim" => FabricLook {
            weave: Twill,
            period: mm(2.4),
            relief: 0.8,
            contrast: 0.55,
            slub: 0.3,
            slub_length: mm(30.0),
            specular: 0.03,
            ..b
        },
        "canvas" => FabricLook {
            weave: Basket,
            period: mm(2.0),
            relief: 0.9,
            contrast: 0.1,
            slub: 0.1,
            specular: 0.02,
            ..b
        },
        _ => return Option::None,
    })
}

/// The look of a fabric type of a measured fabric (`toile_engine::FABRIC_TYPES`), or `None`.
pub fn fabric_type_look(key: &str) -> Option<FabricLook> {
    preset_look(match key {
        "light-woven" => "cotton-voile",
        "medium-woven" => "cotton-poplin",
        "knit" => "cotton-jersey",
        "suiting" => "wool-suiting",
        "heavy-woven" => "cotton-twill",
        "leather" => "leather",
        _ => return None,
    })
}

/// An affine map from a vertex's UV `(grain u, grain v in m; pattern x, y in mm)` to texture
/// coordinates: `s = dot(s, uv) + offset[0]`, `t = dot(t, uv) + offset[1]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextureMap {
    /// The image (its ID, as in [`crate::ViewportRenderer::set_texture`]).
    pub image: u64,
    pub s: [f32; 4],
    pub t: [f32; 4],
    pub offset: [f32; 2],
}

/// A print that repeats along the grain: one repeat is `width` × `height` mm, turned `angle`
/// degrees from the grain (clockwise on the pattern, y down), moved by `offset` mm (x along the
/// weft, y along the warp). The texture repeats (its sampler wraps).
pub fn print_map(image: u64, width: f64, height: f64, angle: f64, offset: [f64; 2]) -> TextureMap {
    let (sin, cos) = angle.to_radians().sin_cos();
    // The print's x axis in the fabric's frame is (cos, sin), its y axis (−sin, cos); a point q
    // (mm) of the fabric shows the print at q − offset.
    let (sx, sy) = (cos / width, sin / width);
    let (tx, ty) = (-sin / height, cos / height);
    TextureMap {
        image,
        s: [(1000.0 * sx) as f32, (1000.0 * sy) as f32, 0.0, 0.0],
        t: [(1000.0 * tx) as f32, (1000.0 * ty) as f32, 0.0, 0.0],
        offset: [
            (-(sx * offset[0] + sy * offset[1])) as f32,
            (-(tx * offset[0] + ty * offset[1])) as f32,
        ],
    }
}

/// A logo: its middle at `center` (pattern mm), `width` × `height` mm, turned `angle` degrees
/// (clockwise on the pattern). The texture is clamped; outside the image the shader draws nothing.
pub fn logo_map(image: u64, center: [f64; 2], width: f64, height: f64, angle: f64) -> TextureMap {
    let (sin, cos) = angle.to_radians().sin_cos();
    let (sx, sy) = (cos / width, sin / width);
    let (tx, ty) = (-sin / height, cos / height);
    TextureMap {
        image,
        s: [0.0, 0.0, sx as f32, sy as f32],
        t: [0.0, 0.0, tx as f32, ty as f32],
        offset: [
            (0.5 - (sx * center[0] + sy * center[1])) as f32,
            (0.5 - (tx * center[0] + ty * center[1])) as f32,
        ],
    }
}

/// What a piece (or a part of the cloth) shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Surface {
    /// Linear color; `None`: the palette's cloth color.
    pub color: Option<[f32; 4]>,
    pub look: FabricLook,
    pub print: Option<TextureMap>,
    pub logos: Vec<TextureMap>,
    /// Topstitch on it (v2 ticket 17), over the logos.
    pub stitches: Vec<Stitching>,
    /// It has pressed pleats (v2 ticket 24): a still lights the slots between their layers, and
    /// draws no lip behind the layers that lie under.
    pub pressed: bool,
    /// Lines on the pattern (mm) along which the cloth is shaded softly: where a pressed fold
    /// lies on it (v2 ticket 24).
    pub shades: Vec<Vec<[f32; 2]>>,
    /// The thickness of a thick material's cut edge, m (v2 ticket 36); 0 for another fabric.
    pub thickness: f32,
    /// A part turned over that has a facing on it (v2 ticket 25, a lapel): where
    /// `x · n0 + y · n1 > c` on the pattern (mm), the back of the cloth is a right side.
    pub faced: Option<[f32; 3]>,
}

/// Topstitch of one color on a surface (v2 ticket 17): thread lines on the pattern (mm, the `z, w`
/// of the UVs), dashed as stitches. The shader measures each pixel's distance to them in the
/// pattern, so they are sharp at any distance near; a line thinner than a pixel is drawn one pixel
/// wide and fainter, and its dashes turn into their average.
#[derive(Debug, Clone, PartialEq)]
pub struct Stitching {
    /// Linear color.
    pub color: [f32; 4],
    pub lines: Vec<Vec<[f32; 2]>>,
}

impl Default for Surface {
    fn default() -> Self {
        Self {
            color: None,
            look: FabricLook::DEFAULT,
            print: None,
            logos: Vec::new(),
            stitches: Vec::new(),
            pressed: false,
            shades: Vec::new(),
            thickness: 0.0,
            faced: None,
        }
    }
}

impl TextureMap {
    /// The texture coordinates of a UV (as the shader computes them).
    pub fn apply(&self, uv: [f32; 4]) -> [f32; 2] {
        let dot = |a: [f32; 4]| a.iter().zip(uv).map(|(a, b)| a * b).sum::<f32>();
        [dot(self.s) + self.offset[0], dot(self.t) + self.offset[1]]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEYS: [&str; 33] = [
        "silk-organza",
        "polyester-chiffon",
        "cotton-voile",
        "polyester-taffeta",
        "polyester-georgette",
        "silk-satin",
        "polyester-crepe",
        "viscose-challis",
        "cotton-poplin",
        "stretch-poplin",
        "cotton-oxford",
        "linen",
        "cotton-jersey",
        "cotton-spandex-jersey",
        "cotton-pique",
        "rib-knit",
        "cotton-interlock",
        "french-terry",
        "fleece",
        "scuba",
        "wool-crepe",
        "wool-suiting",
        "wool-flannel",
        "wool-coating",
        "stretch-twill",
        "cotton-twill",
        "corduroy",
        "velvet",
        "denim",
        "canvas",
        "leather",
        "faux-leather",
        "quilted",
    ];

    #[test]
    fn every_preset_has_a_look() {
        for key in KEYS {
            let look = preset_look(key).unwrap_or_else(|| panic!("{key}"));
            assert!(look.period > 0.0 && look.period < 0.005, "{key}");
            let thick = ["leather", "faux-leather", "wool-coating", "quilted"].contains(&key);
            assert_eq!(look.is_material(), thick, "{key}");
        }
        assert_eq!(preset_look("tweed"), None);
        for key in [
            "light-woven",
            "medium-woven",
            "knit",
            "suiting",
            "heavy-woven",
            "leather",
        ] {
            assert!(fabric_type_look(key).is_some(), "{key}");
        }
        // The four of the ticket's check differ in their structure or their shine.
        let looks = ["cotton-poplin", "silk-satin", "denim", "cotton-jersey"]
            .map(|k| preset_look(k).unwrap());
        for (i, a) in looks.iter().enumerate() {
            for b in &looks[i + 1..] {
                assert!(a.weave != b.weave || (a.sheen - b.sheen).abs() > 0.3);
            }
        }
    }

    #[test]
    fn a_quilt_stands_up_between_its_seams() {
        let look = preset_look("quilted").unwrap();
        let size = 0.06;
        for pattern in [1, 2, 3] {
            let look = look.quilted(pattern, size);
            // A seam runs through the origin; the middle of a cell is half a size from two.
            assert_eq!(look.puff_at(0.0, 0.0), 0.0, "{pattern}");
            let middle = if pattern == 1 {
                [0.0, size * std::f32::consts::FRAC_1_SQRT_2]
            } else {
                [size / 2.0, size / 2.0]
            };
            let high = look.puff_at(middle[0], middle[1]);
            assert!((high - look.puff()).abs() < 1.0e-5, "{pattern}: {high}");
        }
        assert!(look.puff() > 0.005);
        assert_eq!(preset_look("denim").unwrap().puff_at(0.03, 0.03), 0.0);
    }

    #[test]
    fn a_quilts_cells_leave_the_weave_fields_as_they_are() {
        // The topstitch's shader reads the slub and the twill of any fabric.
        let look = preset_look("quilted").unwrap();
        let cells = look.quilted(2, 0.1);
        assert_eq!(
            (cells.slub_length, cells.twill),
            (look.slub_length, look.twill)
        );
    }

    #[test]
    fn a_print_repeats_along_the_grain() {
        let map = print_map(1, 100.0, 50.0, 0.0, [0.0, 0.0]);
        // 100 mm along the weft is one repeat; 50 mm along the warp is one repeat.
        assert_eq!(map.apply([0.1, 0.0, 0.0, 0.0]), [1.0, 0.0]);
        assert_eq!(map.apply([0.0, 0.05, 0.0, 0.0]), [0.0, 1.0]);
        // Turned 90° clockwise: the print's x goes along the warp.
        let map = print_map(1, 100.0, 50.0, 90.0, [0.0, 0.0]);
        let [s, t] = map.apply([0.0, 0.1, 0.0, 0.0]);
        assert!((s - 1.0).abs() < 1e-6 && t.abs() < 1e-6, "{s} {t}");
        // Moved by 25 mm along the weft: the point at 25 mm shows the print's origin.
        let map = print_map(1, 100.0, 50.0, 0.0, [25.0, 0.0]);
        assert_eq!(map.apply([0.025, 0.0, 0.0, 0.0]), [0.0, 0.0]);
    }

    #[test]
    fn a_logo_covers_its_rectangle() {
        let map = logo_map(2, [100.0, 50.0], 40.0, 20.0, 0.0);
        assert_eq!(map.apply([9.0, 9.0, 100.0, 50.0]), [0.5, 0.5]);
        assert_eq!(map.apply([0.0, 0.0, 80.0, 40.0]), [0.0, 0.0]);
        assert_eq!(map.apply([0.0, 0.0, 120.0, 60.0]), [1.0, 1.0]);
        let map = logo_map(2, [0.0, 0.0], 40.0, 20.0, 90.0);
        let [s, t] = map.apply([0.0, 0.0, 0.0, 20.0]);
        assert!((s - 1.0).abs() < 1e-6 && (t - 0.5).abs() < 1e-6, "{s} {t}");
    }
}
