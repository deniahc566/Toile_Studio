//! Size charts (v2 ticket 01): the body measurements of each size, as data with a source for each
//! value. A chart file (`crates/engine/templates/size-chart-*.json`):
//!
//! ```json
//! {
//!   "format": "toile-size-chart", "formatVersion": 1, "id": "vn-women", "kind": "female",
//!   "sizes": ["S", "M", "L", "XL"], "default": "M",
//!   "sources": { "shop": { "title": "…", "url": "…", "reached": "…" } },
//!   "values": {
//!     "bust": { "S": { "value": 83, "source": { "ref": "shop", "note": "81–85" } }, "M": { "value": 88, "source": "assumed" } }
//!   }
//! }
//! ```
//!
//! Every size has a value for every measurement of its kind (`BodyKind::measurements`: the men's
//! chart has no under-bust), in the measurement's range
//! and plausible for the size's body (`Measurements::check`). `kind`: the body kind of its sizes
//! (v2 ticket 02; "female" if the chart does not say).

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Serialize;
use serde_json::Value;
use toile_avatar::{BodyKind, Measurement, Measurements};

use super::{
    Fields, Source, SourceRef, TemplateError, format_error, invalid, parse_sources, source_ref,
};

/// The `format` of a size chart file.
pub const SIZE_CHART_FORMAT: &str = "toile-size-chart";

const BUILT_IN: &[&str] = &[
    include_str!(concat!(
        env!("OUT_DIR"),
        "/templates/size-chart-vn-women.json"
    )),
    include_str!(concat!(
        env!("OUT_DIR"),
        "/templates/size-chart-vn-men.json"
    )),
];

/// One value of a size chart: cm, with its source.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SizeValue {
    pub value: f64,
    pub source: SourceRef,
}

/// A checked size chart.
#[derive(Debug, Clone, PartialEq)]
pub struct SizeChart {
    pub id: String,
    /// The kind of body of its sizes.
    pub kind: BodyKind,
    pub sizes: Vec<String>,
    pub default: String,
    pub sources: BTreeMap<String, Source>,
    /// For each size (in the order of `sizes`), the value of each measurement.
    pub values: Vec<BTreeMap<&'static str, SizeValue>>,
}

/// The built-in size charts, parsed and checked once.
pub fn size_charts() -> &'static [SizeChart] {
    static CHARTS: OnceLock<Vec<SizeChart>> = OnceLock::new();
    CHARTS.get_or_init(|| {
        BUILT_IN
            .iter()
            .map(|text| {
                SizeChart::parse(text).unwrap_or_else(|e| panic!("a built-in size chart: {e}"))
            })
            .collect()
    })
}

/// The built-in size chart with this id.
pub fn size_chart(id: &str) -> Option<&'static SizeChart> {
    size_charts().iter().find(|c| c.id == id)
}

impl SizeChart {
    /// Reads and checks a size chart file.
    pub fn parse(text: &str) -> Result<SizeChart, TemplateError> {
        let value: Value = serde_json::from_str(text)
            .map_err(|e| format_error("sizeChart", format!("not valid JSON: {e}")))?;
        let root = Fields::object(&value, "sizeChart")?;
        if root.string("format")? != SIZE_CHART_FORMAT {
            return Err(format_error(
                "format",
                format!("not \"{SIZE_CHART_FORMAT}\""),
            ));
        }
        if root.uint("formatVersion")? != 1 {
            return Err(format_error(
                "formatVersion",
                "this engine reads format version 1",
            ));
        }
        let id = root.string("id")?.to_owned();
        let kind = match root.optional_string("kind")? {
            None => BodyKind::Female,
            Some(name) => BodyKind::from_name(name).ok_or_else(|| {
                invalid(
                    "kind",
                    format!("'{name}' is not a body kind (female, male)"),
                )
            })?,
        };
        let mut sizes = Vec::new();
        for (i, size) in root.array("sizes")?.iter().enumerate() {
            let size = size
                .as_str()
                .filter(|s| !s.is_empty())
                .ok_or_else(|| format_error(format!("sizes[{i}]"), "a size is a text"))?;
            if sizes.iter().any(|s| s == size) {
                return Err(invalid(
                    format!("sizes[{i}]"),
                    format!("the size '{size}' is two times in the list"),
                ));
            }
            sizes.push(size.to_owned());
        }
        if sizes.is_empty() {
            return Err(invalid("sizes", "a chart has one size or more"));
        }
        let default = root.string("default")?.to_owned();
        if !sizes.contains(&default) {
            return Err(invalid(
                "default",
                format!("'{default}' is not one of the sizes"),
            ));
        }
        let sources = parse_sources(root.optional("sources"), "sources")?;
        let table = Fields::object(root.get("values")?, "values")?;
        let mut values: Vec<BTreeMap<&'static str, SizeValue>> = vec![BTreeMap::new(); sizes.len()];
        for measurement in kind.measurements() {
            let name = measurement.name();
            let at = format!("values.{name}");
            let row = Fields::object(table.get(name)?, &at)?;
            for (s, size) in sizes.iter().enumerate() {
                let at_cell = format!("{at}.{size}");
                let cell = Fields::object(row.get(size)?, &at_cell)?;
                let value = cell.number("value")?;
                let [min, max] = measurement.range();
                if !(min..=max).contains(&value) {
                    return Err(invalid(
                        format!("{at_cell}.value"),
                        format!("{value} cm is not from {min} to {max} cm"),
                    ));
                }
                let source = source_ref(
                    &sources,
                    cell.optional("source"),
                    &format!("{at_cell}.source"),
                )?;
                cell.no_other(&["value", "source"])?;
                values[s].insert(name, SizeValue { value, source });
            }
            let names: Vec<&str> = sizes.iter().map(String::as_str).collect();
            row.no_other(&names)?;
        }
        let names: Vec<&str> = kind.measurements().map(|m| m.name()).collect();
        table.no_other(&names)?;
        root.no_other(&[
            "format",
            "formatVersion",
            "id",
            "kind",
            "sizes",
            "default",
            "sources",
            "values",
        ])?;
        let chart = SizeChart {
            id,
            kind,
            sizes,
            default,
            sources,
            values,
        };
        for size in &chart.sizes {
            let body = chart.measurements(size).expect("a size of the chart");
            if let Err(error) = body.check() {
                return Err(invalid(
                    format!("values.{}.{size}", error.measurement.name()),
                    format!("not plausible for this size's body: {error}"),
                ));
            }
        }
        Ok(chart)
    }

    /// The body measurements of a size, or `None` if the chart has no such size.
    pub fn measurements(&self, size: &str) -> Option<Measurements> {
        let index = self.sizes.iter().position(|s| s == size)?;
        let mut out = Measurements {
            kind: self.kind,
            ..self.kind.default_body()
        };
        for measurement in self.kind.measurements() {
            out.set_value(measurement, self.values[index][measurement.name()].value);
        }
        Some(out)
    }

    /// How a detail follows its main measurement in this chart: the straight line through its
    /// sizes (least squares) against the main measurement of its band
    /// (`Measurement::band`): `(main, value at 0, change per cm)`.
    pub fn link(&self, detail: Measurement) -> (Measurement, f64, f64) {
        let main = detail.band(self.kind).main;
        let points: Vec<(f64, f64)> = self
            .values
            .iter()
            .map(|v| (v[main.name()].value, v[detail.name()].value))
            .collect();
        let n = points.len() as f64;
        let (mx, my) = points
            .iter()
            .fold((0.0, 0.0), |(a, b), (x, y)| (a + x / n, b + y / n));
        let sxx: f64 = points.iter().map(|(x, _)| (x - mx) * (x - mx)).sum();
        let sxy: f64 = points.iter().map(|(x, y)| (x - mx) * (y - my)).sum();
        let slope = if sxx > 0.0 { sxy / sxx } else { 0.0 };
        (main, my - slope * mx, slope)
    }
}
