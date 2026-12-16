<!--
The 2D pattern pane: the WebGPU canvas that the engine draws (crates/render), and the notices on it.
Without WebGPU it shows a message, and the rest of the app works.
The canvas has the view in data attributes (zoom; scale in CSS px per mm; the CSS position of the
pattern origin), for tests and diagnostics: a pattern point (x, y) mm is at origin + scale × (x, y).
-->
<script lang="ts">
  import FilePlus from '@lucide/svelte/icons/file-plus';
  import RotateCw from '@lucide/svelte/icons/rotate-cw';
  import Scan from '@lucide/svelte/icons/scan';
  import { Button, IconButton, type Theme } from '@toile/ui';
  import type { EngineStore } from './engine.svelte.js';
  import { Engine } from './generated/toile_web.js';
  import type { GpuStore } from './gpu.svelte.js';
  import type { PatternView } from './pattern/pattern-view.svelte.js';

  interface Props {
    engine: EngineStore;
    gpu: GpuStore;
    view: PatternView;
    theme: Theme;
    onNewProject: () => void;
    /** The hint of the Zoom to fit shortcut. */
    fitShortcut: string;
  }
  let { engine, gpu, view, theme, onNewProject, fitShortcut }: Props = $props();

  let canvas: HTMLCanvasElement | undefined = $state();

  const project = $derived(engine.snapshot?.project ?? null);
  const showCanvas = $derived(engine.status === 'ready' && gpu.status === 'ready' && view.status !== 'failed');

  $effect(() => {
    view.onerror = (error) => {
      // A Rust panic leaves the wasm memory in an unknown state: stop the engine too.
      if (error instanceof WebAssembly.RuntimeError) engine.crash(error);
      else console.error(error);
    };
  });

  $effect(() => {
    const device = gpu.gpu;
    const core = engine.status === 'ready' ? engine.core : null;
    if (!canvas || !device || !(core instanceof Engine)) return;
    return view.attach(canvas, device, core);
  });

  $effect(() => view.setTheme(theme));

  $effect(() => {
    void engine.snapshot;
    view.invalidate();
  });
</script>

<section class="pane" aria-labelledby="pane-2d-title">
  <div class="pane-header">
    <h2 class="pane-title" id="pane-2d-title">2D pattern</h2>
    {#if showCanvas}
      <IconButton icon={Scan} label="Zoom to fit" shortcut={fitShortcut} disabled={!view.view} onclick={() => view.zoomToFit()} />
    {/if}
  </div>
  <div class="view tl-canvas">
    {#if showCanvas}
      <canvas
        bind:this={canvas}
        class="tl-surface"
        data-panning={view.panning}
        data-zoom={view.view?.zoom}
        data-scale={view.view?.scale}
        data-origin-x={view.view?.originX}
        data-origin-y={view.view?.originY}
        tabindex="0"
        aria-label="2D pattern canvas"
      ></canvas>
    {/if}
    <div class="notices">
      {#if engine.status === 'failed'}
        <div class="notice">
          <p>The engine stopped. Reload the page.</p>
          <Button icon={RotateCw} onclick={() => location.reload()}>Reload page</Button>
        </div>
      {:else if gpu.status === 'unsupported'}
        <div class="notice" role="status">
          <p><strong>The 2D pattern cannot show.</strong></p>
          <p>This browser does not have WebGPU. Use Safari 26 or later, Chrome or Edge.</p>
        </div>
      {:else if gpu.status === 'failed'}
        <div class="notice" role="status">
          <p><strong>The 2D pattern cannot show.</strong></p>
          <p>WebGPU cannot start on this device.</p>
        </div>
      {:else if gpu.status === 'lost' || view.status === 'failed'}
        <div class="notice" role="status">
          <p><strong>The 2D pattern stopped.</strong></p>
          <p>The graphics device stopped. Reload the page.</p>
          <Button icon={RotateCw} onclick={() => location.reload()}>Reload page</Button>
        </div>
      {/if}
      {#if engine.status !== 'failed'}
        {#if !project}
          <div class="notice">
            <p>Start a new project.</p>
            <Button variant="primary" icon={FilePlus} disabled={engine.status !== 'ready'} onclick={onNewProject}>
              New project
            </Button>
          </div>
        {:else if project.pieceCount === 0}
          <div class="notice">
            <p>The project has no pieces.</p>
            {#if showCanvas}<p class="tl-muted">The sample piece is not in the project.</p>{/if}
          </div>
        {/if}
      {/if}
    </div>
  </div>
</section>

<style>
  .pane {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    min-height: 0;
    background: var(--surface-panel);
  }
  .pane-header {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--tl-h);
    padding: 0 var(--space-1) 0 var(--space-3);
    border-bottom: 1px solid var(--line);
  }
  .pane-title {
    flex: 1;
    margin: 0;
    font-size: 11px;
    line-height: 16px;
    font-weight: 600;
    color: var(--ink-muted);
  }
  .view {
    position: relative;
    overflow: hidden;
    min-height: 0;
  }
  canvas {
    position: absolute;
    inset: 0;
    display: block;
    width: 100%;
    height: 100%;
  }
  canvas[data-panning='ready'] {
    cursor: grab;
  }
  canvas[data-panning='active'] {
    cursor: grabbing;
  }
  /* The notices are at the top, so the pattern stays visible. */
  .notices {
    position: absolute;
    inset: 0 0 auto;
    display: grid;
    justify-items: center;
    gap: var(--space-2);
    padding: var(--space-4);
    pointer-events: none;
  }
  .notice {
    display: grid;
    justify-items: center;
    gap: var(--space-2);
    max-width: 320px;
    padding: var(--space-3) var(--space-4);
    text-align: center;
    background: var(--surface-raised);
    border: 1px solid var(--line);
    border-radius: var(--radius-md);
    pointer-events: auto;
  }
  .notice p {
    margin: 0;
  }
  .notice strong {
    font-weight: 600;
  }
</style>
