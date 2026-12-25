<!--
The 2D pattern pane: the canvas that the engine draws (crates/render; WebGPU, or WebGL2 without it,
ticket 40), and the notices on it. Without WebGPU and WebGL2 it shows a message, and the rest of
the app works.
The canvas has the view in data attributes (zoom; scale in CSS px per mm; the CSS position of the
pattern origin; the grid step in mm), for tests and diagnostics: a pattern point (x, y) mm is at
origin + scale × (x, y). Right click or long press opens the context menu of the piece there; the
long press is the pointer policy's (input/pointer-policy.svelte.ts), so the ContextMenu has none.
Its Select area item is the one-finger marquee: the next drag selects the points in an area.
While a draft has points, the pane header has the buttons for what the keys do (ticket 43,
DraftActions.svelte; in the header since ticket 62, so they never cover the drawing area); the
hints name those buttons with their keys. In a narrow header, Show mesh and Zoom to fit step aside
while a draft is open (they stay in the View menu, with M and Shift+1).
Without a project, or with a project without pieces, the pane shows an empty state (a brand surface,
ticket 24) in place of the canvas; the canvas itself, the cutting table, is never decorated.
v2 (ticket 03): in the design editor the pane is `simple`: Zoom to fit only in its header (Snap and
Show mesh are in the advanced editor).
-->
<script lang="ts">
  import { num, t } from './i18n/i18n.svelte.js';
  import Combine from '@lucide/svelte/icons/combine';
  import Scissors from '@lucide/svelte/icons/scissors';
  import PieceMenuItems from './reshape/PieceMenuItems.svelte';
  import FilePlus from '@lucide/svelte/icons/file-plus';
  import FolderOpen from '@lucide/svelte/icons/folder-open';
  import Magnet from '@lucide/svelte/icons/magnet';
  import RotateCw from '@lucide/svelte/icons/rotate-cw';
  import Scan from '@lucide/svelte/icons/scan';
  import SquareDashed from '@lucide/svelte/icons/square-dashed';
  import Trash2 from '@lucide/svelte/icons/trash-2';
  import Triangle from '@lucide/svelte/icons/triangle';
  import { untrack } from 'svelte';
  import { Button, ContextMenu, DrawIcon, EmptyState, IconButton, MenuItem, MenuSeparator, type Theme } from '@toile/ui';
  import type { Editor } from './editor.svelte.js';
  import type { EngineStore } from './engine.svelte.js';
  import FoldMenuItems from './fold/FoldMenuItems.svelte';
  import { Engine } from './generated/toile_web.js';
  import { noGraphicsAdvice, type GpuStore } from './gpu.svelte.js';
  import type { MeshStore } from './mesh/meshes.svelte.js';
  import DraftActions from './pattern/DraftActions.svelte';
  import FoldTags from './pattern/FoldTags.svelte';
  import LengthLabels from './pattern/LengthLabels.svelte';
  import SeamTags from './pattern/SeamTags.svelte';
  import type { PatternView } from './pattern/pattern-view.svelte.js';
  import { drawHint, markHint, sewHint } from './pattern/hints.js';
  import { deleteShortcutLabel } from './shortcuts.js';

  interface Props {
    engine: EngineStore;
    gpu: GpuStore;
    view: PatternView;
    editor: Editor;
    /** Show mesh (a pane button). */
    meshes: MeshStore;
    theme: Theme;
    onNewProject: () => void;
    /** Opens the Open project dialog. Undefined if this browser cannot keep projects. */
    onOpenProject?: () => void;
    /** The hint of the Zoom to fit shortcut. */
    fitShortcut: string;
    /** The design editor's header (v2): Zoom to fit only. */
    simple?: boolean;
  }
  let { engine, gpu, view, editor, meshes, theme, onNewProject, onOpenProject, fitShortcut, simple = false }: Props = $props();

  const tools = $derived(view.tools);
  const draftOpen = $derived(tools.activeDraft?.open ?? false);
  const drawing = $derived(tools.tool === 'draw');
  const sewing = $derived(tools.tool === 'sew' && tools.sew !== null);
  /** The hint of the tool, for the tools that place things (ticket 08: Internal line, Notch, Grainline; ticket 47: Dart, Pleat). */
  const hint = $derived(drawing ? drawHint(tools.draft) : markHint(tools.tool, tools.line));
  const snapHint = $derived(
    !tools.snap || !view.view
      ? null
      : tools.tool === 'grain'
        ? t('pattern.snapAngle')
        : tools.tool === 'notch' || tools.tool === 'dart' || tools.tool === 'pleat'
          ? null
          : t('pattern.snapStep', { step: num(view.view.gridStep, 0) }),
  );

  let canvas: HTMLCanvasElement | undefined = $state();

  const project = $derived(engine.snapshot?.project ?? null);
  const showCanvas = $derived(engine.status === 'ready' && gpu.status === 'ready' && view.status !== 'failed');
  /** A message at the top of the pane: the engine or the GPU stopped, or the browser has no WebGPU and no WebGL2. */
  const notice = $derived(
    engine.status === 'failed' || gpu.status === 'unsupported' || gpu.status === 'failed' || gpu.status === 'lost' || view.status === 'failed',
  );
  /** The empty state: no project, or no pieces (not while the Draw tool draws the first piece). */
  const empty = $derived(engine.status === 'failed' ? null : !project ? 'project' : project.pieceCount === 0 && !drawing ? 'pieces' : null);

  /** Draw piece from the empty state: the tool, then the canvas has the focus (Esc and Enter work). */
  function drawFirstPiece() {
    tools.setTool('draw');
    canvas?.focus();
  }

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
    // Only these three make a new canvas: not the tool state that attach reads (snap, draft).
    const element = canvas;
    return untrack(() => view.attach(element, device, core));
  });

  $effect(() => view.setTheme(theme));

  $effect(() => {
    void engine.snapshot;
    untrack(() => view.invalidate());
  });

  $effect(() => view.setSelection(editor.selected));
  $effect(() => view.setEditSelection(editor.selectedPoints, editor.selectedSegments));
  $effect(() => view.setSeamSelection(view.seams?.selected ?? []));
  $effect(() => view.setNotchSelection(editor.selectedNotches));
  $effect(() => view.setDartSelection(editor.selectedDarts, editor.selectedPleats));
</script>

<section class="pane" aria-labelledby="pane-2d-title">
  <div class="tl-pane-header" data-draft={draftOpen ? '' : undefined}>
    <h2 class="tl-pane-header__title" id="pane-2d-title">
      <span class="tl-sr-only">{t('pane.pattern')}</span><span class="tl-pane-header__short" aria-hidden="true">2D</span>
    </h2>
    {#if showCanvas && project}
      <DraftActions {tools} onfocuslost={() => canvas?.focus({ preventScroll: true })} />
    {/if}
    <span class="tl-pane-header__grow"></span>
    {#if showCanvas}
      <!-- While a draft is open its buttons need the room: the view buttons have no captions. -->
      <div class="tl-pane-header__group" role="group" aria-label={t('menu.view')}>
        {#if !simple}
          <IconButton
            icon={Magnet}
            label={t('pattern.snapToGrid')}
            caption={draftOpen ? undefined : t('pattern.snapCaption')}
            pressed={tools.snap}
            disabled={!view.view}
            onclick={() => tools.setSnap(!tools.snap)}
          />
          <IconButton
            class="aside-in-draft"
            icon={Triangle}
            label={t('view.showMesh')}
            caption={draftOpen ? undefined : t('view.meshCaption')}
            shortcut="M"
            pressed={meshes.show}
            disabled={!project}
            onclick={() => meshes.setShow(!meshes.show)}
          />
        {/if}
        <IconButton
          class="aside-in-draft"
          icon={Scan}
          label={t('zoom.fit')}
          caption={draftOpen ? undefined : t('zoom.fitCaption')}
          shortcut={fitShortcut}
          disabled={!view.view}
          onclick={() => view.zoomToFit()}
        />
      </div>
    {/if}
  </div>
  <div class="view tl-canvas">
    {#if showCanvas}
      <ContextMenu class="canvas-area" longPress={false}>
        <canvas
          bind:this={canvas}
          class="tl-surface"
          data-panning={view.panning}
          data-tool={tools.tool}
          data-zoom={view.view?.zoom}
          data-scale={view.view?.scale}
          data-origin-x={view.view?.originX}
          data-origin-y={view.view?.originY}
          data-grid-step={view.view?.gridStep}
          tabindex="0"
          aria-label={t('pattern.canvas')}
        ></canvas>
        {#snippet menu()}
          <!-- A read-only pattern ("How it is drafted", v2 ticket 14) has only its view command. -->
          {#if !view.readOnly}
          <MenuItem
            label={t(editor.selected.length > 1 ? 'undo.deletePieces' : 'undo.deletePiece')}
            icon={Trash2}
            shortcut={deleteShortcutLabel()}
            danger
            disabled={editor.selected.length === 0}
            onSelect={() => editor.deleteSelected()}
          />
          {#if editor.selected.length > 0}
            <MenuSeparator />
            <PieceMenuItems {editor} pieces={editor.selected} />
          {/if}
          {#if editor.selectedLines.length === 1}
            <MenuItem label={t('reshape.cutAlongLine')} icon={Scissors} onSelect={() => editor.cutAlongLine(editor.selectedLines[0])} />
          {/if}
          {#if view.seams?.selected.length === 1}
            <MenuItem label={t('reshape.join')} icon={Combine} onSelect={() => editor.joinSeam(view.seams!.selected[0])} />
          {/if}
          <FoldMenuItems {editor} />
          <MenuSeparator />
          {#if tools.tool === 'select'}
            <MenuItem label={t('pattern.selectArea')} icon={SquareDashed} disabled={!project} onSelect={() => view.selectArea()} />
          {/if}
          {/if}
          <MenuItem label={t('zoom.fit')} icon={Scan} shortcut={fitShortcut} onSelect={() => view.zoomToFit()} />
        {/snippet}
      </ContextMenu>
      <SeamTags tags={view.seamTags} seams={project?.seams ?? []} selected={view.seams?.selected ?? []} />
      <FoldTags tags={view.foldTags} />
      <LengthLabels labels={view.labels} />
      {#if view.selectingArea}
        <p class="draw-hint" data-testid="area-hint">{t('pattern.areaHint')}</p>
      {/if}
      {#if hint && project}
        <p class="draw-hint" data-testid="draw-hint">
          {hint}
          {#if snapHint}<span class="tl-mono">{snapHint}</span>{/if}
        </p>
      {:else if sewing && tools.sew && project && project.pieceCount > 0}
        <p class="draw-hint" data-testid="sew-hint">{sewHint(tools.sew.state)}</p>
      {/if}
    {/if}
    <div class="overlay">
      {#if notice}
        <div class="notices">
          {#if engine.status === 'failed'}
            <div class="notice">
              <p>{t('engine.stopped')}</p>
              <Button icon={RotateCw} onclick={() => location.reload()}>{t('app.reload')}</Button>
            </div>
          {:else if gpu.status === 'unsupported'}
            <div class="notice" role="status">
              <p><strong>{t('pattern.cannotShow')}</strong></p>
              <p>{noGraphicsAdvice(navigator)}</p>
            </div>
          {:else if gpu.status === 'failed'}
            <div class="notice" role="status">
              <p><strong>{t('pattern.cannotShow')}</strong></p>
              <p>{gpu.failure}</p>
            </div>
          {:else}
            <div class="notice" role="status">
              <p><strong>{t('pattern.stopped')}</strong></p>
              <p>{t('gpu.deviceStopped')}</p>
              <Button icon={RotateCw} onclick={() => location.reload()}>{t('app.reload')}</Button>
            </div>
          {/if}
        </div>
      {/if}
      {#if empty === 'project'}
        <div class="empty">
          <EmptyState title={t('state.noProject')} motif="shears">
            {t(onOpenProject ? 'pattern.emptyProjectOpen' : 'pattern.emptyProject')}
            {#snippet actions()}
              <Button variant="primary" icon={FilePlus} disabled={engine.status !== 'ready'} onclick={onNewProject}>{t('file.newProject')}</Button>
              {#if onOpenProject}
                <Button icon={FolderOpen} disabled={engine.status !== 'ready'} onclick={onOpenProject}>{t('file.openProject')}</Button>
              {/if}
            {/snippet}
          </EmptyState>
        </div>
      {:else if empty === 'pieces'}
        <div class="empty">
          {#if showCanvas}
            <EmptyState title={t('pattern.noPieces')} motif="dress-form">
              {t('pattern.emptyPieces')}
              {#snippet actions()}
                <Button variant="primary" icon={DrawIcon} onclick={drawFirstPiece}>{t('tool.draw')}</Button>
              {/snippet}
            </EmptyState>
          {:else}
            <EmptyState title={t('pattern.noPieces')} motif="dress-form" />
          {/if}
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
  /* In a narrow header, while a draft is open, Show mesh and Zoom to fit step aside (View menu, M,
     Shift+1). */
  @container pane-header (width < 600px) {
    [data-draft] :global(.aside-in-draft) {
      display: none;
    }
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
  .view :global(.canvas-area) {
    position: absolute;
    inset: 0;
  }
  canvas[data-tool='draw'],
  canvas[data-tool='sew'],
  canvas[data-tool='line'],
  canvas[data-tool='cut'],
  canvas[data-tool='notch'],
  canvas[data-tool='grain'] {
    cursor: crosshair;
  }
  canvas[data-panning='ready'] {
    cursor: grab;
  }
  canvas[data-panning='active'] {
    cursor: grabbing;
  }
  /* The notices are at the top, so the pattern stays visible. The empty state fills the rest of the pane. */
  .overlay {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    pointer-events: none;
  }
  .notices {
    display: grid;
    justify-items: center;
    gap: var(--space-2);
    padding: var(--space-4);
  }
  .empty {
    flex: 1;
    display: grid;
    min-height: 0;
    container-type: size;
    pointer-events: auto;
  }
  /* A small pane: the plate without the repeat (under 320 px wide), without the motif (low panes). */
  @container (width < 320px) {
    .empty :global(.tl-empty__toile) {
      display: none;
    }
  }
  @container (height < 440px) {
    .empty :global(.tl-empty__art) {
      display: none;
    }
    .empty :global(.tl-empty) {
      padding-block: var(--space-4);
    }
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
  /* The Draw tool's instructions (and Select area's), at the bottom: the user draws in the rest of the canvas. */
  .draw-hint {
    position: absolute;
    left: var(--space-2);
    right: var(--space-2);
    bottom: var(--space-2);
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1) var(--space-3);
    width: fit-content;
    max-width: calc(100% - 2 * var(--space-2));
    margin: 0;
    padding: var(--space-1) var(--space-2);
    background: var(--surface-raised);
    border: 1px solid var(--line);
    border-radius: var(--radius-md);
    pointer-events: none;
  }
  .notice strong {
    font-weight: 600;
  }
</style>
