//! Draws the flat of one drafted garment from its flat files (`mod.rs`), and measures its points
//! of measure. All lengths in cm in the pattern's frame (the center line is x = 0).

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::geom::{
    Seg, add, along, circle, flatten, flip, len, lerp, map, mirrored, offset, pt, reverse, scale,
    start_at_x, sub, svg, svg_line, unit,
};
use super::{
    At, Element, Flat, Measure, MeasureKind, Names, Num, PathItem, SleevePart, Toward, ViewName,
    Weight,
};
use crate::geometry::Point;
use crate::id::PieceId;
use crate::piece::knife_starts;
use crate::template::{Drafted, DraftedPiece, DraftedPlace, StepValue, Template};
use crate::trim::{STITCH_ROW_GAP, TrimLine, TrimSpec};

/// A point of the center line is this near to x = 0.
const ON_CENTER: f64 = 0.02;
/// Two letters of points of measure are at least this far apart, cm.
pub(crate) const LABEL_GAP: f64 = 3.5;
/// How far a hem's stitching is from the edge of its hem allowance, cm.
const HEM_STITCH_IN: f64 = 0.3;
/// The waves of a ruffle's free edge: their length and their largest height, cm.
const WAVE: (f64, f64) = (3.2, 0.45);
/// How far the two sides of a slit stand apart at the bottom, cm.
const SLIT_GAP: f64 = 1.5;
/// How much wider than the sleeve its turned hem is drawn, each side, cm.
const TURN_WIDER: f64 = 0.35;
/// The angle of a sleeve from the vertical that a flat draws, degrees.
const SLEEVE_ANGLES: (f64, f64) = (22.0, 62.0);

/// One path of a flat: `d` as SVG writes it (`M`, `L`, `C`, `Z`, absolute, cm).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlatShape {
    pub d: String,
    /// "paper" (the cloth), "inside" (the cloth seen from inside) or no fill.
    pub fill: Option<&'static str>,
    /// "outline" (the thick line), "detail" (the thin line) or no line.
    pub stroke: Option<&'static str>,
    /// A dashed line: a stitching.
    pub dash: bool,
}

/// The front or the back of a flat.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlatView {
    /// "front" or "back".
    pub view: &'static str,
    pub shapes: Vec<FlatShape>,
    /// Around all the shapes: [x0, y0, x1, y1].
    pub bounds: [f64; 4],
}

/// A point of measure on the flat, with its value on the pattern.
#[derive(Debug, Clone, PartialEq)]
pub struct FlatMeasure {
    pub name: String,
    pub view: &'static str,
    /// [x0, y0, x1, y1].
    pub line: [f64; 4],
    /// Where its letter goes.
    pub label: [f64; 2],
    /// cm, from the drafted pattern.
    pub value: f64,
}

/// A trim of the design on the drafted pieces (mm).
#[derive(Debug, Clone)]
pub(crate) struct FlatTrim {
    pub key: Option<String>,
    pub spec: TrimSpec,
    pub places: Vec<DraftedPlace>,
}

/// A logo of the design on a drafted piece (mm and degrees, as `Logo`).
#[derive(Debug, Clone)]
pub(crate) struct FlatLogo {
    pub piece: usize,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub angle: f64,
}

/// What a flat is drawn from.
pub(crate) struct FlatInput<'a> {
    /// The template with the design's details merged in.
    pub template: &'a Template,
    pub drafted: &'a Drafted,
    /// The template's flat, then the flats of its details.
    pub flats: Vec<&'a Flat>,
    /// The neck is open (a button front).
    pub open: bool,
    pub trims: Vec<FlatTrim>,
    pub logos: Vec<FlatLogo>,
}

/// What a pressed pleat takes out of a drafted piece (v2 ticket 24): the outline from point
/// `from` to point `to`, `width` cm of it, which ends `end` cm from the center line.
struct Take {
    from: usize,
    to: usize,
    end: f64,
    width: f64,
}

/// The pressed pleats of a piece as a sewn garment has them: pressed to the hem, they take their
/// cloth out of the whole length of the piece.
fn takes(piece: &DraftedPiece) -> Vec<Take> {
    let x = |i: usize| (piece.points[i].1.x - piece.origin.x).abs() * 0.1;
    let mut takes = Vec::new();
    for pleat in piece.pleats.iter().filter(|p| p.pressed) {
        for (k, forward) in knife_starts(pleat.kind, pleat.reverse) {
            let (from, to) = if forward { (k + 1, k + 3) } else { (k, k + 2) };
            let (from, to) = (pleat.points[from], pleat.points[to]);
            takes.push(Take {
                from,
                to,
                end: x(to),
                width: (x(to) - x(from)).abs(),
            });
        }
    }
    takes
}

/// The segments of a piece (cm, the center line at x = 0) with its pleats closed: what is beyond
/// a pleat comes toward the center by the pleat's cloth.
fn close(segs: &mut [Seg], takes: &[Take]) {
    let shift = |p: Point| {
        let width: f64 = takes
            .iter()
            .filter(|t| p.x.abs() > t.end - 1e-6)
            .map(|t| t.width)
            .sum();
        pt(p.x - width.copysign(p.x), p.y)
    };
    for seg in segs {
        let (a, b) = (shift(seg.a), shift(seg.b));
        let (by_a, by_b) = (sub(a, seg.a), sub(b, seg.b));
        seg.handles = seg.handles.map(|(c, d)| (add(c, by_a), add(d, by_b)));
        (seg.a, seg.b) = (a, b);
    }
}

/// An outline of a drafted piece in the pattern's frame: its darts taken out, its pressed pleats
/// closed, its points moved.
#[derive(Debug, Clone)]
struct Outline {
    names: Vec<String>,
    /// Segment i goes from point i to point i + 1.
    segs: Vec<Seg>,
    /// Darts: their apex and the middle of their opening.
    darts: Vec<(Point, Point)>,
    /// The fold lines of the pressed pleats, from the top edge down to the hem.
    folds: Vec<(Point, Point)>,
}

impl Outline {
    fn index(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|n| n == name)
    }

    fn point(&self, name: &str) -> Option<Point> {
        self.index(name).map(|i| self.segs[i].a)
    }

    /// The segments from the point `from` to the point `to`, in outline order.
    fn walk(&self, from: &str, to: &str) -> Option<Vec<Seg>> {
        let (a, b) = (self.index(from)?, self.index(to)?);
        let n = self.segs.len();
        let mut out = vec![self.segs[a]];
        let mut i = (a + 1) % n;
        while i != b {
            out.push(self.segs[i]);
            i = (i + 1) % n;
        }
        Some(out)
    }
}

/// An edge as segments, from the edge's first point to its second. `ordered`: the outline runs
/// the same way (the piece is on the right of the direction of travel).
struct Edge {
    segs: Vec<Seg>,
    ordered: bool,
}

struct MouthGeometry {
    waist: Point,
    top: Point,
    bottom: Point,
    length: f64,
    below: f64,
}

struct SleeveGeometry {
    s: Point,
    a: Point,
    u: Point,
    dir: Point,
    normal: Point,
    length: f64,
    upper: f64,
    opening: f64,
    cuff: Option<(f64, f64, f64)>,
    turn: Option<f64>,
    /// The height of its ruffle.
    ruffle: Option<f64>,
}

struct View<'a> {
    input: &'a FlatInput<'a>,
    names: &'a BTreeMap<String, f64>,
    name: ViewName,
    /// Drafted piece index → its outline as this view draws it.
    placed: BTreeMap<usize, Outline>,
    shapes: Vec<FlatShape>,
    points: Vec<Point>,
    sleeve: Option<SleeveGeometry>,
    mouth: Option<MouthGeometry>,
}

pub(crate) fn build(input: &FlatInput) -> Result<(Vec<FlatView>, Vec<FlatMeasure>), String> {
    let names = values(input.drafted);
    let mut views = Vec::new();
    let mut measures = Vec::new();
    let mut built = Vec::new();
    for name in [ViewName::Front, ViewName::Back] {
        let mut view = View {
            input,
            names: &names,
            name,
            placed: BTreeMap::new(),
            shapes: Vec::new(),
            points: Vec::new(),
            sleeve: None,
            mouth: None,
        };
        view.draw()?;
        built.push(view);
    }
    for view in &built {
        let mut of_view = Vec::new();
        for measure in view.all_measures() {
            if measure.view == view.name
                && let Some(found) = view.measure(measure, &built)?
            {
                of_view.push(found);
            }
        }
        place_labels(&mut of_view);
        measures.extend(of_view);
    }
    // The measure lines and their letters are inside the bounds too.
    for view in &mut built {
        for m in measures.iter().filter(|m| m.view == view_key(view.name)) {
            let [x0, y0, x1, y1] = m.line;
            let [x, y] = m.label;
            view.points.extend([
                pt(x0, y0),
                pt(x1, y1),
                pt(x - LABEL_GAP / 2.0, y - LABEL_GAP / 2.0),
                pt(x + LABEL_GAP / 2.0, y + LABEL_GAP / 2.0),
            ]);
        }
    }
    for view in built {
        let mut bounds = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        for p in &view.points {
            bounds = [
                bounds[0].min(p.x),
                bounds[1].min(p.y),
                bounds[2].max(p.x),
                bounds[3].max(p.y),
            ];
        }
        if view.points.is_empty() {
            return Err(format!("the {} view is empty", view_key(view.name)));
        }
        views.push(FlatView {
            view: view_key(view.name),
            shapes: view.shapes,
            bounds: bounds.map(|v| (v * 100.0).round() / 100.0),
        });
    }
    Ok((views, measures))
}

fn view_key(view: ViewName) -> &'static str {
    match view {
        ViewName::Front => "front",
        ViewName::Back => "back",
    }
}

/// The values that formulas of a flat can use: the template's numbers, the coordinates of its
/// points and the lengths of its edges.
fn values(drafted: &Drafted) -> BTreeMap<String, f64> {
    let mut out = BTreeMap::new();
    for step in &drafted.steps {
        match step.value {
            StepValue::Number(n) => {
                out.insert(step.name.clone(), n);
            }
            StepValue::Point { x, y } => {
                out.insert(format!("{}.x", step.name), x);
                out.insert(format!("{}.y", step.name), y);
            }
            StepValue::Choice(_) => {}
        }
    }
    for option in &drafted.options {
        if let crate::template::ResolvedOptionKind::Number { value, .. } = option.kind {
            out.insert(option.name.clone(), value);
        }
    }
    out
}

/// Each letter goes where it is farthest from the ones before it, on its line.
fn place_labels(measures: &mut [FlatMeasure]) {
    let mut taken: Vec<Point> = Vec::new();
    for measure in measures {
        let [x0, y0, x1, y1] = measure.line;
        let (a, b) = (pt(x0, y0), pt(x1, y1));
        let mut best: Option<(f64, Point)> = None;
        // Along the line, then beside it.
        let side = unit(pt(-(b.y - a.y), b.x - a.x));
        'search: for away in [
            0.0,
            -LABEL_GAP * 0.8,
            LABEL_GAP * 0.8,
            -LABEL_GAP * 1.6,
            LABEL_GAP * 1.6,
        ] {
            // Off the center, where a button front has its buttons.
            for t in [0.32, 0.68, 0.5, 0.15, 0.85, 0.02, 0.98] {
                let p = add(lerp(a, b, t), scale(side, away));
                let free = taken
                    .iter()
                    .map(|q| q.distance(p))
                    .fold(f64::INFINITY, f64::min);
                if best.is_none_or(|(d, _)| free > d) {
                    best = Some((free, p));
                }
                if free >= LABEL_GAP {
                    break 'search;
                }
            }
        }
        let p = best.map_or(a, |(_, p)| p);
        taken.push(p);
        measure.label = [p.x, p.y];
    }
}

impl View<'_> {
    fn elements(&self) -> Vec<&Element> {
        let mut out = Vec::new();
        // The template's elements first, then each detail's; the variant after its base.
        for flat in &self.input.flats {
            let variant = if self.input.open {
                &flat.open
            } else {
                &flat.closed
            };
            let (base, more) = match self.name {
                ViewName::Front => (&flat.front, variant.as_ref().map(|v| &v.front)),
                ViewName::Back => (&flat.back, variant.as_ref().map(|v| &v.back)),
            };
            out.extend(base.iter());
            out.extend(more.into_iter().flatten());
        }
        // Sleeves lie under the body; then the inside of the neck, the body, and what lies on it.
        out.sort_by_key(|e| match e {
            Element::Sleeve { .. } => 0,
            Element::Band { edge, .. }
                if self.name == ViewName::Front
                    && edge.all().iter().any(|n| n.starts_with("back")) =>
            {
                1
            }
            Element::Line { behind: true, .. } => 1,
            Element::Inside { .. } => 2,
            Element::Piece { .. } => 3,
            _ => 4,
        });
        out
    }

    fn all_measures(&self) -> Vec<&Measure> {
        let mut out = Vec::new();
        for flat in &self.input.flats {
            out.extend(flat.measures.iter());
            let variant = if self.input.open {
                &flat.open
            } else {
                &flat.closed
            };
            out.extend(variant.iter().flat_map(|v| v.measures.iter()));
        }
        out.retain(|m| {
            !self
                .input
                .flats
                .iter()
                .any(|f| f.replaces.contains(&m.name))
        });
        out
    }

    fn number(&self, num: &Num) -> Result<f64, String> {
        num.expr
            .eval(&mut |name| self.names.get(name).copied().ok_or_else(|| name.to_owned()))
            .map_err(|e| format!("a flat formula: {e:?}"))
    }

    fn at(&self, at: &At) -> Result<Point, String> {
        Ok(pt(self.number(&at[0])?, self.number(&at[1])?))
    }

    /// The drafted piece of a key: the cut piece with the key, else the drawn copy of the
    /// template piece.
    fn drafted_index(&self, key: &str) -> Option<usize> {
        let pieces = &self.input.drafted.pieces;
        pieces
            .iter()
            .position(|p| p.key == key)
            .or_else(|| pieces.iter().position(|p| p.piece == key && !p.mirror))
    }

    fn piece_def(&self, drafted: &DraftedPiece) -> Option<&crate::template::PieceDef> {
        self.input
            .template
            .pieces
            .iter()
            .find(|p| p.key == drafted.piece)
    }

    /// The outline of drafted piece `index` with its darts out and `moves` made (for a mirrored
    /// copy, mirrored), moved by `shift`.
    fn outline(&self, index: usize, moves: &BTreeMap<String, Point>, shift: Point) -> Outline {
        let piece = &self.input.drafted.pieces[index];
        let n = piece.points.len();
        let local = |p: Point| scale(sub(p, piece.origin), 0.1);
        let mut names: Vec<String> = piece.points.iter().map(|(name, _)| name.clone()).collect();
        let mut segs: Vec<Seg> = (0..n)
            .map(|i| {
                Seg {
                    a: piece.points[i].1,
                    b: piece.points[(i + 1) % n].1,
                    handles: piece.curves[i],
                }
                .map(local)
            })
            .collect();
        let takes = takes(piece);
        close(&mut segs, &takes);
        // Where each pleat's fold shows: at its start.
        let folds: Vec<Point> = takes.iter().map(|t| segs[t.from].a).collect();
        let mut darts = Vec::new();
        let mut remove = BTreeSet::new();
        for take in &takes {
            remove.extend(take.from + 1..=take.to);
        }
        for &[s, a, e] in &piece.darts {
            let (ps, pa, pe) = (segs[s].a, segs[a].a, segs[e].a);
            darts.push((pa, lerp(ps, pe, 0.5)));
            remove.extend([s, a, e]);
        }
        if !remove.is_empty() {
            let kept: Vec<usize> = (0..n).filter(|i| !remove.contains(i)).collect();
            let joined: Vec<Seg> = kept
                .iter()
                .map(|&i| {
                    let next = (i + 1) % n;
                    if remove.contains(&next) {
                        // Over the dart to the next point that stays.
                        let mut j = next;
                        while remove.contains(&j) {
                            j = (j + 1) % n;
                        }
                        Seg::line(segs[i].a, segs[j].a)
                    } else {
                        segs[i]
                    }
                })
                .collect();
            names = kept.iter().map(|&i| names[i].clone()).collect();
            segs = joined;
        }
        // The moved points, their handles with them.
        let count = segs.len();
        for i in 0..count {
            let Some(&to) = moves.get(&names[i]) else {
                continue;
            };
            let to = if piece.mirror { flip(to) } else { to };
            let delta = sub(to, segs[i].a);
            let before = (i + count - 1) % count;
            segs[i].a = to;
            segs[i].handles = segs[i].handles.map(|(c, d)| (add(c, delta), d));
            segs[before].b = to;
            segs[before].handles = segs[before].handles.map(|(c, d)| (c, add(d, delta)));
        }
        // A seam that the moves lay on the center line is straight: a crotch curve does not show
        // on the garment laid flat (v2 ticket 37).
        for (i, seg) in segs.iter_mut().enumerate() {
            let next = &names[(i + 1) % count];
            if moves.contains_key(&names[i])
                && moves.contains_key(next)
                && seg.a.x == 0.0
                && seg.b.x == 0.0
            {
                seg.handles = None;
            }
        }
        let segs = map(&segs, |p| add(p, shift));
        let darts = darts
            .into_iter()
            .map(|(a, m)| (add(a, shift), add(m, shift)))
            .collect();
        let folds = folds
            .into_iter()
            .map(|top| {
                let top = add(top, shift);
                (top, pt(top.x, lowest(&segs, top.x).unwrap_or(top.y)))
            })
            .collect();
        Outline {
            names,
            segs,
            darts,
            folds,
        }
    }

    /// The edge `piece.edge` on the outline of this view (or the drafted one, for a piece that
    /// this view does not draw).
    fn edge(&self, name: &str) -> Option<Edge> {
        let (key, edge) = name.split_once('.')?;
        let index = self.drafted_index(key)?;
        let piece = &self.input.drafted.pieces[index];
        let def = self.piece_def(piece)?;
        let edge = def.edges.iter().find(|e| e.name == edge)?;
        let (from, to) = (&def.outline[edge.from].point, &def.outline[edge.to].point);
        let drafted;
        let outline = match self.placed.get(&index) {
            Some(outline) => outline,
            None => {
                drafted = self.outline(index, &BTreeMap::new(), pt(0.0, 0.0));
                &drafted
            }
        };
        Some(if piece.mirror {
            Edge {
                segs: reverse(&outline.walk(to, from)?),
                ordered: false,
            }
        } else {
            Edge {
                segs: outline.walk(from, to)?,
                ordered: true,
            }
        })
    }

    fn first_edge(&self, names: &Names) -> Option<Edge> {
        names.all().iter().find_map(|n| self.edge(n))
    }

    fn shape(
        &mut self,
        d: String,
        fill: Option<&'static str>,
        stroke: Option<&'static str>,
        dash: bool,
    ) {
        self.shapes.push(FlatShape {
            d,
            fill,
            stroke,
            dash,
        });
    }

    fn seen(&mut self, segments: &[Seg]) {
        self.points.extend(flatten(segments));
    }

    /// A line of segments.
    fn path(&mut self, segments: &[Seg], stroke: &'static str, dash: bool) {
        if segments.is_empty() {
            return;
        }
        self.seen(segments);
        self.shape(svg(segments, false), None, Some(stroke), dash);
    }

    fn polyline(&mut self, points: &[Point], stroke: &'static str, dash: bool) {
        if points.len() < 2 {
            return;
        }
        self.points.extend_from_slice(points);
        self.shape(svg_line(points, false), None, Some(stroke), dash);
    }

    fn fill(&mut self, segments: &[Seg], fill: &'static str) {
        self.seen(segments);
        self.shape(svg(segments, true), Some(fill), None, false);
    }

    fn draw(&mut self) -> Result<(), String> {
        let elements: Vec<Element> = self.elements().into_iter().cloned().collect();
        // The pieces first: a band or a sleeve is drawn on the edges as the view places them.
        let mut pieces = Vec::new();
        for element in &elements {
            if let Element::Piece {
                piece,
                moves,
                turned,
                at,
            } = element
            {
                let Some(index) = piece.all().iter().find_map(|k| self.drafted_index(k)) else {
                    continue;
                };
                let folds = &self.input.drafted.pieces[index].line_folds;
                let turned = (folds.iter().any(|&f| f != 0.0)).then_some(turned);
                let moves = moves
                    .iter()
                    .chain(turned.into_iter().flatten())
                    .map(|(name, to)| Ok((name.clone(), self.at(to)?)))
                    .collect::<Result<BTreeMap<_, _>, String>>()?;
                let shift = match at {
                    Some(at) => self.at(at)?,
                    None => pt(0.0, 0.0),
                };
                let outline = self.outline(index, &moves, shift);
                self.placed.insert(index, outline);
                pieces.push((index, moves, shift));
            }
        }
        let thin = self.internal_lines(&elements);
        for element in &elements {
            match element {
                Element::Piece { piece, .. } => {
                    let Some(index) = piece.all().iter().find_map(|k| self.drafted_index(k)) else {
                        continue;
                    };
                    let (_, moves, shift) = pieces
                        .iter()
                        .find(|p| p.0 == index)
                        .expect("placed above")
                        .clone();
                    self.piece(index, &moves, shift, &thin);
                }
                Element::Inside { from, to } => {
                    let sewn = elements.iter().any(|e| match e {
                        Element::Band { edge, .. } | Element::Ruffle { edge, .. } => {
                            edge.all().iter().any(|n| from.all().contains(n))
                        }
                        Element::Line { path, .. } => path.iter().any(|item| {
                            matches!(item, PathItem::Edge { edge, .. }
                                if edge.all().iter().any(|n| from.all().contains(n)))
                        }),
                        _ => false,
                    });
                    self.inside(from, to, sewn);
                }
                Element::Band {
                    edge,
                    width,
                    toward,
                    round,
                    extend,
                } => {
                    let width = self.number(width)?;
                    let round = round.as_ref().map(|r| self.number(r)).transpose()?;
                    let extend = extend.as_ref().map(|r| self.number(r)).transpose()?;
                    self.band(
                        edge,
                        width,
                        *toward,
                        round.unwrap_or(0.0),
                        extend.unwrap_or(0.0),
                    );
                }
                Element::Sleeve {
                    piece,
                    armhole,
                    cuff,
                    turn,
                    puff,
                    ruffle,
                    under,
                } => {
                    let turn = turn.as_ref().map(|t| self.number(t)).transpose()?;
                    let puff = puff.as_ref().map(|p| self.number(p)).transpose()?;
                    self.sleeve(
                        piece,
                        armhole,
                        [cuff.as_deref(), ruffle.as_deref(), under.as_deref()],
                        turn,
                        puff,
                    );
                }
                Element::Ruffle {
                    edge,
                    piece,
                    toward,
                    flare,
                } => {
                    let flare = flare.as_ref().map(|f| self.number(f)).transpose()?;
                    self.ruffle(edge, piece, *toward, flare.unwrap_or(0.0));
                }
                Element::Slit { edge } => self.slit(edge),
                Element::Pocket { piece, mirror } => self.pocket(piece, *mirror),
                Element::Mouth { edge, from, to } => {
                    let (from, to) = (self.number(from)?, self.number(to)?);
                    self.mouth(edge, from, to);
                }
                Element::Gather {
                    edge,
                    offset: by,
                    depth,
                    ticks,
                } => {
                    let by = by.as_ref().map(|o| self.number(o)).transpose()?;
                    let depth = self.number(depth)?;
                    self.gather(edge, by.unwrap_or(0.0), depth, *ticks);
                }
                Element::Line {
                    path,
                    weight,
                    dash,
                    mirror,
                    fill,
                    inside,
                    behind: _,
                    with,
                } => {
                    let there = with
                        .as_ref()
                        .is_none_or(|key| self.drafted_index(key).is_some());
                    if there {
                        let fill = match (*inside, *fill) {
                            (true, _) => Some("inside"),
                            (false, true) => Some("paper"),
                            (false, false) => None,
                        };
                        self.free(path, *weight, *dash, *mirror, fill)?;
                    }
                }
                Element::Button { at, trim, mirror } => {
                    let at = self.at(at)?;
                    let spec = self
                        .input
                        .trims
                        .iter()
                        .find(|t| t.key.as_deref() == Some(trim));
                    if let Some(TrimSpec::Buttons { size, .. }) = spec.map(|t| t.spec) {
                        self.button(at, size / 10.0);
                        if *mirror {
                            self.button(flip(at), size / 10.0);
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// The points (drafted piece, point name) whose outline segment is a line inside the
    /// drawing: a seam of which both sides are drawn here, or an edge that a band or a sleeve
    /// is sewn to.
    fn internal_lines(&self, elements: &[Element]) -> BTreeSet<(usize, String)> {
        let pieces = &self.input.drafted.pieces;
        let drawn: BTreeSet<&str> = self
            .placed
            .keys()
            .map(|&i| pieces[i].piece.as_str())
            .collect();
        let mut out = BTreeSet::new();
        for seam in &self.input.drafted.seams {
            let sides = [seam.a, seam.b];
            if !sides
                .iter()
                .all(|s| s.line.is_none() && drawn.contains(pieces[s.piece].piece.as_str()))
            {
                continue;
            }
            for side in sides {
                let n = pieces[side.piece].points.len();
                let mut i = side.from;
                loop {
                    out.insert((side.piece, pieces[side.piece].points[i].0.clone()));
                    i = (i + 1) % n;
                    if i == side.to {
                        break;
                    }
                }
            }
        }
        let mut edges: Vec<&String> = Vec::new();
        for element in elements {
            match element {
                Element::Band { edge, .. } | Element::Ruffle { edge, .. } => {
                    edges.extend(edge.all());
                }
                Element::Sleeve { armhole, .. } => edges.extend(armhole.iter().flatten()),
                Element::Line { path, .. } => {
                    for item in path {
                        if let PathItem::Edge { edge, .. } = item {
                            edges.extend(edge.all());
                        }
                    }
                }
                _ => {}
            }
        }
        for name in edges {
            let Some((key, edge)) = name.split_once('.') else {
                continue;
            };
            // The piece of the key, and its mirror twin.
            let Some(first) = self.drafted_index(key) else {
                continue;
            };
            for (index, piece) in pieces.iter().enumerate() {
                if index != first && piece.piece != key {
                    continue;
                }
                let Some(def) = self.piece_def(piece) else {
                    continue;
                };
                let Some(edge) = def.edges.iter().find(|e| e.name == edge) else {
                    continue;
                };
                let (mut a, mut b) = (
                    def.outline[edge.from].point.clone(),
                    def.outline[edge.to].point.clone(),
                );
                if piece.mirror {
                    std::mem::swap(&mut a, &mut b);
                }
                let n = piece.points.len();
                let index_of = |name: &str| piece.points.iter().position(|p| p.0 == name);
                if let (Some(from), Some(to)) = (index_of(&a), index_of(&b)) {
                    let mut i = from;
                    while i != to {
                        out.insert((index, piece.points[i].0.clone()));
                        i = (i + 1) % n;
                    }
                }
            }
        }
        out
    }

    /// True if the piece has an edge on the center line, so the view draws it with its mirror
    /// image.
    fn unfolds(outline: &Outline) -> bool {
        outline.segs.iter().any(on_center)
    }

    fn piece(
        &mut self,
        index: usize,
        moves: &BTreeMap<String, Point>,
        shift: Point,
        thin: &BTreeSet<(usize, String)>,
    ) {
        let outline = self.placed[&index].clone();
        let n = outline.segs.len();
        let unfold = Self::unfolds(&outline);
        // The segments from the center line round to the center line.
        let start = (0..n)
            .find(|&i| on_center(&outline.segs[(i + n - 1) % n]) && !on_center(&outline.segs[i]))
            .unwrap_or(0);
        let order: Vec<usize> = (0..n)
            .map(|k| (start + k) % n)
            .filter(|&i| !on_center(&outline.segs[i]))
            .collect();
        let half: Vec<Seg> = order.iter().map(|&i| outline.segs[i]).collect();
        let mut whole = half.clone();
        if unfold {
            whole.extend(reverse(&mirrored(&half)));
        }
        self.fill(&whole, "paper");
        // The lines, in runs of one weight.
        let weight = |i: usize| {
            if thin.contains(&(index, outline.names[i].clone())) {
                "detail"
            } else {
                "outline"
            }
        };
        let mut runs: Vec<(&'static str, Vec<Seg>)> = Vec::new();
        for &i in &order {
            match runs.last_mut() {
                Some((w, run)) if *w == weight(i) => run.push(outline.segs[i]),
                _ => runs.push((weight(i), vec![outline.segs[i]])),
            }
        }
        for (w, run) in &runs {
            self.path(run, w, false);
            if unfold {
                self.path(&mirrored(run), w, false);
            }
        }
        // A center seam (not a fold): a thin line.
        let piece = &self.input.drafted.pieces[index];
        if unfold && piece.fold.is_none() {
            let seam: Vec<Seg> = outline
                .segs
                .iter()
                .filter(|s| on_center(s))
                .copied()
                .collect();
            self.path(&seam, "detail", false);
        }
        // Darts: one line each, from the apex to the middle of the opening.
        for &(apex, mouth) in &outline.darts {
            let end = nearest(&outline.segs, mouth);
            let line = [Seg::line(apex, end)];
            self.path(&line, "detail", false);
            if unfold {
                self.path(&mirrored(&line), "detail", false);
            }
        }
        for &(top, bottom) in &outline.folds {
            let line = [Seg::line(top, bottom)];
            self.path(&line, "detail", false);
            if unfold {
                self.path(&mirrored(&line), "detail", false);
            }
        }
        self.hem(index, &outline, unfold);
        self.trims(index, moves, shift, unfold);
        self.logos(index, &whole);
    }

    /// The stitching of a turned hem: a dashed line, where no topstitch of the design draws one.
    fn hem(&mut self, index: usize, outline: &Outline, unfold: bool) {
        let piece = &self.input.drafted.pieces[index];
        let Some(def) = self.piece_def(piece) else {
            return;
        };
        let Some(edge) = def.edges.iter().find(|e| e.name == "hem") else {
            return;
        };
        let (mut a, mut b) = (&def.outline[edge.from].point, &def.outline[edge.to].point);
        if piece.mirror {
            std::mem::swap(&mut a, &mut b);
        }
        let (Some(segs), Some(first)) = (
            outline.walk(a, b),
            piece.points.iter().position(|p| &p.0 == a),
        ) else {
            return;
        };
        let allowance = piece
            .segment_allowances
            .iter()
            .find(|&&(s, _)| s == first)
            .map_or(piece.allowance, |&(_, w)| w);
        if allowance <= piece.allowance + 1e-6 {
            return;
        }
        let on_hem = |t: &&FlatTrim| {
            matches!(t.spec, TrimSpec::Topstitch { .. })
                && t.places.iter().any(|p| p.piece == index && p.from == first)
        };
        if self.input.trims.iter().find(on_hem).is_some() {
            return;
        }
        // As far from the edge as the template's own topstitch of this hem.
        let declared = self.input.drafted.trims.iter().find_map(|t| match t.spec {
            TrimSpec::Topstitch { offset, .. } if t.places.iter().any(|p| p.piece == index) => {
                Some(offset / 10.0)
            }
            _ => None,
        });
        let by = declared.unwrap_or(allowance / 10.0 - HEM_STITCH_IN);
        let line = offset(&flatten(&segs), by);
        self.polyline(&line, "detail", true);
        if unfold {
            let other: Vec<Point> = line.iter().map(|&p| flip(p)).collect();
            self.polyline(&other, "detail", true);
        }
    }

    /// The trims of the design on this piece, and on its mirror twin if the view does not draw
    /// the twin itself.
    fn trims(&mut self, index: usize, moves: &BTreeMap<String, Point>, shift: Point, unfold: bool) {
        let pieces = &self.input.drafted.pieces;
        let trims = self.input.trims.clone();
        for trim in &trims {
            for place in &trim.places {
                let other = &pieces[place.piece];
                let own = place.piece == index;
                let twin = unfold
                    && !own
                    && other.piece == pieces[index].piece
                    && !self.placed.contains_key(&place.piece);
                if !own && !twin {
                    continue;
                }
                let drafted;
                let outline = if own {
                    &self.placed[&index]
                } else {
                    drafted = self.outline(place.piece, moves, shift);
                    &drafted
                };
                let n = other.points.len();
                let (from, to) = (
                    &other.points[place.from % n].0,
                    &other.points[place.to % n].0,
                );
                let Some(segs) = outline.walk(from, to) else {
                    continue;
                };
                self.trim(trim, &segs, place.mirrored);
            }
        }
    }

    /// One place of a trim on segments of an outline (in outline order).
    fn trim(&mut self, trim: &FlatTrim, segs: &[Seg], mirror: bool) {
        let mut points = flatten(segs);
        if points.len() < 2 {
            return;
        }
        // Into the piece: on the right of the direction of travel.
        let mut inward = super::geom::normals(&points);
        // From its top (`trim::edge_line`).
        let (a, b) = (points[0], points[points.len() - 1]);
        let level = (a.y - b.y).abs() <= 0.2 * (a.x - b.x).abs();
        if if level { b.x < a.x } else { b.y < a.y } {
            points.reverse();
            inward.reverse();
        }
        let line = trim_line(&points, &inward);
        let side = |p: Point| {
            let p = pt(p.x / 10.0, p.y / 10.0);
            if mirror { flip(p) } else { p }
        };
        // A line along the center line is one line, not two.
        let center = points.iter().all(|p| p.x.abs() < ON_CENTER);
        match trim.spec {
            TrimSpec::Topstitch { offset: from, rows } => {
                for row in 0..rows {
                    let at = line.offset(from + f64::from(row) * STITCH_ROW_GAP);
                    let points: Vec<Point> = at.points.iter().map(|&p| side(p)).collect();
                    self.polyline(&points, "detail", true);
                }
            }
            TrimSpec::Buttons {
                size,
                row,
                first,
                last,
                offset: from,
            } => {
                if center && mirror {
                    return;
                }
                let at = line.offset(from);
                let scale = at.length() / line.length().max(f64::EPSILON);
                for s in line.buttons(row, first, last) {
                    let (p, ..) = at.sample(s * scale);
                    self.button(side(p), size / 10.0);
                }
            }
            TrimSpec::Zip { length, invisible } => {
                if center && mirror {
                    return;
                }
                let end = length.min(line.length());
                let steps = 40;
                let along: Vec<(Point, Point, Point)> = (0..=steps)
                    .map(|k| line.sample(end * f64::from(k) / f64::from(steps)))
                    .collect();
                let beside = |by: f64| -> Vec<Point> {
                    along
                        .iter()
                        .map(|&(p, _, n)| side(add(p, scale(n, by))))
                        .collect()
                };
                if !invisible {
                    for by in [-5.0, 5.0] {
                        let points = beside(by);
                        self.polyline(&points, "detail", false);
                    }
                    for k in (1..steps).step_by(2) {
                        let (p, _, n) = along[k as usize];
                        let tooth = [side(add(p, scale(n, -5.0))), side(add(p, scale(n, 5.0)))];
                        self.polyline(&tooth, "detail", false);
                    }
                }
                // The pull at the top and the stop at the end.
                let (top, down, n) = along[0];
                let pull = [
                    add(top, scale(n, -4.0)),
                    add(top, scale(n, 4.0)),
                    add(top, scale(down, 22.0)),
                    add(top, scale(n, -4.0)),
                ]
                .map(side);
                self.polyline(&pull, "outline", false);
                let (bottom, _, n) = along[steps as usize];
                let stop = [
                    side(add(bottom, scale(n, -7.0))),
                    side(add(bottom, scale(n, 7.0))),
                ];
                self.polyline(&stop, "outline", false);
            }
        }
    }

    fn button(&mut self, at: Point, diameter: f64) {
        let r = diameter / 2.0;
        self.points.push(add(at, pt(r, r)));
        self.points.push(sub(at, pt(r, r)));
        self.shape(circle(at, r), Some("paper"), Some("detail"), false);
        for hole in [-r / 3.0, r / 3.0] {
            self.shape(
                circle(add(at, pt(hole, 0.0)), r / 7.0),
                None,
                Some("detail"),
                false,
            );
        }
    }

    /// The logos on a piece: a rectangle where the design has each.
    fn logos(&mut self, index: usize, whole: &[Seg]) {
        let points = flatten(whole);
        let (mut x0, mut x1, mut y0) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY);
        for p in &points {
            (x0, x1, y0) = (x0.min(p.x), x1.max(p.x), y0.min(p.y));
        }
        let logos = self.input.logos.clone();
        for logo in logos.iter().filter(|l| l.piece == index) {
            let middle = pt((x0 + x1) / 2.0 + logo.x / 10.0, y0 + logo.y / 10.0);
            let (sin, cos) = logo.angle.to_radians().sin_cos();
            let corner = |dx: f64, dy: f64| {
                let (dx, dy) = (dx * logo.width / 20.0, dy * logo.height / 20.0);
                add(middle, pt(dx * cos - dy * sin, dx * sin + dy * cos))
            };
            let square = [
                corner(-1.0, -1.0),
                corner(1.0, -1.0),
                corner(1.0, 1.0),
                corner(-1.0, 1.0),
                corner(-1.0, -1.0),
            ];
            self.polyline(&square, "detail", false);
            self.polyline(&[square[0], square[2]], "detail", false);
            self.polyline(&[square[1], square[3]], "detail", false);
        }
    }

    /// What shows of the inside of the garment through its neck.
    fn inside(&mut self, from: &Names, to: &Names, sewn: bool) {
        let (Some(from), Some(to)) = (self.first_edge(from), self.first_edge(to)) else {
            return;
        };
        let from = from_center(&from.segs);
        let to = from_center(&to.segs);
        let mut around = reverse(&mirrored(&from));
        around.extend(from.iter().copied());
        let end = from.last().map_or(pt(0.0, 0.0), |s| s.b);
        let back = reverse(&to);
        let start = back.first().map_or(end, |s| s.a);
        if end.distance(start) > 1e-3 {
            around.push(Seg::line(end, start));
        }
        around.extend(back);
        around.extend(mirrored(&to));
        self.fill(&around, "inside");
        // The back neck seen from inside: a seam line if a band or a collar is sewn to it.
        let stroke = if sewn { "detail" } else { "outline" };
        self.path(&from, stroke, false);
        self.path(&mirrored(&from), stroke, false);
    }

    /// A strip along an edge, on both sides of the center line.
    fn band(&mut self, edge: &Names, width: f64, toward: Toward, round: f64, extend: f64) {
        let Some(edge) = self.first_edge(edge) else {
            return;
        };
        if width <= 0.0 {
            return;
        }
        let mut line = flatten(&edge.segs);
        if line.len() < 2 {
            return;
        }
        // From the center out.
        let mut into = if edge.ordered { 1.0 } else { -1.0 };
        if line[0].x.abs() > line[line.len() - 1].x.abs() {
            line.reverse();
            into = -into;
        }
        let distance = into * if toward == Toward::In { width } else { -width };
        let mut far = offset(&line, distance);
        let axis = -extend;
        start_at_x(&mut line, axis);
        start_at_x(&mut far, axis);
        // The round corner at the center end of the far line.
        let mut corner: Option<Seg> = None;
        let r = round.min(width);
        if r > 0.0 {
            let (top, edge_end) = (far[0], line[0]);
            let mut walked = 0.0;
            let mut cut = 1;
            while cut + 1 < far.len() && walked + far[cut - 1].distance(far[cut]) < r {
                walked += far[cut - 1].distance(far[cut]);
                cut += 1;
            }
            let (a, b) = (far[cut - 1], far[cut]);
            let span = a.distance(b);
            let on_far = lerp(a, b, ((r - walked) / span.max(1e-9)).clamp(0.0, 1.0));
            let down = add(top, scale(unit(sub(edge_end, top)), r));
            far.drain(..cut);
            far.insert(0, on_far);
            corner = Some(Seg {
                a: down,
                b: on_far,
                handles: Some((lerp(down, top, 0.55), lerp(on_far, top, 0.55))),
            });
        }
        let segments = |points: &[Point]| -> Vec<Seg> {
            points.windows(2).map(|w| Seg::line(w[0], w[1])).collect()
        };
        let inner = segments(&line);
        let outer = segments(&far);
        let end_line = match &corner {
            Some(c) => Seg::line(line[0], c.a),
            None => Seg::line(line[0], far[0]),
        };
        let side = Seg::line(line[line.len() - 1], far[far.len() - 1]);
        let mut outline = inner.clone();
        outline.push(side);
        outline.extend(reverse(&outer));
        if let Some(c) = corner {
            outline.push(c.reversed());
        }
        outline.push(end_line.reversed());
        // The mirrored half first: an overlap of the drawn half lies on it.
        for flipped in [true, false] {
            let half = |s: &[Seg]| if flipped { mirrored(s) } else { s.to_vec() };
            self.fill(&half(&outline), "paper");
            self.path(&half(&inner), "detail", false);
            let mut far_line: Vec<Seg> = corner.into_iter().collect();
            far_line.extend(outer.iter().copied());
            far_line.push(side.reversed());
            self.path(&half(&far_line), "outline", false);
            if extend > 0.0 || r > 0.0 {
                self.path(&half(&[end_line]), "detail", false);
            }
        }
    }

    /// `other`: the sleeve's cut cuff, ruffle and under piece (of a two-piece sleeve).
    fn sleeve(
        &mut self,
        key: &str,
        armhole: &[Vec<String>],
        [cuff, ruffle, two_piece]: [Option<&str>; 3],
        turn: Option<f64>,
        puff: Option<f64>,
    ) {
        let Some(chain) = armhole.iter().find_map(|chain| {
            chain
                .iter()
                .map(|name| self.edge(name))
                .collect::<Option<Vec<_>>>()
        }) else {
            return;
        };
        let mut hole: Vec<Seg> = chain.into_iter().flat_map(|e| e.segs).collect();
        if hole.is_empty() {
            return;
        }
        if hole.iter().map(|s| s.a.x).sum::<f64>() < 0.0 {
            hole = mirrored(&hole);
        }
        let (s, u) = (hole[0].a, hole[hole.len() - 1].b);
        let Some(index) = self.drafted_index(key) else {
            return;
        };
        // The pattern's lengths.
        let drafted = |edge: &str| self.pattern_edge(index, edge);
        let (Some(cap), Some(hem)) = (drafted("capBack"), drafted("hem")) else {
            return;
        };
        let top = cap.first().map_or(pt(0.0, 0.0), |s| s.a);
        let hem_back = hem.first().map_or(pt(0.0, 0.0), |s| s.a);
        // A turned hem (v2 ticket 25): the pattern is longer than the sleeve by the turn.
        let turned = turn.unwrap_or(0.0);
        let length = hem_back.y - top.y - turned;
        let mut hem_length: f64 = hem.iter().map(Seg::length).sum();
        // The width at the underarm, half, and the length of the seam there.
        let (upper_half, under) = match two_piece {
            None => {
                let Some(under) = drafted("underarmBack") else {
                    return;
                };
                let underarm = cap.last().map_or(pt(0.0, 0.0), |s| s.b);
                let under: f64 = under.iter().map(Seg::length).sum::<f64>() - turned;
                (underarm.x.abs(), under)
            }
            // Two pieces (v2 ticket 35): the sleeve's widths are the sum of both.
            Some(key) => {
                let Some(other) = self.drafted_index(key) else {
                    return;
                };
                let edge = |name: &str| self.pattern_edge(other, name);
                let (Some(back), Some(front), Some(under_hem)) =
                    (edge("capBack"), edge("capFront"), edge("hem"))
                else {
                    return;
                };
                let (Some(top_front), Some(from), Some(under_arm), Some(to)) =
                    (drafted("capFront"), back.first(), back.last(), front.last())
                else {
                    return;
                };
                let (Some(seam_back), Some(seam_front)) = (cap.last(), top_front.first()) else {
                    return;
                };
                hem_length += under_hem.iter().map(Seg::length).sum::<f64>();
                let round = (seam_back.b.x - seam_front.a.x).abs() + (to.b.x - from.a.x).abs();
                (round / 2.0, length - (under_arm.b.y - top.y))
            }
        };
        let opening = hem_length / 2.0;
        let cuff = cuff.and_then(|cuff| {
            let index = self.drafted_index(cuff)?;
            let join: f64 = self
                .pattern_edge(index, "join")?
                .iter()
                .map(Seg::length)
                .sum();
            let height: f64 = self
                .pattern_edge(index, "end")?
                .iter()
                .map(Seg::length)
                .sum();
            Some((index, height, join / 2.0, join))
        });
        let ruffle = ruffle.and_then(|key| {
            let index = self.drafted_index(key)?;
            let height: f64 = self
                .pattern_edge(index, "end")?
                .iter()
                .map(Seg::length)
                .sum();
            Some((index, height))
        });
        // The angle from the vertical at which the underarm seam has its length.
        let place = |degrees: f64| {
            let (sin, cos) = degrees.to_radians().sin_cos();
            let dir = pt(sin, cos);
            let normal = pt(-cos, sin);
            let a = add(s, scale(dir, length));
            let b = add(a, scale(normal, opening));
            (dir, normal, a, b)
        };
        let mut best = (f64::INFINITY, SLEEVE_ANGLES.0);
        let mut degrees = SLEEVE_ANGLES.0;
        while degrees <= SLEEVE_ANGLES.1 + 1e-9 {
            let off = (place(degrees).3.distance(u) - under).abs();
            if off < best.0 - 1e-9 {
                best = (off, degrees);
            }
            degrees += 0.25;
        }
        let (dir, normal, a, _) = place(best.1);
        // At a cuff the sleeve is as wide as the cuff: the rest is in pleats.
        let width = cuff.map_or(opening, |c| c.2);
        let end = add(a, scale(normal, width));
        let puff = puff.unwrap_or(0.0);
        let upper = match puff > 0.0 {
            true => Seg {
                a: s,
                b: a,
                handles: Some((
                    add(lerp(s, a, 0.15), scale(normal, -(1.2 + puff * 0.45))),
                    add(lerp(s, a, 0.75), scale(normal, -puff * 0.45)),
                )),
            },
            false => Seg::line(s, a),
        };
        let outer = [upper, Seg::line(a, end), Seg::line(end, u)];
        for flipped in [false, true] {
            let side = |s: &[Seg]| if flipped { mirrored(s) } else { s.to_vec() };
            let mut area = outer.to_vec();
            area.extend(reverse(&hole));
            self.fill(&side(&area), "paper");
            match ruffle {
                // The end of the sleeve is a seam: the ruffle is under it.
                Some(_) => {
                    self.path(&side(&outer[..1]), "outline", false);
                    self.path(&side(&outer[2..]), "outline", false);
                }
                None => self.path(&side(&outer), "outline", false),
            }
            // The back seam of a two-piece sleeve shows from behind.
            if two_piece.is_some() && self.name == ViewName::Back {
                let from = along(&flatten(&hole), 0.66);
                let seam = [Seg::line(from, lerp(a, end, 0.62))];
                self.path(&side(&seam), "detail", false);
            }
            if let Some((index, height)) = ruffle {
                let flare = scale(normal, height * 0.3);
                let down = scale(dir, height);
                let far = [sub(add(a, down), flare), add(add(end, down), flare)];
                self.frill(&[a, end], &far, index, flipped, true);
            }
            if let Some((_, height, width, _)) = cuff {
                let c = add(a, scale(dir, height));
                let d = add(c, scale(normal, width));
                let ring = [
                    Seg::line(a, c),
                    Seg::line(c, d),
                    Seg::line(d, end),
                    Seg::line(end, a),
                ];
                self.fill(&side(&ring), "paper");
                self.path(&side(&ring[..3]), "outline", false);
                self.path(&side(&ring[3..]), "detail", false);
                for at in [0.55, 0.75] {
                    let from = add(a, scale(normal, width * at));
                    let pleat = [Seg::line(from, sub(from, scale(dir, 4.0)))];
                    self.path(&side(&pleat), "detail", false);
                }
            }
            if let Some(height) = turn {
                // The end turned up over the sleeve, a little wider than it.
                let out = scale(normal, TURN_WIDER);
                let back = scale(dir, -height);
                let ring = [
                    Seg::line(sub(a, out), sub(add(a, back), out)),
                    Seg::line(sub(add(a, back), out), add(add(end, back), out)),
                    Seg::line(add(add(end, back), out), add(end, out)),
                    Seg::line(add(end, out), sub(a, out)),
                ];
                self.fill(&side(&ring), "paper");
                self.path(&side(&ring), "outline", false);
            }
            if puff > 0.0 {
                // Gathers along the armhole and above the hem.
                let ring = flatten(&hole);
                for k in 1..10 {
                    let p = along(&ring, f64::from(k) * 0.085);
                    let tick = [Seg::line(p, add(p, scale(dir, 1.8)))];
                    self.path(&side(&tick), "detail", false);
                }
                for k in 1..7 {
                    let p = lerp(a, end, f64::from(k) / 7.0);
                    let tick = [Seg::line(p, sub(p, scale(dir, 1.8)))];
                    self.path(&side(&tick), "detail", false);
                }
            }
        }
        // The hem stitching and the trims of the sleeve.
        let base = self.input.drafted.pieces[index].allowance;
        let hem_width = self.edge_allowance(index, "hem");
        if let Some(allowance) = hem_width
            && allowance > base + 1e-6
            && cuff.is_none()
            && turn.is_none()
            && ruffle.is_none()
        {
            let rows: Vec<f64> = self
                .input
                .trims
                .iter()
                .find_map(|t| match t.spec {
                    TrimSpec::Topstitch { offset, rows }
                        if t.places.iter().any(|p| p.piece == index) =>
                    {
                        Some(
                            (0..rows)
                                .map(|r| (offset + f64::from(r) * STITCH_ROW_GAP) / 10.0)
                                .collect(),
                        )
                    }
                    _ => None,
                })
                .unwrap_or_else(|| {
                    let declared = self.input.drafted.trims.iter().find_map(|t| match t.spec {
                        TrimSpec::Topstitch { offset, .. }
                            if t.places.iter().any(|p| p.piece == index) =>
                        {
                            Some(offset / 10.0)
                        }
                        _ => None,
                    });
                    vec![declared.unwrap_or(allowance / 10.0 - HEM_STITCH_IN)]
                });
            for by in rows {
                let from = sub(a, scale(dir, by));
                // To the underarm seam.
                let to = meet(from, normal, end, u).unwrap_or(add(from, scale(normal, width)));
                let line = [Seg::line(from, to)];
                self.path(&line, "detail", true);
                self.path(&mirrored(&line), "detail", true);
            }
        }
        if let Some((cuff_piece, height, width, _)) = cuff {
            let button = self.input.trims.iter().find_map(|t| match t.spec {
                TrimSpec::Buttons { size, .. }
                    if t.places.iter().any(|p| p.piece == cuff_piece) =>
                {
                    Some(size / 10.0)
                }
                _ => None,
            });
            if let Some(size) = button {
                let at = add(
                    add(a, scale(dir, height / 2.0)),
                    scale(normal, width.min(1.6)),
                );
                self.button(at, size);
                self.button(flip(at), size);
            }
        }
        self.sleeve = Some(SleeveGeometry {
            s,
            a,
            u,
            dir,
            normal,
            length: length + cuff.map_or(0.0, |c| c.1) + ruffle.map_or(0.0, |r| r.1),
            upper: upper_half,
            opening,
            cuff: cuff.map(|c| (c.1, c.2, c.3)),
            turn,
            ruffle: ruffle.map(|r| r.1),
        });
    }

    /// An edge of a drafted piece as the pattern has it (the darts and all).
    fn pattern_edge(&self, index: usize, edge: &str) -> Option<Vec<Seg>> {
        let piece = &self.input.drafted.pieces[index];
        let def = self.piece_def(piece)?;
        let edge = def.edges.iter().find(|e| e.name == edge)?;
        let (mut a, mut b) = (&def.outline[edge.from].point, &def.outline[edge.to].point);
        if piece.mirror {
            std::mem::swap(&mut a, &mut b);
        }
        let n = piece.points.len();
        let from = piece.points.iter().position(|p| &p.0 == a)?;
        let to = piece.points.iter().position(|p| &p.0 == b)?;
        let takes = takes(piece);
        let mut out = Vec::new();
        let mut i = from;
        while i != to {
            // Without the legs of darts and the cloth of pressed pleats.
            if !piece.darts.iter().any(|&[s, apex, _]| i == s || i == apex)
                && !takes.iter().any(|t| (t.from..t.to).contains(&i))
            {
                let seg = Seg {
                    a: piece.points[i].1,
                    b: piece.points[(i + 1) % n].1,
                    handles: piece.curves[i],
                };
                out.push(seg.map(|p| scale(sub(p, piece.origin), 0.1)));
            }
            i = (i + 1) % n;
        }
        close(&mut out, &takes);
        if piece.mirror {
            out = reverse(&out);
        }
        Some(out)
    }

    /// The seam allowance of an edge, mm.
    fn edge_allowance(&self, index: usize, edge: &str) -> Option<f64> {
        let piece = &self.input.drafted.pieces[index];
        let def = self.piece_def(piece)?;
        let edge = def.edges.iter().find(|e| e.name == edge)?;
        let mut a = &def.outline[edge.from].point;
        if piece.mirror {
            a = &def.outline[edge.to].point;
        }
        let from = piece.points.iter().position(|p| &p.0 == a)?;
        Some(
            piece
                .segment_allowances
                .iter()
                .find(|&&(s, _)| s == from)
                .map_or(piece.allowance, |&(_, w)| w),
        )
    }

    /// The gathers along an edge: short lines into the piece (`ticks`), or the zigzag of an
    /// elastic.
    fn gather(&mut self, edge: &Names, by: f64, depth: f64, ticks: bool) {
        let Some(edge) = self.first_edge(edge) else {
            return;
        };
        let into = if edge.ordered { 1.0 } else { -1.0 };
        let line = offset(&flatten(&edge.segs), into * by);
        let length: f64 = line.windows(2).map(|w| w[0].distance(w[1])).sum();
        if ticks {
            let count = (length / 1.3).floor().max(1.0) as u32;
            let below = offset(&line, into * depth);
            for k in 0..count {
                let t = (f64::from(k) + 0.5) / f64::from(count);
                let from = along(&line, t);
                // Long and short in turn.
                let reach = if k % 2 == 0 { 1.0 } else { 0.55 };
                let to = lerp(from, along(&below, t), reach);
                self.polyline(&[from, to], "detail", false);
                self.polyline(&[flip(from), flip(to)], "detail", false);
            }
            return;
        }
        let teeth = (length / 1.6).round().max(2.0) as u32;
        let zigzag: Vec<Point> = (0..=teeth)
            .map(|k| {
                let t = f64::from(k) / f64::from(teeth);
                let here = along(&line, t);
                let next = along(&line, (t + 0.01).min(1.0));
                let before = along(&line, (t - 0.01).max(0.0));
                let d = unit(sub(next, before));
                let side = if k % 2 == 0 { 0.5 } else { -0.5 };
                add(here, scale(pt(-d.y, d.x), side * depth))
            })
            .collect();
        self.polyline(&zigzag, "detail", false);
        let other: Vec<Point> = zigzag.iter().map(|&p| flip(p)).collect();
        self.polyline(&other, "detail", false);
    }

    /// A ruffle from the seam `join` to its free edge `far` (two lines that run the same way):
    /// the cloth, gather ticks at the seam, a wavy free edge with the stitching of its hem, and
    /// its ends (not one on the center line).
    fn frill(&mut self, join: &[Point], far: &[Point], index: usize, flipped: bool, ends: bool) {
        let side = |p: Point| if flipped { flip(p) } else { p };
        let length = |line: &[Point]| -> f64 { line.windows(2).map(|w| w[0].distance(w[1])).sum() };
        let waves = (length(far) / WAVE.0).round().max(1.0);
        let steps = (waves * 12.0) as u32;
        let height = along(join, 0.5).distance(along(far, 0.5));
        let amplitude = WAVE.1.min(height * 0.12);
        // The free edge, and the way from it to the seam at each of its points.
        let mut edge = Vec::new();
        let mut up = Vec::new();
        for k in 0..=steps {
            let t = f64::from(k) / f64::from(steps);
            let p = along(far, t);
            let back = unit(sub(along(join, t), p));
            let wave = (t * waves * std::f64::consts::TAU).sin() * amplitude;
            edge.push(side(sub(p, scale(back, wave))));
            up.push(if flipped { flip(back) } else { back });
        }
        let join: Vec<Point> = join.iter().map(|&p| side(p)).collect();
        let mut area = join.clone();
        area.extend(edge.iter().rev().copied());
        self.points.extend_from_slice(&area);
        self.shape(svg_line(&area, true), Some("paper"), None, false);
        self.polyline(&join, "detail", false);
        self.polyline(&edge, "outline", false);
        let (first, last) = (join[0], join[join.len() - 1]);
        if ends {
            for (a, b) in [(first, edge[0]), (last, edge[edge.len() - 1])] {
                if a.x.abs() >= ON_CENTER || b.x.abs() >= ON_CENTER {
                    self.polyline(&[a, b], "outline", false);
                }
            }
        }
        // Gathers: long and short lines from the seam.
        let count = (length(&join) / 1.3).floor().max(1.0) as u32;
        let reach = (height * 0.45).min(1.8);
        for k in 0..count {
            let t = (f64::from(k) + 0.5) / f64::from(count);
            let from = along(&join, t);
            let at = (t * f64::from(steps)) as usize;
            let towards = unit(sub(edge[at.min(edge.len() - 1)], from));
            let reach = if k % 2 == 0 { reach } else { reach * 0.55 };
            self.polyline(&[from, add(from, scale(towards, reach))], "detail", false);
        }
        let stitch = self.input.trims.iter().find_map(|t| match t.spec {
            TrimSpec::Topstitch { offset, .. } if t.places.iter().any(|p| p.piece == index) => {
                Some(offset / 10.0)
            }
            _ => None,
        });
        if let Some(by) = stitch {
            let line: Vec<Point> = edge
                .iter()
                .zip(&up)
                .map(|(&p, &back)| add(p, scale(back, by)))
                .collect();
            self.polyline(&line, "detail", true);
        }
    }

    /// A ruffle on an edge of the body, on both sides of the center line.
    fn ruffle(&mut self, edge: &Names, key: &str, toward: Toward, flare: f64) {
        let (Some(found), Some(index)) = (self.first_edge(edge), self.drafted_index(key)) else {
            return;
        };
        let Some(end) = self.pattern_edge(index, "end") else {
            return;
        };
        let height: f64 = end.iter().map(Seg::length).sum();
        let mut line = flatten(&found.segs);
        if line.len() < 2 || height <= 0.0 {
            return;
        }
        // From the center out.
        let mut into = if found.ordered { 1.0 } else { -1.0 };
        if line[0].x.abs() > line[line.len() - 1].x.abs() {
            line.reverse();
            into = -into;
        }
        let distance = into
            * if toward == Toward::In {
                height
            } else {
                -height
            };
        let mut far = offset(&line, distance);
        start_at_x(&mut line, 0.0);
        start_at_x(&mut far, 0.0);
        let side_of = |line: &[Point]| line[line.len() - 1];
        let (end, corner) = (side_of(&line), side_of(&far));
        // At a slit the two ruffles are not sewn together: this one stops at the slit's edge.
        let slit = toward == Toward::Out && self.has_slit(edge);
        let narrow = |line: &mut Vec<Point>, by: f64| {
            let widest = side_of(line).x.abs().max(1e-6);
            for p in line {
                p.x *= (widest + by) / widest;
            }
        };
        narrow(&mut line, if slit { -SLIT_GAP } else { 0.0 });
        narrow(&mut far, if slit { -SLIT_GAP - 0.5 } else { flare });
        for flipped in [true, false] {
            if slit {
                let side = |p: Point| if flipped { flip(p) } else { p };
                let gap = [end, corner, side_of(&far), side_of(&line)].map(side);
                self.points.extend_from_slice(&gap);
                self.shape(svg_line(&gap, true), Some("inside"), None, false);
                self.polyline(&gap[..3], "outline", false);
            }
            self.frill(&line, &far, index, flipped, true);
        }
    }

    /// True if the piece of one of these edges has a slit edge.
    fn has_slit(&self, edges: &Names) -> bool {
        edges.all().iter().any(|name| {
            name.split_once('.').is_some_and(|(key, _)| {
                self.drafted_index(key).is_some_and(|index| {
                    self.piece_def(&self.input.drafted.pieces[index])
                        .is_some_and(|def| def.edges.iter().any(|e| e.name == "slit"))
                })
            })
        })
    }

    /// An open slit: the side stands apart at the bottom, with a bar tack at its top.
    fn slit(&mut self, edge: &Names) {
        let Some(edge) = self.first_edge(edge) else {
            return;
        };
        let line = flatten(&edge.segs);
        let (Some(&a), Some(&b)) = (line.first(), line.last()) else {
            return;
        };
        let (top, bottom) = if a.y < b.y { (a, b) } else { (b, a) };
        let inner = pt(bottom.x - SLIT_GAP * bottom.x.signum(), bottom.y);
        let tack = 0.8 * top.x.signum();
        for flipped in [false, true] {
            let side = |p: Point| if flipped { flip(p) } else { p };
            let gap = [top, bottom, inner].map(side);
            self.shape(svg_line(&gap, true), Some("inside"), None, false);
            self.polyline(&[gap[0], gap[1]], "outline", false);
            self.polyline(&[gap[0], gap[2]], "outline", false);
            let bar = [pt(top.x - tack, top.y), pt(top.x + tack * 0.25, top.y)].map(side);
            self.polyline(&bar, "outline", false);
        }
    }

    /// The internal lines of a drafted piece where this view has it (cm).
    fn marked(&self, index: usize) -> Vec<Vec<Point>> {
        let piece = &self.input.drafted.pieces[index];
        // How far the view moved the piece from where the pattern has it: what most of its
        // points say, for `move` puts some of them elsewhere (v2 ticket 35).
        let shifts: Vec<Point> = self
            .placed
            .get(&index)
            .map(|outline| {
                piece
                    .points
                    .iter()
                    .filter_map(|(name, at)| {
                        let here = outline.point(name)?;
                        Some(sub(here, scale(sub(*at, piece.origin), 0.1)))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let shared = |a: &Point| shifts.iter().filter(|b| a.distance(**b) < 1.0e-6).count();
        let shift = shifts
            .iter()
            .max_by_key(|a| shared(a))
            .copied()
            .unwrap_or(pt(0.0, 0.0));
        piece
            .lines
            .iter()
            .map(|line| {
                line.iter()
                    .map(|&p| add(scale(sub(p, piece.origin), 0.1), shift))
                    .collect()
            })
            .collect()
    }

    /// A pocket where the piece's internal lines mark it: the first line is its outline, the
    /// others its stitching.
    fn pocket(&mut self, piece: &Names, mirror: bool) {
        let Some(index) = piece.all().iter().find_map(|k| self.drafted_index(k)) else {
            return;
        };
        let mut lines = self.marked(index);
        // A sewn-on pocket (v2 ticket 26) marks its outline only, from the top at one side round
        // to the top at the other: the stitching of its hem is 2 cm below the top.
        if let [outline] = &lines[..]
            && let [a, b, .., d, e] = outline[..]
        {
            let down = |from: Point, to: Point| {
                let length = from.distance(to).max(1.0e-9);
                add(from, scale(sub(to, from), 2.0 / length))
            };
            lines.push(vec![down(a, b), down(e, d)]);
        }
        for flipped in [false, true] {
            if flipped && !mirror {
                break;
            }
            for (i, line) in lines.iter().enumerate() {
                let side = |&p: &Point| if flipped { flip(p) } else { p };
                let mut points: Vec<Point> = line.iter().map(side).collect();
                if i == 0 {
                    points.extend(points.first().copied());
                    self.shape(svg_line(&points, true), Some("paper"), None, false);
                    self.polyline(&points, "outline", false);
                } else {
                    self.polyline(&points, "detail", true);
                }
            }
        }
    }

    /// The mouth of an in-seam pocket on the side `edge` as this view draws it, from and to
    /// these lengths below its top: stitched 1 cm in, with a bar tack at each end.
    fn mouth(&mut self, edge: &Names, from: f64, to: f64) {
        let Some(found) = self.first_edge(edge) else {
            return;
        };
        let mut line = flatten(&found.segs);
        let total: f64 = line.windows(2).map(|w| w[0].distance(w[1])).sum();
        if total <= 0.0 {
            return;
        }
        if line[0].y > line[line.len() - 1].y {
            line.reverse();
        }
        let part: Vec<Point> = (0..=16)
            .map(|k| along(&line, (from + (to - from) * f64::from(k) / 16.0) / total))
            .collect();
        let inward = |p: Point| pt(p.x - p.x.signum(), p.y);
        let stitch: Vec<Point> = part.iter().copied().map(inward).collect();
        let (top, bottom) = (part[0], part[part.len() - 1]);
        for flipped in [false, true] {
            let side = |p: Point| if flipped { flip(p) } else { p };
            let points: Vec<Point> = stitch.iter().copied().map(side).collect();
            self.polyline(&points, "detail", true);
            for end in [top, bottom] {
                self.polyline(&[side(end), side(inward(end))], "outline", false);
            }
        }
        self.mouth = Some(MouthGeometry {
            waist: line[0],
            top,
            bottom,
            length: to - from,
            below: from,
        });
    }

    fn free(
        &mut self,
        path: &[PathItem],
        weight: Weight,
        dash: bool,
        mirror: bool,
        fill: Option<&'static str>,
    ) -> Result<(), String> {
        let mut segs: Vec<Seg> = Vec::new();
        let mut at: Option<Point> = None;
        for item in path {
            match item {
                PathItem::Line(to) => {
                    let to = self.at(to)?;
                    if let Some(from) = at {
                        segs.push(Seg::line(from, to));
                    }
                    at = Some(to);
                }
                PathItem::Curve { c } => {
                    let (c1, c2, to) = (self.at(&c[0])?, self.at(&c[1])?, self.at(&c[2])?);
                    let from = at.ok_or("a flat path starts with a place")?;
                    segs.push(Seg {
                        a: from,
                        b: to,
                        handles: Some((c1, c2)),
                    });
                    at = Some(to);
                }
                PathItem::Edge {
                    edge,
                    reverse: back,
                } => {
                    let Some(edge) = self.first_edge(edge) else {
                        // The garment has no such edge: nothing of this path.
                        return Ok(());
                    };
                    let mut spliced = from_center(&edge.segs);
                    if *back {
                        spliced = reverse(&spliced);
                    }
                    if let (Some(from), Some(first)) = (at, spliced.first())
                        && from.distance(first.a) > 1e-3
                    {
                        segs.push(Seg::line(from, first.a));
                    }
                    at = spliced.last().map(|s| s.b);
                    segs.extend(spliced);
                }
            }
        }
        let stroke = match weight {
            Weight::Outline => "outline",
            Weight::Detail => "detail",
        };
        let sides = if mirror {
            vec![mirrored(&segs), segs]
        } else {
            vec![segs]
        };
        for side in sides {
            if let Some(fill) = fill {
                self.fill(&side, fill);
            }
            self.path(&side, stroke, dash);
        }
        Ok(())
    }

    /// The point of an anchor (`piece.edge.start`, `piece.edge.end`, `piece:Point`): where a view
    /// draws it, else where the pattern has it.
    fn anchor(&self, anchor: &str, views: &[View]) -> Option<Point> {
        let outline_of = |index: usize| -> Option<Outline> {
            self.placed
                .get(&index)
                .or_else(|| views.iter().find_map(|v| v.placed.get(&index)))
                .cloned()
                .or_else(|| Some(self.outline(index, &BTreeMap::new(), pt(0.0, 0.0))))
        };
        if let Some((key, point)) = anchor.split_once(':') {
            return outline_of(self.drafted_index(key)?)?.point(point);
        }
        let (edge, end) = anchor.rsplit_once('.')?;
        let (key, edge) = edge.split_once('.')?;
        let index = self.drafted_index(key)?;
        let piece = &self.input.drafted.pieces[index];
        let def = self.piece_def(piece)?;
        let edge = def.edges.iter().find(|e| e.name == edge)?;
        let at = match end {
            "start" => edge.from,
            "end" => edge.to,
            _ => return None,
        };
        outline_of(index)?.point(&def.outline[at].point)
    }

    fn first_anchor(&self, names: &Names, views: &[View]) -> Option<Point> {
        names.all().iter().find_map(|n| self.anchor(n, views))
    }

    /// The point of measure, or `None` if the garment does not have what it measures.
    fn measure(&self, measure: &Measure, views: &[View]) -> Result<Option<FlatMeasure>, String> {
        let right = |p: Point| pt(p.x.abs(), p.y);
        let (value, mut a, mut b) = match &measure.kind {
            MeasureKind::Width { at } => {
                let Some(p) = self.first_anchor(at, views).map(right) else {
                    return Ok(None);
                };
                (2.0 * p.x, flip(p), p)
            }
            MeasureKind::Mouth { below } => {
                let Some(mouth) = &self.mouth else {
                    return Ok(None);
                };
                let right = |p: Point| pt(p.x.abs() + 2.5, p.y);
                let (top, bottom) = (right(mouth.top), right(mouth.bottom));
                if *below {
                    let beside = pt(top.x + 2.0, mouth.waist.y);
                    (mouth.below, beside, pt(beside.x, top.y))
                } else {
                    (mouth.length, top, bottom)
                }
            }
            MeasureKind::Value { value } => {
                if measure.line.is_none() {
                    return Err(format!("the measure {} has no line", measure.name));
                }
                (self.number(value)?, pt(0.0, 0.0), pt(0.0, 0.0))
            }
            MeasureKind::Height { from, to, plus } => {
                let (Some(p), Some(q)) =
                    (self.first_anchor(from, views), self.first_anchor(to, views))
                else {
                    return Ok(None);
                };
                let plus = plus.as_ref().map(|v| self.number(v)).transpose()?;
                let plus = plus.unwrap_or(0.0);
                (
                    (q.y - p.y).abs() + plus,
                    right(p),
                    pt(p.x.abs(), q.y + plus),
                )
            }
            MeasureKind::Straight { from, to } => {
                let (Some(p), Some(q)) =
                    (self.first_anchor(from, views), self.first_anchor(to, views))
                else {
                    return Ok(None);
                };
                (p.distance(q), right(p), right(q))
            }
            MeasureKind::Edges { edges, times } => {
                let mut total = 0.0;
                let mut ends: Option<(Point, Point)> = None;
                for names in edges {
                    let found = names.all().iter().find_map(|name| {
                        let (key, edge) = name.split_once('.')?;
                        let index = self.drafted_index(key)?;
                        Some((name, self.pattern_edge(index, edge)?))
                    });
                    let Some((name, segs)) = found else {
                        return Ok(None);
                    };
                    total += segs.iter().map(Seg::length).sum::<f64>();
                    if ends.is_none()
                        && let Some(edge) = self.edge(name)
                        && let (Some(first), Some(last)) = (edge.segs.first(), edge.segs.last())
                    {
                        ends = Some((first.a, last.b));
                    }
                }
                let Some((p, q)) = ends else {
                    return Ok(None);
                };
                let far = if p.x.abs() > q.x.abs() {
                    right(p)
                } else {
                    right(q)
                };
                let times = times.unwrap_or(2.0);
                let near = if times > 1.5 {
                    flip(far)
                } else {
                    pt(0.0, far.y)
                };
                (total * times, near, far)
            }
            MeasureKind::Sleeve { part } => {
                let Some(sleeve) = &self.sleeve else {
                    return Ok(None);
                };
                let out = scale(sleeve.normal, -1.5);
                match part {
                    SleevePart::Length => {
                        let below = sleeve.cuff.map_or(0.0, |c| c.0) + sleeve.ruffle.unwrap_or(0.0);
                        let end = add(sleeve.a, scale(sleeve.dir, below));
                        (sleeve.length, add(sleeve.s, out), add(end, out))
                    }
                    SleevePart::Upper => {
                        let t = (sleeve.u.x - sleeve.s.x) * sleeve.dir.x
                            + (sleeve.u.y - sleeve.s.y) * sleeve.dir.y;
                        let foot = add(sleeve.s, scale(sleeve.dir, t));
                        (sleeve.upper, foot, sleeve.u)
                    }
                    SleevePart::Opening => {
                        if sleeve.cuff.is_some() {
                            return Ok(None);
                        }
                        // Above the seam of a ruffle, not on its gathers.
                        let by = if sleeve.ruffle.is_some() { -1.5 } else { 1.5 };
                        let below = scale(sleeve.dir, by);
                        let inner = add(sleeve.a, scale(sleeve.normal, sleeve.opening));
                        (sleeve.opening, add(sleeve.a, below), add(inner, below))
                    }
                    SleevePart::CuffHeight => {
                        // A turned hem goes up from the end, a cuff down from the sleeve.
                        let up = sleeve.turn.map(|t| (t, -t));
                        let Some((height, down)) = up.or(sleeve.cuff.map(|c| (c.0, c.0))) else {
                            return Ok(None);
                        };
                        let end = add(sleeve.a, scale(sleeve.dir, down));
                        (
                            height,
                            add(sleeve.a, scale(out, 2.2)),
                            add(end, scale(out, 2.2)),
                        )
                    }
                    SleevePart::RuffleHeight => {
                        let Some(height) = sleeve.ruffle else {
                            return Ok(None);
                        };
                        let end = add(sleeve.a, scale(sleeve.dir, height));
                        (
                            height,
                            add(sleeve.a, scale(out, 2.2)),
                            add(end, scale(out, 2.2)),
                        )
                    }
                    SleevePart::CuffLength => {
                        let Some((height, width, length)) = sleeve.cuff else {
                            return Ok(None);
                        };
                        let below = scale(sleeve.dir, height + 1.5);
                        let outer = add(sleeve.a, below);
                        (length, outer, add(outer, scale(sleeve.normal, width)))
                    }
                }
            }
        };
        if let Some([p, q]) = &measure.line {
            (a, b) = (self.at(p)?, self.at(q)?);
        }
        if let Some(shift) = &measure.shift {
            let shift = self.at(shift)?;
            (a, b) = (add(a, shift), add(b, shift));
        }
        if len(sub(b, a)) < 1e-6 {
            return Ok(None);
        }
        Ok(Some(FlatMeasure {
            name: measure.name.clone(),
            view: view_key(self.name),
            line: [a.x, a.y, b.x, b.y],
            label: [0.0, 0.0],
            value,
        }))
    }
}

/// True if the segment is along the center line.
fn on_center(seg: &Seg) -> bool {
    let near = |p: Point| p.x.abs() < ON_CENTER;
    near(seg.a) && near(seg.b) && seg.handles.is_none_or(|(c, d)| near(c) && near(d))
}

/// An edge from its end at the center line.
fn from_center(segs: &[Seg]) -> Vec<Seg> {
    match (segs.first(), segs.last()) {
        (Some(first), Some(last)) if first.a.x.abs() > last.b.x.abs() => reverse(segs),
        _ => segs.to_vec(),
    }
}

/// The lowest place of the outline at `x`: where a pleat's fold ends, on the hem.
fn lowest(segs: &[Seg], x: f64) -> Option<f64> {
    flatten(segs)
        .windows(2)
        .filter(|w| (w[0].x - x) * (w[1].x - x) <= 0.0 && w[0].x != w[1].x)
        .map(|w| w[0].y + (w[1].y - w[0].y) * (x - w[0].x) / (w[1].x - w[0].x))
        .max_by(f64::total_cmp)
}

/// The point of the outline nearest to `p`.
fn nearest(segs: &[Seg], p: Point) -> Point {
    let mut best = (f64::INFINITY, p);
    for seg in segs {
        let points = flatten(std::slice::from_ref(seg));
        for w in points.windows(2) {
            let d = sub(w[1], w[0]);
            let l = d.x * d.x + d.y * d.y;
            let t = if l > 0.0 {
                (((p.x - w[0].x) * d.x + (p.y - w[0].y) * d.y) / l).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let q = lerp(w[0], w[1], t);
            if q.distance(p) < best.0 {
                best = (q.distance(p), q);
            }
        }
    }
    best.1
}

/// Where the line from `from` in direction `d` meets the segment from `a` to `b`.
fn meet(from: Point, d: Point, a: Point, b: Point) -> Option<Point> {
    let e = sub(b, a);
    let cross = d.x * e.y - d.y * e.x;
    if cross.abs() < 1e-9 {
        return None;
    }
    let w = sub(a, from);
    let t = (w.x * e.y - w.y * e.x) / cross;
    let u = (w.x * d.y - w.y * d.x) / cross;
    (0.0..=1.0).contains(&u).then(|| add(from, scale(d, t)))
}

/// A line of the flat as the trims of the engine measure one (mm).
fn trim_line(points: &[Point], inward: &[Point]) -> TrimLine {
    let points: Vec<Point> = points.iter().map(|p| pt(p.x * 10.0, p.y * 10.0)).collect();
    let mut at = vec![0.0];
    for w in points.windows(2) {
        at.push(at.last().copied().unwrap_or(0.0) + w[0].distance(w[1]));
    }
    TrimLine {
        piece: PieceId(0),
        points,
        inward: inward.iter().map(|&n| unit(n)).collect(),
        at,
    }
}
