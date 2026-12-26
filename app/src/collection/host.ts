// What the grid and the line sheet need from the app (v2 ticket 12).
import type { EngineStore } from '../engine.svelte.js';
import type { Engine } from '../generated/toile_web.js';
import type { Simulation } from '../viewport/simulation.svelte.js';
import type { ViewportView } from '../viewport/viewport-view.svelte.js';
import type { CollectionHost } from './drapes.js';

export interface CollectionApp {
  engine: EngineStore;
  viewport: Pick<ViewportView, 'wasm' | 'imagesReady'>;
  simulation: Simulation;
  /** The device can simulate cloth. */
  canSimulate: boolean;
}

export function collectionHost(app: () => CollectionApp): CollectionHost {
  const designs = () => app().engine.snapshot?.project?.designs ?? [];
  return {
    canvas: () => app().viewport.wasm,
    // The wasm engine (the canvas reads its pieces), as the simulation gets it.
    engine: () => {
      const { engine } = app();
      return engine.status === 'ready' && engine.core && 'meshJobs' in engine.core ? (engine.core as unknown as Engine) : null;
    },
    imagesReady: () => app().viewport.imagesReady,
    get simulation() {
      return app().simulation;
    },
    designs,
    outfit: () => app().engine.snapshot?.project?.outfit ?? [],
    drapes: () => app().canSimulate && (app().engine.snapshot?.project?.pieces.some((piece) => piece.placement !== null) ?? false),
    show: (design) => {
      if (designs().some((d) => d.id === design && !d.shown)) app().engine.dispatch({ type: 'showDesign', design });
    },
  };
}
