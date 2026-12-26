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

v2 ticket 11: the canvas draws each piece's fabric look, print and logos; the pane gives it the
project's images (ViewportView.setImages).

Ticket 62: the header has words. Simulate (Pause while it runs) is the pane's primary text button;
the other buttons have a caption under the icon at touch density, and the view buttons are a group
("View"). A long press shows each tooltip.

v2 ticket 08: in the simple pane a tap selects a part of the garment (design/parts.ts), the cloth
marks it, and `overlay` holds the handles and the places of a dragged detail over the canvas.

v2 (ticket 03): in the design editor the pane is `simple`: Fit map and Reset camera only (Reset
simulation and Show placement points are in the advanced editor). V2 ticket 04: there the cloth
follows each change by itself, so the simple pane has no Simulate button either.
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
  import { untrack, type Snippet } from 'svelte';
  import { shownDesign } from './design/design.js';
  import { tapSelection } from './design/parts.js';
  import type { Editor } from './editor.svelte.js';
  import type { EngineStore } from './engine.svelte.js';
  import { Engine } from './generated/toile_web.js';
  import { noGraphicsAdvice, type GpuStore } from './gpu.svelte.js';
  import { ArrangeInput } from './viewport/arrange-input.js';
  import FitMapLegend from './viewport/FitMapLegend.svelte';
  import { fitMapTestHook, wornStretch } from './viewport/fit-map.js';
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
    /** The design editor's header (v2): no Reset simulation and no Show placement points. */
    simple?: boolean;
    /** Controls over the canvas (v2 ticket 08). */
    overlay?: Snippet;
  }
  let { engine, gpu, view, editor, resetShortcut, simulation, canSimulate = false, settings, simple = false, overlay }: Props = $props();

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
    return untrack(() => {
      view.design = simple;
      return view.attach(element, device, core);
    });
  });

  // The selected pieces that are not on the avatar: the points show, so a tap can put them there.
  const unplaced = $derived(editor.selectedPieces.length > 0 && editor.selectedPieces.every((p) => !p.placement));
  // No invitation to place a traced piece that Toile left off the body (v2 ticket 30).
  const leftOff = $derived(editor.selectedPieces.every((p) => p.tracedFrom));
  const pointsShown = $derived(showCanvas && editor.canEdit && (showPoints || (unplaced && !leftOff)));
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
  // The pixels of the project's images for its prints and logos (v2 ticket 11).
  const images = $derived(engine.snapshot?.project?.images ?? []);
  $effect(() => {
    const core = engine.status === 'ready' ? engine.core : null;
    view.setImages(
      images.map((image) => ({
        id: image.id,
        format: image.format,
        bytes: () => (core instanceof Engine ? core.imageBytes(image.id) : undefined),
      })),
    );
  });
  // The browser test's hook for the images of the 3D view (v2 ticket 11; not used by the UI).
  $effect(() => {
    const hook = globalThis as { __toileLook?: unknown };
    hook.__toileLook = { imagesReady: () => view.imagesReady, trims: () => view.wasm?.trimCount() ?? 0, draw: () => view.wasm?.render() };
    return () => {
      delete hook.__toileLook;
    };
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
      tapSelection: simple
        ? (piece, add) => tapSelection(shownDesign(engine.snapshot?.project?.designs ?? []), editor.selected, piece, add)
        : undefined,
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
  <div class="tl-pane-header">
    <h2 class="tl-pane-header__title" id="pane-3d-title">
      <span class="tl-sr-only">{t('pane.viewport')}</span><span class="tl-pane-header__short" aria-hidden="true">3D</span>
    </h2>
    {#if showCanvas && simulation && !simple}
      <!-- The one primary action of the pane, with words (ticket 62). Both labels keep one width, so
           the header does not move when it changes; in a narrow header only the icon shows. -->
      {@const label = t(simulation.running ? 'simulation.pause' : 'simulation.simulate')}
      <Button
        variant="primary"
        size="dense"
        icon={simulation.running ? Pause : Play}
        tooltip={label}
        shortcut={simulateShortcutLabel()}
        disabled={!canSimulate && !simulation.running}
        onclick={() => simulation.toggle()}
      >
        <span class="tl-btn__label tl-steady" data-alt1={t(simulation.running ? 'simulation.simulate' : 'simulation.pause')}><span>{label}</span></span>
      </Button>
      <IconButton
        icon={RotateCcw}
        label={t('simulation.reset')}
        caption={t('simulation.resetCaption')}
        disabled={!simulation.hasCloth}
        onclick={() => simulation.reset()}
      />
    {/if}
    <span class="tl-pane-header__grow"></span>
    {#if showCanvas}
      <div class="tl-pane-header__group" role="group" aria-label={t('menu.view')}>
        {#if settings}
          <IconButton
            icon={Gauge}
            label={t('view.fitMap')}
            caption={t('view.fitMapCaption')}
            pressed={fitMap}
            onclick={() => settings.setFitMap(!fitMap)}
          />
        {/if}
        {#if !simple}
          <IconButton
            icon={MapPin}
            label={t('viewport.showPoints')}
            caption={t('viewport.pointsCaption')}
            pressed={showPoints}
            disabled={!editor.canEdit}
            onclick={() => (showPoints = !showPoints)}
          />
        {/if}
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
        data-person={view.person}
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
      {@render overlay?.()}
      {#if fitMap}
        <FitMapLegend hasCloth={simulation?.hasCloth ?? false} {...wornStretch(engine.snapshot?.project)} />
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
      {#if showCanvas && (simulation?.under || simulation?.underFailed)}
        <!-- The inner garment of an outfit is on screen until it rests, or cannot drape (v2 ticket 34). -->
        <div class="notice" role="status">
          <p>{simulation.label}</p>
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
