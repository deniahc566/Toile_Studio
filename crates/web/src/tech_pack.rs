//! The data of the tech pack (v2 ticket 13): `engine.techPack(design)` gives the flats, the
//! measurement chart and the lists, for the app's PDF writer (`app/src/tech-pack/`, loaded when
//! the user exports). See `toile_engine::Engine::tech_pack`.

use toile_engine::DesignId;
use wasm_bindgen::prelude::*;

use crate::{Engine, message_error, to_js};

#[wasm_bindgen(typescript_custom_section)]
const TECH_PACK_TYPES: &'static str = r##"
/** One path of a flat: SVG path data with absolute M, L, C and Z, cm. */
export interface FlatShape {
  d: string;
  /** "paper" (the cloth), "inside" (the cloth seen from inside) or null. */
  fill: 'paper' | 'inside' | null;
  /** The thick line, the thin line or none. */
  stroke: 'outline' | 'detail' | null;
  /** A dashed line: a stitching. */
  dash: boolean;
}

/** The front or the back of a flat. */
export interface FlatView {
  view: 'front' | 'back';
  shapes: FlatShape[];
  /** Around the shapes, the measure lines and their letters: [x0, y0, x1, y1], cm. */
  bounds: [number, number, number, number];
}

/** A point of measure. */
export interface TechPackMeasure {
  /** "A", "B" … as on the flat. */
  letter: string;
  /** The text key is `pom.<name>`. */
  name: string;
  view: 'front' | 'back';
  line: [number, number, number, number];
  label: [number, number];
  /** cm, one for each column of `sizes`. */
  values: (number | null)[];
}

export interface TechPackPiece {
  key: string;
  names: string[];
  cut: number;
  mirrored: boolean;
  onFold: boolean;
  /** An index into `fabrics`. */
  fabric: number;
  darts: number;
  /** The seam allowance of each edge, mm (`designEdge.<edge>`). */
  edges: { edge: string; allowance: number }[];
  /** The interfacing of the piece and of strips along its edges (v2 ticket 27). */
  interfacing: Weight | null;
  strips: { width: number; weight: Weight }[];
}

export interface TechPackFabric {
  /** Null: the default fabric. */
  name: string | null;
  preset: string | null;
  color: string | null;
  /** m², the cutting lines times the number of pieces, one for each column. */
  area: number[];
}

export interface TechPackPrint {
  name: string;
  /** One repeat, mm. */
  width: number;
  height: number;
  angle: number;
  pieces: string[];
}

export interface TechPackLogo {
  piece: string;
  image: string;
  width: number;
  height: number;
  x: number;
  y: number;
  angle: number;
}

export interface TechPackColorway {
  name: string;
  active: boolean;
  pieces: { piece: string; fabric: string | null; color: string | null; print: string | null }[];
}

export interface TechPackTrim {
  kind: 'buttons' | 'zip' | 'topstitch';
  /** The text key is `designTrim.<key>`. */
  key: string | null;
  /** Buttons: the diameter; zip: its length; topstitch: its distance from the edge. mm. */
  size: number;
  /** Buttons and zips: how many; topstitch: rows. */
  count: number;
  /** Zip: its tape; topstitch: its thread lines. mm. */
  length: number;
  color: string;
  pieces: string[];
}

export interface TechPackSide {
  piece: string;
  edges: string[];
}

export interface TechPackSeam {
  a: TechPackSide;
  b: TechPackSide;
  /** mm. */
  length: number;
  /** The planned ease, side A minus side B, mm. */
  ease: [number, number] | null;
  /** The sides are buttoned together, not sewn. */
  closure: boolean;
}

/** The elastic of an edge of a piece to cut (v2 ticket 37). */
export interface TechPackElastic {
  /** The names of the pieces cut from that template piece. */
  names: string[];
  /** The template edge's name. */
  edge: string;
  /** The elastic's length as a share of the edge's. */
  ratio: number;
  /** The elastic for all the cut pieces at each column, mm. */
  lengths: (number | null)[];
}

/** What techPack gives. */
export interface TechPack {
  name: string;
  template: string;
  details: string[];
  options: { name: string; number: number | null; unit: "cm" | "%"; choice: string | null }[];
  /** The columns of the chart: the sizes, and null for a person's measurements. */
  sizes: (string | null)[];
  /** The column of the design's own size. */
  size: number;
  views: FlatView[];
  measures: TechPackMeasure[];
  pieces: TechPackPiece[];
  fabrics: TechPackFabric[];
  prints: TechPackPrint[];
  logos: TechPackLogo[];
  colorways: TechPackColorway[];
  trims: TechPackTrim[];
  seams: TechPackSeam[];
  /** The elastics to cut (v2 ticket 37). */
  elastics: TechPackElastic[];
  /** The pockets that are in no seam: stitched on along their marked lines. */
  stitchedOn: string[];
  /** The bags of in-seam pockets: in no seam, sewn into the side seam. */
  inSeam: string[];
}
"##;

#[wasm_bindgen]
impl Engine {
    /// The tech pack of a design: its flats, its measurement chart and its lists. It changes
    /// nothing. Throws an `Error` (`key` and `values`: the message for the user) if the design
    /// left its template (`techPack.detached`) or cannot be drawn.
    #[wasm_bindgen(js_name = techPack, unchecked_return_type = "TechPack")]
    pub fn tech_pack(&self, design: f64) -> Result<JsValue, JsValue> {
        match self.core.borrow().tech_pack(DesignId(design as u64)) {
            Ok(pack) => to_js(&pack).map_err(JsValue::from),
            Err(error) => Err(message_error(&error.message())),
        }
    }
}
