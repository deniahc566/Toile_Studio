<!--
The 3D pane: the canvas with the avatar (crates/render viewport), and the notices on it. With
WebGPU it is on the same device as the 2D pane; with WebGL2 (ticket 40) it has its own context, and
the cloth simulates on the CPU in a worker (ticket 41). Without WebGPU and WebGL2 it shows a
message, and the rest of the app works.
The canvas has the camera in data attributes (degrees and metres; see CameraSnapshot), for tests
and diagnostics.

Ticket 14: the canvas draws the placed pieces (the selection is the 2D selection). Show placement
points (or a selection of pieces that are not on the avatar) shows the placement points; a tap on
one puts the selected pieces there. A drag on a selected placed piece moves it on the avatar.

Ticket 33: Fit map (a view setting, also in the View menu) colors the cloth by its strain and shows
its legend at the bottom right.

Ticket 44: the avatar has the project's measurements (the Avatar section of the inspector). The
canvas has the measurements of the avatar it shows in data-mannequin ("175,88,70,96").

Ticket 62: the header has words. Simulate (Pause while it runs) is the pane's primary text button;
the other buttons have a caption under the icon at touch density, and the view buttons are a group
("View"). A long press shows each tooltip.
-->
<script lang="ts">
  import { t } from './i18n/i18n.svelte.js';
  import Gauge from '@lucide/svelte/icons/gauge';
  import House from '@lucide/svelte/icons/house';
  import MapPin from '@lucide/svelte/icons/map-pin';
  import Pause from '@lucide/svelte/icons/pause';
  import Play from '@lucide/svelte/icons/play';
  import RotateCcw from '@lucide/svelte/icons/rotate-ccw';
  import RotateCw from '@lucide/svelte/icons/rotate-cw';
  import { Button, IconButton } from '@toile/ui';
  import { untrack } from 'svelte';
  import type { Editor } from './editor.svelte.js';
  import type { EngineStore } from './engine.svelte.js';
  import { Engine } from './generated/toile_web.js';
  import { noGraphicsAdvice, type GpuStore } from './gpu.svelte.js';
  import { ArrangeInput } from './viewport/arrange-input.js';
  import FitMapLegend from './viewport/FitMapLegend.svelte';
  import { fitMapTestHook } from './viewport/fit-map.js';
  import PlacementMarkers from './viewport/PlacementMarkers.svelte';
  import type { ViewSettings } from './viewport/view-settings.svelte.js';
  import { mannequinKey, type ViewportView } from './viewport/viewport-view.svelte.js';
  import { simulateShortcutLabel, type Simulation } from './viewport/simulation.svelte.js';

  interface Props {
    engine: EngineStore;
    gpu: GpuStore;
    view: ViewportView;
    /** The selection (the same in 2D and 3D). */
    editor: Editor;
    /** The hint of the Reset camera shortcut. */
    resetShortcut: string;
    /** The cloth simulation (ticket 13), and whether there is something to simulate (a piece on the avatar). */
    simulation?: Simulation;
    canSimulate?: boolean;
    /** The view settings: the fit map (ticket 33). */
    settings?: ViewSettings;
  }
  let { engine, gpu, view, editor, resetShortcut, simulation, canSimulate = false, settings }: Props = $props();

  /** Show placement points (the pane header): UI state. */
  let showPoints = $state(false);
  /** A short message after a tap that did nothing. */
  let message: string | null = $state(null);
  let messageTimer: ReturnType<typeof setTimeout> | undefined;

  let canvas: HTMLCanvasElement | undefined = $state();

  // The canvas uses the wasm module of the engine: after a Rust panic it stops too.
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
    const element = canvas;
    return untrack(() => view.attach(element, device, core));
  });

  // The selected pieces that are not on the avatar: the points show, so a tap can put them there.
  const unplaced = $derived(editor.selectedPieces.length > 0 && editor.selectedPieces.every((p) => !p.placement));
  const pointsShown = $derived(showCanvas && editor.canEdit && (showPoints || unplaced));
  /** The placement point of the selected piece: its name is placed first (ticket 62). */
  const selectedPoint = $derived(editor.selectedPieces.find((piece) => piece.placement)?.placement?.point ?? null);

  $effect(() => view.setSelection(editor.selected));
  const fitMap = $derived(settings?.fitMap ?? false);
  $effect(() => view.setFitMap(fitMap));
  // The browser test's hook for the fit map (not used by the UI).
  $effect(() => {
    if (!showCanvas) return;
    const hook = globalThis as { __toileFitMap?: unknown };
    hook.__toileFitMap = fitMapTestHook(() => view.wasm);
    return () => {
      delete hook.__toileFitMap;
    };
  });
  $effect(() => view.setShowPoints(pointsShown));
  // The avatar of the project's measurements (ticket 44).
  const mannequin = $derived(engine.snapshot?.project?.mannequin ?? null);
  $effect(() => {
    if (mannequin) view.setMannequin(mannequin);
  });
  // The browser test's hook for the avatar's times (ticket 44; not used by the UI).
  $effect(() => {
    const hook = globalThis as { __toileAvatar?: unknown };
    hook.__toileAvatar = { times: () => view.avatarTimes, state: () => view.wasm?.avatarState() ?? null };
    return () => {
      delete hook.__toileAvatar;
    };
  });
  $effect(() => {
    void engine.snapshot;
    view.invalidate();
  });
  $effect(() => {
    view.arrange = new ArrangeInput({
      selected: () => editor.selected,
      select: (pieces) => editor.select(pieces),
      pointsShown: () => pointsShown,
      dispatch: (command) => engine.dispatch(command),
      tryDispatch: (command) => engine.tryDispatch(command),
      hint: (text) => {
        message = text;
        clearTimeout(messageTimer);
        messageTimer = setTimeout(() => (message = null), 4000);
      },
    });
    return () => {
      view.arrange = null;
      clearTimeout(messageTimer);
    };
  });

  const pointsHint = $derived(
    t(editor.selected.length === 0 ? 'viewport.pointsHintSelect' : editor.selected.length > 1 ? 'viewport.pointsHintMany' : 'viewport.pointsHintOne'),
  );

  const round = (value: number | undefined, digits: number) => value?.toFixed(digits);
</script>

<section class="pane" aria-labelledby="pane-3d-title">
  <div class="pane-header">
    <h2 class="pane-title" id="pane-3d-title">
      <span class="tl-sr-only">{t('pane.viewport')}</span><span class="short" aria-hidden="true">3D</span>
    </h2>
    {#if showCanvas && simulation}
      <!-- The one primary action of the pane, with words (ticket 62). Both labels share one box, so
           the header does not move when it changes. -->
      <Button
        variant="primary"
        size="dense"
        class="simulate"
        icon={simulation.running ? Pause : Play}
        tooltip={t(simulation.running ? 'simulation.pause' : 'simulation.simulate')}
        shortcut={simulateShortcutLabel()}
        disabled={!canSimulate && !simulation.running}
        onclick={() => simulation.toggle()}
      >
        <span class="labels">
          <span class:off={simulation.running}>{t('simulation.simulate')}</span>
          <span class:off={!simulation.running}>{t('simulation.pause')}</span>
        </span>
      </Button>
      <IconButton
        icon={RotateCcw}
        label={t('simulation.reset')}
        caption={t('simulation.resetCaption')}
        disabled={!simulation.hasCloth}
        onclick={() => simulation.reset()}
      />
    {/if}
    <span class="grow"></span>
    {#if showCanvas}
      <div class="view-buttons" role="group" aria-label={t('menu.view')}>
        {#if settings}
          <IconButton
            icon={Gauge}
            label={t('view.fitMap')}
            caption={t('view.fitMapCaption')}
            pressed={fitMap}
            onclick={() => settings.setFitMap(!fitMap)}
          />
        {/if}
        <IconButton
          icon={MapPin}
          label={t('viewport.showPoints')}
          caption={t('viewport.pointsCaption')}
          pressed={showPoints}
          disabled={!editor.canEdit}
          onclick={() => (showPoints = !showPoints)}
        />
        <IconButton
          icon={House}
          label={t('camera.reset')}
          caption={t('camera.resetCaption')}
          shortcut={resetShortcut}
          disabled={!view.camera}
          onclick={() => view.resetCamera()}
        />
      </div>
    {/if}
  </div>
  <div class="view tl-viewport">
    {#if showCanvas}
      <canvas
        bind:this={canvas}
        class="tl-surface"
        data-avatar={view.avatar}
        data-mannequin={view.mannequin ? mannequinKey(view.mannequin) : undefined}
        data-body={view.body}
        data-simulation={simulation?.state}
        data-dragging={view.dragging ?? undefined}
        data-yaw={round(view.camera?.yaw, 3)}
        data-pitch={round(view.camera?.pitch, 3)}
        data-distance={round(view.camera?.distance, 4)}
        data-target-x={round(view.camera?.targetX, 4)}
        data-target-y={round(view.camera?.targetY, 4)}
        data-target-z={round(view.camera?.targetZ, 4)}
        data-placed={view.placedCount}
        data-points={pointsShown ? '' : undefined}
        data-fit-map={fitMap ? '' : undefined}
        tabindex="0"
        aria-label={t('viewport.canvas')}
      ></canvas>
      <PlacementMarkers markers={view.markers} selected={selectedPoint} />
      {#if fitMap}
        <FitMapLegend hasCloth={simulation?.hasCloth ?? false} />
      {/if}
      {#if message || pointsShown}
        <p class="hint" data-testid="placement-hint">{message ?? pointsHint}</p>
      {/if}
    {/if}
    <div class="notices">
      {#if engine.status === 'failed'}
        <div class="notice" role="status">
          <p><strong>{t('viewport.stopped')}</strong></p>
          <p>{t('app.reloadPage')}</p>
        </div>
      {:else if gpu.status === 'unsupported'}
        <div class="notice" role="status">
          <p><strong>{t('viewport.cannotShow')}</strong></p>
          <p>{noGraphicsAdvice(navigator)}</p>
        </div>
      {:else if gpu.status === 'failed'}
        <div class="notice" role="status">
          <p><strong>{t('viewport.cannotShow')}</strong></p>
          <p>{gpu.failure}</p>
        </div>
      {:else if gpu.status === 'lost' || view.status === 'failed'}
        <div class="notice" role="status">
          <p><strong>{t('viewport.stopped')}</strong></p>
          <p>{t('gpu.deviceStopped')}</p>
          <Button icon={RotateCw} onclick={() => location.reload()}>{t('app.reload')}</Button>
        </div>
      {:else if showCanvas && view.avatar === 'failed'}
        <div class="notice" role="status">
          <p>{t('viewport.avatarFailed')}</p>
        </div>
      {/if}
      {#if showCanvas && simulation?.error}
        <div class="notice" role="status">
          <p>{simulation.error}</p>
        </div>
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
    gap: var(--tl-gap-target);
    min-width: 0;
    min-height: var(--tl-h);
    /* 8 px from the header's buttons and the inspector's at touch density (ticket 62). */
    padding: calc(var(--tl-gap-row) / 2) var(--space-2) calc(var(--tl-gap-row) / 2) var(--space-3);
    border-bottom: 1px solid var(--line);
    container: viewport-header / inline-size;
  }
  /* "3D" (the region's name stays "3D view"); with the tabs (portrait, a narrow window) the tab names the pane. */
  .pane-title {
    flex: none;
    margin: 0 var(--space-1) 0 0;
    font-size: 11px;
    line-height: 16px;
    font-weight: 600;
    color: var(--ink-muted);
  }
  @media (orientation: portrait), (max-width: 959px) {
    .short {
      display: none;
    }
  }
  .grow {
    flex: 1;
  }
  .view-buttons {
    display: flex;
    flex: none;
    gap: var(--tl-gap-target);
  }
  .pane-header :global(.simulate) {
    flex: none;
  }
  .labels {
    display: inline-grid;
  }
  .labels > span {
    grid-area: 1 / 1;
    text-align: start;
  }
  .labels > .off {
    visibility: hidden;
  }
  /* A narrow 3D pane: the captions go (a long press shows the names), then the title. */
  @container viewport-header (width < 470px) {
    .pane-header :global(.tl-btn__caption) {
      display: none;
    }
    .pane-header :global(.tl-btn--captioned) {
      flex-direction: row;
      width: var(--tl-h);
      padding: 0;
    }
  }
  @container viewport-header (width < 440px) {
    .pane-title {
      display: none;
    }
  }
  /* Split View: Simulate shows its icon; its name stays for screen readers and in the tooltip. */
  @container viewport-header (width < 380px) {
    .labels {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
      white-space: nowrap;
    }
  }
  .view {
    min-height: 0;
  }
  canvas {
    position: absolute;
    inset: 0;
    display: block;
    width: 100%;
    height: 100%;
    cursor: grab;
  }
  canvas[data-dragging] {
    cursor: grabbing;
  }
  canvas[data-dragging='pan'] {
    cursor: move;
  }
  /* The placement instructions, at the bottom (as the 2D pane's draw hint). */
  .hint {
    position: absolute;
    left: var(--space-2);
    bottom: var(--space-2);
    width: fit-content;
    max-width: calc(100% - 2 * var(--space-2));
    margin: 0;
    padding: var(--space-1) var(--space-2);
    background: var(--surface-raised);
    border: 1px solid var(--line);
    border-radius: var(--radius-md);
    pointer-events: none;
  }
  /* The notices are at the top, so the avatar stays visible. */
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
