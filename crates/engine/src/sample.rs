//! The sample piece that the 2D canvas shows until pieces can be drawn (ticket 03).
//! It is not part of the project: it is not saved and no command changes it.

use crate::geometry::{Path, Point, Segment};

/// A front bodice half, about 215 × 450 mm, center front at x = 0 (y is down).
/// Neckline and armhole are cubic curves; shoulder, side seam, waist and center front are lines.
pub fn bodice_front() -> Path {
    let p = Point::new;
    Path::closed(
        p(0.0, 80.0),
        vec![
            // Neckline, from the center front neck to the neck point.
            Segment::Cubic {
                ctrl1: p(42.0, 80.0),
                ctrl2: p(70.0, 42.0),
                to: p(75.0, 0.0),
            },
            // Shoulder.
            Segment::Line { to: p(190.0, 45.0) },
            // Armhole, to the underarm point.
            Segment::Cubic {
                ctrl1: p(172.0, 112.0),
                ctrl2: p(176.0, 212.0),
                to: p(215.0, 230.0),
            },
            // Side seam and waist.
            Segment::Line {
                to: p(205.0, 450.0),
            },
            Segment::Line { to: p(0.0, 450.0) },
            // The closing line is the center front.
        ],
    )
}
