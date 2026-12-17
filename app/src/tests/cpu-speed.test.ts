import { describe, expect, it } from 'vitest';
import type { ProjectSnapshot } from '../generated/toile_web.js';
import { meshEdgeLimit } from '../fabric/fabric.js';
import { SLOW_FRAME_MS, placedEdgePieces, proposeEdgeLength } from '../viewport/cpu-speed.js';
import { openNodeEngine } from './wasm-node.js';

const piece = (id: number, meshEdgeLength: number, edgeLimit = 40) => ({ id, meshEdgeLength, edgeLimit });

describe('the mesh edge length proposed for a slow CPU (ticket 41)', () => {
  it('proposes nothing while a frame takes at most two frames of time (1/30 s)', () => {
    expect(SLOW_FRAME_MS).toBeCloseTo(33.33, 2);
    expect(proposeEdgeLength([piece(1, 20)], 22)).toBeNull();
    expect(proposeEdgeLength([piece(1, 20)], 33.3)).toBeNull();
    expect(proposeEdgeLength([], 80)).toBeNull();
    expect(proposeEdgeLength([piece(1, 20)], Number.NaN)).toBeNull();
  });

  it("scales the longest edge by the square root of the time over 20 ms, up to the limit of the pieces' fabrics", () => {
    // 20 × √(36 / 20) = 26.8.
    expect(proposeEdgeLength([piece(1, 20), piece(2, 20)], 36)).toEqual({ length: 27, pieces: [1, 2] });
    // Only the pieces with a shorter edge change.
    expect(proposeEdgeLength([piece(1, 10), piece(2, 20)], 45)).toEqual({ length: 30, pieces: [1, 2] });
    // The smallest limit of the pieces' fabrics (the inspector warns above it).
    expect(proposeEdgeLength([piece(1, 20, 65), piece(2, 25, 34)], 80)).toEqual({ length: 34, pieces: [1, 2] });
    expect(proposeEdgeLength([piece(1, 20, 20)], 80)).toBeNull();
    expect(proposeEdgeLength([piece(1, 35, 34), piece(2, 50)], 40)).toBeNull();
  });

  it('takes the edge limit of each placed piece from its fabric, else from the default fabric', () => {
    const engine = openNodeEngine();
    engine.dispatch({ type: 'newProject', name: 'Test' });
    const square = [
      { x: 0, y: 0 },
      { x: 200, y: 0 },
      { x: 200, y: 200 },
      { x: 0, y: 200 },
    ];
    for (const name of ['A', 'B', 'C']) engine.dispatch({ type: 'addPiece', points: square, name });
    let project = engine.snapshot().project as ProjectSnapshot;
    const [a, b] = project.pieces.map((p) => p.id);
    engine.dispatch({ type: 'placePieces', pieces: [a, b], point: 'torso-front' });
    project = engine.dispatch({ type: 'addFabric', pieces: [b], preset: 'denim', name: 'Denim' }).project as ProjectSnapshot;
    const denim = project.fabrics[0];
    const pieces = placedEdgePieces(project);
    expect(pieces.map((p) => p.id)).toEqual([a, b]);
    expect(pieces[1].edgeLimit).toBe(meshEdgeLimit(denim.properties));
    // The default fabric (cotton poplin) drapes well up to 34 mm (ticket 38).
    expect(pieces[0].edgeLimit).toBe(34);
  });
});
