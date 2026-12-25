#!/usr/bin/env python3
"""Reads the pattern DXF files of every template with ezdxf, a DXF reader that is not ours.

The unit test src/tests/pattern-dxf.test.ts writes the files (AAMA and ASTM, every size of the
chart) and what the engine says of each piece; this script runs it, opens each file, runs ezdxf's
audit, and compares each piece's sew line (unfolded across the mirror line for a piece on a fold)
with the engine's area (within 0.1 %) and outline length (within 0.1 mm).

It needs `npm run build:deps` and ezdxf (not in CI: the check would need PyPI):

    python3 -m venv /tmp/dxf && /tmp/dxf/bin/pip install ezdxf
    /tmp/dxf/bin/python app/scripts/check-dxf.py            # or: check-dxf.py <folder for the files>

With --png <folder> it also draws each file with ezdxf's drawing add-on (needs matplotlib).
"""

import argparse
import json
import math
import os
import subprocess
import sys
import tempfile
from pathlib import Path

import ezdxf

APP = Path(__file__).resolve().parent.parent


def ring(polyline):
    return [(v.dxf.location.x, v.dxf.location.y) for v in polyline.vertices]


def length(points, closed):
    pairs = list(zip(points, points[1:]))
    if closed:
        pairs.append((points[-1], points[0]))
    return sum(math.dist(a, b) for a, b in pairs)


def area(points):
    return abs(sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1]))) / 2


def check(path, expected):
    doc = ezdxf.readfile(path)
    auditor = doc.audit()
    errors = [e.message for e in auditor.errors] + [f"fixed: {e.message}" for e in auditor.fixes]
    inserts = [e.dxf.name for e in doc.modelspace().query("INSERT")]
    if sorted(inserts) != sorted(expected):
        errors.append(f"inserts {inserts} are not the pieces {list(expected)}")
    worst_area = worst_length = 0.0
    points = []
    for name, engine in expected.items():
        block = doc.blocks[name]

        def of(layer, kind="POLYLINE"):
            return [e for e in block if e.dxftype() == kind and e.dxf.layer == layer]

        boundary = ring(of("1")[0])
        points.append(len(boundary))
        sew = of("14")
        on_fold = bool(of("6", "LINE"))
        if on_fold != engine["onFold"]:
            errors.append(f"{name}: mirror line {on_fold}")
        line = ring(sew[0]) if sew else boundary
        if not sew and on_fold:
            line = line[1:] + line[:1]
        half = 2 if on_fold else 1
        d_area = abs(half * area(line) - engine["area"]) / engine["area"]
        d_length = abs(half * length(line, not on_fold) - engine["perimeter"])
        worst_area, worst_length = max(worst_area, d_area), max(worst_length, d_length)
        if d_area > 0.001 or d_length > 0.1:
            errors.append(f"{name}: area off by {d_area:.4%}, length off by {d_length:.3f} mm")
    print(
        f"{path.name}: {len(expected)} blocks, {len(auditor.errors)} audit errors, "
        f"area within {worst_area:.4%}, length within {worst_length:.3f} mm, "
        f"{min(points)}-{max(points)} boundary points a piece"
    )
    return errors


def draw(path, out):
    import matplotlib

    matplotlib.use("Agg")
    import matplotlib.pyplot as plt
    from ezdxf.addons.drawing import Frontend, RenderContext
    from ezdxf.addons.drawing.config import BackgroundPolicy, ColorPolicy, Configuration
    from ezdxf.addons.drawing.matplotlib import MatplotlibBackend

    doc = ezdxf.readfile(path)
    figure = plt.figure(figsize=(16, 10))
    axes = figure.add_axes([0, 0, 1, 1])
    config = Configuration(background_policy=BackgroundPolicy.WHITE, color_policy=ColorPolicy.BLACK)
    Frontend(RenderContext(doc), MatplotlibBackend(axes), config=config).draw_layout(doc.modelspace())
    figure.savefig(out / f"{path.stem}.png", dpi=150)
    plt.close(figure)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", nargs="?", help="where the files go (default: a temporary folder)")
    parser.add_argument("--png", help="draw each file into this folder")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as temporary:
        folder = Path(args.folder or temporary).resolve()
        subprocess.run(
            ["npx", "vitest", "run", "src/tests/pattern-dxf.test.ts"],
            cwd=APP,
            env={**os.environ, "PATTERN_DXF_DIR": str(folder)},
            check=True,
        )
        files = sorted(folder.glob("*.dxf"))
        if not files:
            sys.exit("no DXF file was written")
        errors = []
        for path in files:
            errors += check(path, json.loads(path.with_suffix(".json").read_text()))
            if args.png:
                Path(args.png).mkdir(parents=True, exist_ok=True)
                draw(path, Path(args.png))
    for error in errors:
        print("FAIL", error)
    print(f"ezdxf {ezdxf.__version__}: {len(files)} files, {len(errors)} problems")
    sys.exit(1 if errors else 0)


if __name__ == "__main__":
    main()
