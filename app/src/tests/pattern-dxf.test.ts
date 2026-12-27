/// <reference types="node" />
// The pattern DXF (v2 ticket 31): the texts, the outlines, and whole files of every template from
// the real engine, against what the engine says of its pieces. With PATTERN_DXF_DIR set, the files
// and the engine's numbers are written there for app/scripts/check-dxf.py, which reads them with a
// reader that is not ours.
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { addDesign } from '../design/design.js';
import { designTemplates, sizeCharts, type ProjectSnapshot } from '../generated/toile_web.js';
import { gradingSizes } from '../pattern-export.js';
import { patternDxf } from '../pattern-dxf/export.js';
import { addOnLine, mirrorFirst, turnAndCurvePoints, type Point } from '../pattern-dxf/geometry.js';
import type { DxfFlavor } from '../pattern-dxf/make.js';
import { asciiText, blockName } from '../pattern-dxf/text.js';
import { openNodeEngine } from './wasm-node.js';

const outputs = process.env.PATTERN_DXF_DIR;
const date = new Date(2026, 11, 24, 9, 5);

interface Entity {
  type: string;
  layer: string;
  values: Map<number, string>;
  points: Point[];
}

/** The blocks of a DXF file of ours (a reader of our own; app/scripts/check-dxf.py has another). */
function read(text: string): { blocks: Map<string, Entity[]>; model: Entity[] } {
  const lines = text.split('\r\n');
  const entities: Entity[] = [];
  for (let i = 0; i + 1 < lines.length; i += 2) {
    const [code, value] = [Number(lines[i]), lines[i + 1]];
    if (code === 0) entities.push({ type: value, layer: '', values: new Map(), points: [] });
    else if (code === 8) entities[entities.length - 1].layer = value;
    else entities[entities.length - 1]?.values.set(code, value);
  }
  const blocks = new Map<string, Entity[]>();
  const model: Entity[] = [];
  let block: Entity[] | null = null;
  let polyline: Entity | null = null;
  let section = '';
  for (const e of entities) {
    if (e.type === 'SECTION') section = e.values.get(2)!;
    else if (e.type === 'BLOCK') blocks.set(e.values.get(2)!, (block = []));
    else if (e.type === 'ENDBLK') block = null;
    else if (e.type === 'VERTEX') polyline!.points.push([Number(e.values.get(10)), Number(e.values.get(20))]);
    else if (e.type !== 'SEQEND') {
      if (e.type === 'POLYLINE') polyline = e;
      else if (e.values.has(10)) e.points.push([Number(e.values.get(10)), Number(e.values.get(20))]);
      if (e.values.has(11)) e.points.push([Number(e.values.get(11)), Number(e.values.get(21))]);
      if (block) block.push(e);
      else if (section === 'ENTITIES' && e.type !== 'ENDSEC' && e.type !== 'EOF') model.push(e);
    }
  }
  return { blocks, model };
}

const length = (line: Point[], closed: boolean) =>
  line.reduce((sum, p, i) => (i === 0 ? (closed ? Math.hypot(p[0] - line.at(-1)![0], p[1] - line.at(-1)![1]) : 0) : sum + Math.hypot(p[0] - line[i - 1][0], p[1] - line[i - 1][1])), 0);
const area = (line: Point[]) => Math.abs(line.reduce((sum, p, i) => sum + p[0] * line[(i + 1) % line.length][1] - line[(i + 1) % line.length][0] * p[1], 0)) / 2;
/** True if `p` is inside the closed line (a ray to the right crosses it an odd number of times). */
const inside = (p: Point, line: Point[]) =>
  line.filter((a, i) => {
    const b = line[(i + 1) % line.length];
    return a[1] > p[1] !== b[1] > p[1] && p[0] < a[0] + ((p[1] - a[1]) / (b[1] - a[1])) * (b[0] - a[0]);
  }).length %
    2 ===
  1;
/** The farthest a point of the engine's true outline (its lines and cubic curves) is from the file's line, mm. */
function chordError(piece: ProjectSnapshot['pieces'][number], line: Point[], closed: boolean): number {
  const samples: Point[] = [];
  piece.segments.forEach((segment, i) => {
    if (segment.start === piece.fold) return;
    const [a, b] = [piece.points[i], piece.points[(i + 1) % piece.points.length]];
    const c1 = segment.ctrl1 ?? a;
    const c2 = segment.ctrl2 ?? b;
    const at = (t: number, k: 'x' | 'y') => (1 - t) ** 3 * a[k] + 3 * (1 - t) ** 2 * t * c1[k] + 3 * (1 - t) * t ** 2 * c2[k] + t ** 3 * b[k];
    for (let n = 0; n <= 200; n++) samples.push([at(n / 200, 'x'), -at(n / 200, 'y')]);
  });
  // The file has the piece at another place: the boxes of the two lines say how far.
  const low = (points: Point[], k: 0 | 1) => points.reduce((m, p) => Math.min(m, p[k]), Infinity);
  const [dx, dy] = [low(line, 0) - low(samples, 0), low(line, 1) - low(samples, 1)];
  const edges = line.slice(0, closed ? line.length : -1).map((a, i) => [a, line[(i + 1) % line.length]] as const);
  const off = ([x, y]: Point) =>
    edges.reduce((best, [a, b]) => {
      const [ex, ey] = [b[0] - a[0], b[1] - a[1]];
      const t = Math.max(0, Math.min(1, ((x - a[0]) * ex + (y - a[1]) * ey) / (ex * ex + ey * ey || 1)));
      return Math.min(best, Math.hypot(x - a[0] - ex * t, y - a[1] - ey * t));
    }, Infinity);
  return samples.reduce((worst, [x, y]) => Math.max(worst, off([x + dx, y + dy])), 0);
}
const texts = (block: Entity[]) => block.filter((e) => e.type === 'TEXT').map((e) => e.values.get(1)!);

/** A project with a design of `template` at a size of the chart, from the real engine. */
function project(template: string, size?: string) {
  const core = openNodeEngine();
  core.dispatch({ type: 'newProject', name: 'Áo của Đào' });
  const of = designTemplates().find((x) => x.id === template)!;
  const chart = sizeCharts()[0];
  const add = addDesign(of, chart, 'Vải thô · dệt');
  const snapshot = core.dispatch(size && add.type === 'addDesign' ? { ...add, size: { type: 'chart', chart: chart.id, size } } : add);
  return { core, project: snapshot.project as ProjectSnapshot };
}

describe('the texts of a DXF', () => {
  it('turns Vietnamese into letters without marks, and nothing else than ASCII', () => {
    expect(asciiText('Thân trước – Đỗ 90° "ỷ" %%d 中')).toBe('Than truoc - Do 90 deg "y" %d ?');
  });

  it('makes block names of 31 safe characters, each one once', () => {
    const taken = new Set<string>();
    expect(blockName('Tay áo trái', 'M', taken)).toBe('TAY_AO_TRAI_M');
    expect(blockName('Tay ao trai', 'M', taken)).toBe('TAY_AO_TRAI_2_M');
    const long = blockName('A very long name of a piece that goes on', 'XL', taken);
    expect(long).toHaveLength(31);
    expect(long.endsWith('_XL')).toBe(true);
    expect(blockName('…', null, taken)).toBe('PIECE');
  });
});

describe('the outlines of a DXF', () => {
  // A half rectangle on the fold x = 0, with a point left on the fold line between its ends.
  const half: Point[] = [[0, 0], [10, 0], [10, 20], [0, 20], [0, 8]];

  it('puts the mirror line first', () => {
    const ring = mirrorFirst(half, [0, 0], [0, 20]);
    expect(ring).toHaveLength(4);
    expect(ring.slice(0, 2).map((p) => p.join()).sort()).toEqual(['0,0', '0,20']);
    expect(mirrorFirst([...half].reverse(), [0, 0], [0, 20]).slice(0, 2).every((p) => p[0] === 0)).toBe(true);
  });

  it('puts a point of the line where a notch is, once', () => {
    const ring: Point[] = [[0, 0], [10, 0], [10, 10]];
    expect(addOnLine(ring, [4, 0.001])).toEqual([4, 0]);
    expect(ring).toHaveLength(4);
    expect(addOnLine(ring, [10, 0.001])).toBe(ring[2]);
    expect(ring).toHaveLength(4);
  });

  it('marks corners as turn points and the points of a curve as curve points', () => {
    // A quarter circle of radius 100 mm in steps of 2 degrees (0.015 mm from the circle), closed by two lines.
    const arc: Point[] = Array.from({ length: 46 }, (_, i) => [100 * Math.cos((i * Math.PI) / 90), 100 * Math.sin((i * Math.PI) / 90)]);
    const { turn, curve } = turnAndCurvePoints([...arc, [0, 0]], true);
    expect(turn).toHaveLength(3);
    expect(curve).toHaveLength(44);
  });
});

const TEMPLATES = ['t-shirt', 'shirt', 'a-line-skirt', 'shift-dress', 'waistcoat', 'jacket'];

// The engine drafts each template at every size: more than 5 s on a busy machine.
describe('the DXF of a pattern', { timeout: 60_000 }, () => {
  const sizes = gradingSizes([...(openNodeEngine(), sizeCharts())]);

  for (const template of TEMPLATES) {
    it(`has each piece of the ${template} as the engine has it, at ${sizes.join(' ')}`, () => {
      const at = sizes.map((size) => ({ size, ...project(template, size) }));
      const { core, project: medium } = project(template);
      let worst = 0;
      for (const flavor of ['aama', 'astm'] as DxfFlavor[]) {
        const all = patternDxf(core, medium, { flavor, allSizes: true }, sizes, date);
        const one = patternDxf(core, medium, { flavor, allSizes: false }, sizes, date);
        expect(/^[\x20-\x7e\r\n]*$/.test(all)).toBe(true);
        const { blocks, model } = read(all);
        const pieces = core.patternData(null).pieces;
        expect(blocks.size).toBe(pieces.length * sizes.length);
        expect(read(one).blocks.size).toBe(pieces.length);
        expect(model.filter((e) => e.type === 'INSERT').map((e) => e.values.get(2))).toEqual([...blocks.keys()]);
        expect(texts(model)).toContain('Style Name: Ao cua Dao');
        expect(texts(model)).toContain('Units: METRIC');
        expect(texts(model)).toContain('Sample Size: M');
        const expected: Record<string, unknown> = {};
        const list = [...blocks];
        pieces.forEach((piece, i) => {
          sizes.forEach((size, k) => {
            const [name, block] = list[i * sizes.length + k];
            const label = piece.names.join(' / ');
            const engine = at[k].project.pieces.find((p) => p.name === piece.name)!;
            // A piece's own fabric (the waistcoat's back), else the design's.
            const own = at[k].project.fabrics.find((f) => f.id === engine.fabric)?.name;
            expect(texts(block)).toEqual(expect.arrayContaining([`Piece Name: ${asciiText(label)}`, `Size: ${size}`, `Material: ${asciiText(own ?? 'Vải thô · dệt')}`]));
            const of = (layer: string, type = 'POLYLINE') => block.filter((e) => e.layer === layer && e.type === type);
            const boundary = of('1')[0];
            const mirror = of('6', 'LINE')[0];
            expect(!!mirror).toBe(piece.onFold);
            if (mirror) expect(boundary.points.slice(0, 2).map((p) => p.join()).sort()).toEqual(mirror.points.map((p) => p.join()).sort());
            // The sew line, whole: of a piece on a fold, twice its half.
            const sew = of('14')[0] ?? boundary;
            const ring = !of('14')[0] && mirror ? [...sew.points.slice(1), sew.points[0]] : sew.points;
            const half = piece.onFold ? 2 : 1;
            expect(Math.abs(half * area(ring) - engine.area) / engine.area, `${name} area`).toBeLessThan(0.001);
            expect(Math.abs(half * length(ring, !piece.onFold) - engine.perimeter), `${name} length`).toBeLessThan(0.1);
            const error = chordError(engine, ring, !piece.onFold);
            worst = Math.max(worst, error);
            expect(error, `${name} curve`).toBeLessThan(0.05);
            expect(of('4', 'POINT').length).toBe(core.patternData(null).pieces[i].variants[0].notches.length);
            for (const notch of of('4', 'POINT')) expect(boundary.points).toContainEqual(notch.points[0]);
            expect(of('7', 'LINE')).toHaveLength(1);
            expect(of('84').length).toBe(flavor === 'astm' ? 1 : 0);
            expected[name] = { area: engine.area, perimeter: engine.perimeter, onFold: piece.onFold };
          });
        });
        if (outputs) {
          mkdirSync(outputs, { recursive: true });
          writeFileSync(join(outputs, `${template}-${flavor}.dxf`), all);
          writeFileSync(join(outputs, `${template}-${flavor}.json`), JSON.stringify(expected, null, 1));
        }
      }
      console.log(`${template}: the sew line is at most ${worst.toFixed(4)} mm from the engine's curves`);
    });
  }

  it('puts the note of an elastic half way along its edge, also along a straight one (v2 ticket 37)', () => {
    const { core, project: made } = project('leggings', 'M');
    const { blocks } = read(patternDxf(core, made, { flavor: 'aama', allSizes: false }, [], date));
    let found = 0;
    for (const block of blocks.values()) {
      const note = block.find((e) => e.type === 'TEXT' && e.values.get(1)!.includes('ELASTIC'));
      if (!note) continue;
      const boundary = block.find((e) => e.layer === '1' && e.type === 'POLYLINE')!.points;
      // The waist is at the top of the piece; its note is away from both ends.
      const [x, y] = note.points[0];
      const top = Math.max(...boundary.map((p) => p[1]));
      const xs = boundary.filter((p) => top - p[1] < 40).map((p) => p[0]);
      expect(top - y).toBeLessThan(40);
      expect(x - Math.min(...xs), note.values.get(1)).toBeGreaterThan(40);
      expect(Math.max(...xs) - x, note.values.get(1)).toBeGreaterThan(40);
      found += 1;
    }
    expect(found).toBe(2);
  });

  it('has the pieces of a project without a design once, without a size', () => {
    const core = openNodeEngine();
    const snapshot = core.load(core.sample('darted-bodice', { project: 'Sample', front: 'Front', back: 'Back' })!).project as ProjectSnapshot;
    const { blocks, model } = read(patternDxf(core, snapshot, { flavor: 'aama', allSizes: false }, [], date));
    expect([...blocks.keys()]).toEqual(['FRONT', 'BACK']);
    expect(texts(model).some((t) => t.startsWith('Sample Size'))).toBe(false);
    for (const block of blocks.values()) expect(texts(block).some((t) => t.startsWith('Size:'))).toBe(false);
  });

  it('has the notches, inner lines and fold lines of a piece that a person drew on', () => {
    const core = openNodeEngine();
    let snapshot = core.load(core.sample('darted-bodice', { project: 'Sample', front: 'Thân trước', back: 'Thân sau' })!).project as ProjectSnapshot;
    const front = snapshot.pieces[0];
    const middle = { x: front.points.reduce((sum, p) => sum + p.x, 0) / front.points.length, y: Math.max(...front.points.map((p) => p.y)) - 80 };
    core.dispatch({ type: 'addInternalLine', piece: front.id, points: [{ x: middle.x - 30, y: middle.y }, { x: middle.x + 30, y: middle.y }] });
    snapshot = core.dispatch({ type: 'addInternalLine', piece: front.id, points: [{ x: middle.x - 30, y: middle.y + 30 }, { x: middle.x + 30, y: middle.y + 30 }] }).project as ProjectSnapshot;
    core.dispatch({ type: 'setFoldAngle', lines: [snapshot.pieces[0].internalLines.at(-1)!.id], angle: -90 });
    // The last outline segment that takes a notch.
    for (const point of [...front.points].reverse()) {
      try {
        core.dispatch({ type: 'addNotch', segment: point.id, fraction: 0.4 });
        break;
      } catch {
        continue;
      }
    }
    const text = patternDxf(core, core.snapshot().project as ProjectSnapshot, { flavor: 'astm', allSizes: false }, [], date);
    const { blocks } = read(text);
    const block = blocks.get('THAN_TRUOC')!;
    const [notch, ...more] = block.filter((e) => e.layer === '4');
    expect(more).toHaveLength(0);
    expect(Number(notch.values.get(30))).toBe(5);
    expect(block.filter((e) => e.layer === '1' && e.type === 'POLYLINE')[0].points).toContainEqual(notch.points[0]);
    // The notch points into the piece: 1 mm along it is inside the boundary.
    const angle = (Number(notch.values.get(50)) * Math.PI) / 180;
    const boundary = block.find((e) => e.layer === '1' && e.type === 'POLYLINE')!.points;
    expect(inside([notch.points[0][0] + Math.cos(angle), notch.points[0][1] + Math.sin(angle)], boundary)).toBe(true);
    const inner = block.filter((e) => e.layer === '8' && e.type === 'POLYLINE');
    expect(inner.map((e) => Math.round(length(e.points, false)))).toEqual([60, 60]);
    expect(block.filter((e) => e.layer === '85')).toHaveLength(2);
    expect(texts(block)).toContain('FOLD 90 DEG TO THE WRONG SIDE');
    if (outputs) {
      mkdirSync(outputs, { recursive: true });
      writeFileSync(join(outputs, 'drawn-astm.dxf'), text);
      const of = (name: string, piece: number) => [name, { area: (core.snapshot().project as ProjectSnapshot).pieces[piece].area, perimeter: (core.snapshot().project as ProjectSnapshot).pieces[piece].perimeter, onFold: false }];
      writeFileSync(join(outputs, 'drawn-astm.json'), JSON.stringify(Object.fromEntries([of('THAN_TRUOC', 0), of('THAN_SAU', 1)])));
    }
  });
});
