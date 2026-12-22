//! Garment templates and designs for JavaScript (v2 ticket 01): `designTemplates()` (the built-in
//! templates, for File › New from template) and `sizeCharts()` (the sizes of the Design panel).
//! The commands `addDesign`, `setDesignSize` and `setDesignOption` and the snapshot's `designs`
//! are in the protocol (`lib.rs`).

use serde::Serialize;
use toile_engine::template::{size_charts, templates};
use wasm_bindgen::prelude::*;

use crate::to_js;

#[wasm_bindgen(typescript_custom_section)]
const DESIGN_TYPES: &'static str = r#"
/** A stable design ID (v2 ticket 01), from the same counter as the other IDs. */
export type DesignId = number;

/** The body a design is drafted for: a size of a size chart (sizeCharts()), or a person's measurements. */
export type DesignSize =
  | { type: "chart"; chart: string; size: string }
  | { type: "body"; measurements: Mannequin };

/** An option value of a design: a number (cm) or a choice. */
export type OptionValue = number | string;

/** The names of a new design's parts in the language of the user: the design, its fabric (the template's library fabric) and its pieces by template key (designTemplates()[i].pieces). */
export interface DesignNames {
  design: string;
  fabric: string;
  pieces: Record<string, string>;
}

/** An option of a design's template with its value. The catalogs have its name (`designOption.<name>`) and its choices' names (`designChoice.<name>.<choice>`). */
export type DesignOption =
  | { name: string; kind: "choice"; choices: string[]; value: string; default: string; set: boolean }
  /** cm; `set`: the recipe sets it (false: the default). */
  | { name: string; kind: "number"; value: number; min: number; max: number; default: number; step: number; set: boolean };

/** A design of the project (v2 ticket 01). */
export interface DesignSnapshot {
  id: DesignId;
  name: string;
  /** The template's id, or null for a design of an older file. */
  template: string | null;
  templateVersion: number | null;
  size: DesignSize | null;
  /** Every option of the template with its value (empty for a detached design). */
  options: DesignOption[];
  fabric: FabricId | null;
  /** True if a change of the size or an option makes the pieces again; false: detached (its pieces were edited, or an older file). */
  live: boolean;
  pieces: PieceId[];
  seams: SeamId[];
}

/** A built-in garment template. Its name is `template.<id>` in the catalogs; its pieces' names `designPiece.<key>`. */
export interface DesignTemplate {
  id: string;
  version: number;
  /** The keys of its cut pieces, in order. */
  pieces: string[];
  /** The library fabric of its pieces (a preset key), or null. */
  fabric: string | null;
  /** Every catalog key of its texts. */
  textKeys: string[];
}

/** A size chart: its sizes, from small to large, and the default size. */
export interface SizeChart {
  id: string;
  /** The kind of body of its sizes (v2 ticket 02). */
  kind: BodyKind;
  sizes: string[];
  default: string;
}
"#;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TemplateInfo<'a> {
    id: &'a str,
    version: u32,
    pieces: Vec<&'a str>,
    fabric: Option<&'a str>,
    text_keys: Vec<String>,
}

#[derive(Serialize)]
struct ChartInfo<'a> {
    id: &'a str,
    kind: toile_avatar::BodyKind,
    sizes: &'a [String],
    default: &'a str,
}

/// The built-in garment templates (`toile_engine::template::templates`).
#[wasm_bindgen(js_name = designTemplates, unchecked_return_type = "DesignTemplate[]")]
pub fn design_templates() -> Result<JsValue, JsError> {
    let list: Vec<TemplateInfo> = templates()
        .iter()
        .map(|t| TemplateInfo {
            id: &t.id,
            version: t.version,
            pieces: t
                .pieces
                .iter()
                .flat_map(|p| p.copies.iter().map(|c| c.key.as_str()))
                .collect(),
            fabric: t.fabric.as_deref(),
            text_keys: t.text_keys(),
        })
        .collect();
    to_js(&list)
}

/// The built-in size charts (`toile_engine::template::size_charts`).
#[wasm_bindgen(js_name = sizeCharts, unchecked_return_type = "SizeChart[]")]
pub fn size_charts_js() -> Result<JsValue, JsError> {
    let list: Vec<ChartInfo> = size_charts()
        .iter()
        .map(|c| ChartInfo {
            id: &c.id,
            kind: c.kind,
            sizes: &c.sizes,
            default: &c.default,
        })
        .collect();
    to_js(&list)
}

/// The body of a size of a built-in size chart, cm (v2 ticket 02: the Model tab's presets), or
/// `null` if there is no such size.
#[wasm_bindgen(js_name = chartBody, unchecked_return_type = "Mannequin | null")]
pub fn chart_body(chart: &str, size: &str) -> Result<JsValue, JsError> {
    let body = toile_engine::template::size_chart(chart).and_then(|c| c.measurements(size));
    to_js(&body)
}
