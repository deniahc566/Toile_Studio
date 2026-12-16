// TEMPORARY debugging helper (removed before commit).
use crate::geometry::Point;

pub(crate) fn svg(path: &str, outline: &[Point], raw: &[Point], ring: &[Point]) {
    let all: Vec<&Point> = outline.iter().chain(raw).chain(ring).collect();
    let minx = all.iter().map(|p| p.x).fold(f64::INFINITY, f64::min) - 5.0;
    let miny = all.iter().map(|p| p.y).fold(f64::INFINITY, f64::min) - 5.0;
    let maxx = all.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max) + 5.0;
    let maxy = all.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max) + 5.0;
    let poly = |pts: &[Point], color: &str, w: f64| {
        let d: Vec<String> = pts.iter().map(|p| format!("{:.4},{:.4}", p.x, p.y)).collect();
        format!("<polygon points=\"{}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"{w}\"/>", d.join(" "))
    };
    let mut s = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{minx} {miny} {} {}\" width=\"1200\" height=\"1200\">", maxx - minx, maxy - miny);
    s += &poly(outline, "black", 0.5);
    s += &poly(raw, "blue", 0.3);
    s += &poly(ring, "red", 0.3);
    for (i, p) in ring.iter().enumerate() {
        s += &format!("<circle cx=\"{}\" cy=\"{}\" r=\"0.4\" fill=\"red\"/><text x=\"{}\" y=\"{}\" font-size=\"2\">{i}</text>", p.x, p.y, p.x, p.y);
    }
    s += "</svg>";
    std::fs::write(path, s).unwrap();
}
