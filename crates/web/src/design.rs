//! Garment templates and designs for JavaScript (v2 ticket 01): `designTemplates()` (the built-in
//! templates, for File › New from template) and `sizeCharts()` (the sizes of the Design panel).
//! `designDetails()` (the necklines and sleeves, v2 ticket 05). The commands `addDesign`,
//! `setDesignSize`, `setDesignOption`, `setDesignDetail` and `setDetailOption` and the snapshot's `designs`
//! are in the protocol (`lib.rs`).

use serde::Serialize;
use toile_engine::Command;
use toile_engine::template::{details, size_charts, templates};
use wasm_bindgen::prelude::*;

use crate::{Engine, message_error, to_js};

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
  /** In `unit` (cm, or % for a share); `set`: the recipe sets it (false: the default). */
  | { name: string; kind: "number"; value: number; min: number; max: number; default: number; step: number; unit: "cm" | "%"; set: boolean };

/** A design of the project (v2 ticket 01). */
export interface DesignSnapshot {
  id: DesignId;
  name: string;
  /** The template's id, or null for a design of an older file. */
  template: string | null;
  templateVersion: number | null;
  size: DesignSize | null;
  /** Every option of the template with its value (empty for a detached design). The options of the details are with their attach points. */
  options: DesignOption[];
  /** The template's attach points, each with the detail on it, the details that fit and the detail's options (v2 ticket 05; empty for a detached design). */
  attach: DesignAttach[];
  /** The trims that the template and the details declare (v2 ticket 17), with whether each is on. */
  trims: { key: string; kind: TrimSpec["kind"]; on: boolean }[];
  fabric: FabricId | null;
  /** True if a change of the size or an option makes the pieces again; false: detached (its pieces were edited, or an older file). */
  live: boolean;
  /** True for the one design on screen (v2 ticket 12). */
  shown: boolean;
  /** Its colorways (the snapshot's `colorways` are the shown design's). */
  colorways: ColorwaySnapshot[];
  /** The fabric and the print of each of its pieces now (the line sheet). */
  look: ColorwaySnapshot['pieces'];
  pieces: PieceId[];
  seams: SeamId[];
  /** The lining (v2 ticket 27): absent if the design takes none. `shorter`: how much above the hem, mm; null: no lining. */
  lining?: { shorter: number | null };
  /** Why the template takes no lining (v2 ticket 35): the key of the app's message for it. */
  noLining?: string;
}

/** An attach point of a design (v2 ticket 05): where details go. The kind is "neckline" or "armhole" for the T-shirt. */
export interface DesignAttach {
  kind: string;
  /** The id of the detail on it, or null (the template as it is: a raw edge). */
  detail: string | null;
  /** The detail that a new design starts with, or null. */
  start: string | null;
  /** The ids of the details that fit the template here, in the order of the list. */
  offered: string[];
  /** The options of the detail on it. */
  options: DesignOption[];
  /** The pieces of the design that the detail adds (v2 ticket 08: its part of the garment). */
  pieces: PieceId[];
}

/** A built-in detail (v2 ticket 05): a neckline or a sleeve. Its name is `detail.<id>` in the catalogs; its options `designOption.<name>`; its pieces' names `designPiece.<key>`. */
export interface DesignDetail {
  id: string;
  version: number;
  /** The kind of attach point it goes to. */
  attach: string;
  /** The keys of the cut pieces it adds. */
  pieces: string[];
  /** Every catalog key of its texts. */
  textKeys: string[];
}

/** A built-in garment template. Its name is `template.<id>` in the catalogs; its pieces' names `designPiece.<key>`. */
export interface DesignTemplate {
  id: string;
  version: number;
  /** The keys of its cut pieces, in order. */
  pieces: string[];
  /** The library fabric of its pieces (a preset key), or null. */
  fabric: string | null;
  /** The kinds of its attach points, in order (v2 ticket 05). */
  attach: string[];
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
    attach: Vec<&'a str>,
    text_keys: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DetailInfo<'a> {
    id: &'a str,
    version: u32,
    attach: &'a str,
    pieces: &'a [String],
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
            attach: t.attach.iter().map(|a| a.kind.as_str()).collect(),
            text_keys: t.text_keys(),
        })
        .collect();
    to_js(&list)
}

/// The built-in details (`toile_engine::template::details`), in the order of the Details list.
#[wasm_bindgen(js_name = designDetails, unchecked_return_type = "DesignDetail[]")]
pub fn design_details() -> Result<JsValue, JsError> {
    let list: Vec<DetailInfo> = details()
        .iter()
        .map(|d| DetailInfo {
            id: &d.id,
            version: d.version,
            attach: &d.attach,
            pieces: &d.piece_keys,
            text_keys: d.text_keys(),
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

#[wasm_bindgen]
impl Engine {
    /// True if the app must ask before `command`: it takes a design off its template (v2 ticket
    /// 15, `toile_engine::Engine::detaches_design`). Changes nothing.
    pub fn detaches(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Command")] command: JsValue,
    ) -> bool {
        serde_wasm_bindgen::from_value(command)
            .is_ok_and(|command| self.core.borrow().detaches_design(&command))
    }

    /// `dispatch` for a command that the user confirmed: the design leaves its template in the
    /// same undo step (`toile_engine::Engine::apply_off_template`).
    #[wasm_bindgen(js_name = dispatchOffTemplate, unchecked_return_type = "Snapshot")]
    pub fn dispatch_off_template(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Command")] command: JsValue,
    ) -> Result<JsValue, JsValue> {
        let command: Command = serde_wasm_bindgen::from_value(command)
            .map_err(|e| JsError::new(&format!("The engine cannot read the command: {e}")))?;
        let snapshot = self
            .core
            .borrow_mut()
            .apply_off_template(command)
            .map_err(|e| message_error(&e.message()))?;
        Ok(to_js(&snapshot)?)
    }
}
