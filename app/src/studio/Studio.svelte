<!--
The design editor (v2, ticket 03): "Canva for clothing design". Few things on screen, large targets,
the 3D view large.
- The top bar: Home, the design's name and its save state, Undo and Redo, Advanced (its menu:
  Edit pattern, the MVP's editor, ticket 15), Settings, and Export at the right.
- The library at the left (Library.svelte): Templates, Details, Fabrics, Prints, Avatar, Uploads.
- The toolbar above the views (ContextToolbar.svelte): the options of the selected thing. A number
  option has a slider too (ticket 04): while it moves, the pieces mesh coarse and the cloth follows.
- The cloth is always on (ticket 04, App.svelte: `simulation.live()` after each change): no Simulate.
- On the 3D garment (v2 ticket 08): a tap selects a part (the toolbar shows its options), handles
  drag its values (GarmentHandles.svelte), and a detail dragged from the library lights the places
  where it fits (DetailPlaces.svelte).
- The views: the 3D view, or the pattern, or both side by side in a wide window (the 3D | Pattern
  switch at the right of the toolbar). Both stay mounted, so their canvases keep their views.
- The strip of designs at the bottom (DesignStrip.svelte). "All designs" shows the collection in place of
  the toolbar and the views (collection/CollectionGrid.svelte, v2 ticket 12); its code loads then.
- "How it is drafted" (Advanced menu, v2 ticket 14): its panel beside the pattern, which shows
  alone; choosing a view closes it.
The engine, the selection, the views and the simulation are the app's (App.svelte): the advanced
editor shows the same project.
-->
<script lang="ts">
  import ChevronLeft from '@lucide/svelte/icons/chevron-left';
  import ListOrdered from '@lucide/svelte/icons/list-ordered';
  import PencilRuler from '@lucide/svelte/icons/pencil-ruler';
  import SlidersHorizontal from '@lucide/svelte/icons/sliders-horizontal';
  import { Button, Menu, MenuItem, SegmentedControl, toast } from '@toile/ui';
  import { tick } from 'svelte';
  import { MediaQuery } from 'svelte/reactivity';
  import HistoryButtons from '../HistoryButtons.svelte';
  import PatternPane from '../PatternPane.svelte';
  import SaveStatus from '../SaveStatus.svelte';
  import SettingsMenu from '../SettingsMenu.svelte';
  import ViewportPane from '../ViewportPane.svelte';
  import { shownDesign } from '../design/design.js';
  import { partsOf, type PartKind } from '../design/parts.js';
  import type { Editor } from '../editor.svelte.js';
  import type { EngineStore } from '../engine.svelte.js';
  import { defaultFabricPreset, fabricPresets, sizeCharts, type FabricPreset } from '../generated/toile_web.js';
  import type { GpuStore } from '../gpu.svelte.js';
  import type { TemplateCard } from '../home/templates.js';
  import type CollectionGrid from '../collection/CollectionGrid.svelte';
  import type DraftingPanel from '../drafting/DraftingPanel.svelte';
  import type LineSheetDialog from '../linesheet/LineSheetDialog.svelte';
  import { errorText, t } from '../i18n/i18n.svelte.js';
  import type { MeshStore } from '../mesh/meshes.svelte.js';
  import type { PatternView } from '../pattern/pattern-view.svelte.js';
  import type { ProjectSession } from '../projects.svelte.js';
  import DetailPlaces from '../viewport/DetailPlaces.svelte';
  import GarmentHandles from '../viewport/GarmentHandles.svelte';
  import type { Simulation } from '../viewport/simulation.svelte.js';
  import type { ViewSettings } from '../viewport/view-settings.svelte.js';
  import type { ViewportView } from '../viewport/viewport-view.svelte.js';
  import ContextToolbar from './ContextToolbar.svelte';
  import DesignStrip from './DesignStrip.svelte';
  import { DetailDrag } from './detail-drag.svelte.js';
  import ExportMenu from './ExportMenu.svelte';
  import Library, { type LibraryTab } from './Library.svelte';
  import { LiveSlider } from './live-slider.js';
  import { studioSubject } from './options.js';

  interface Props {
    engine: EngineStore;
    gpu: GpuStore;
    projects: ProjectSession;
    settings: ViewSettings;
    editor: Editor;
    meshes: MeshStore;
    patternView: PatternView;
    viewportView: ViewportView;
    simulation: Simulation;
    /** A piece is on the avatar and the device can simulate it. */
    canDrape: boolean;
    /** A piece is on the avatar and the 3D view shows it: the 3D model can be exported. */
    canExportModel: boolean;
    /** The hints of the Reset camera and Zoom to fit shortcuts. */
    resetShortcut: string;
    fitShortcut: string;
    onHome: () => void;
    /** Advanced › Edit pattern: the design's pieces in the MVP's editor (ticket 15). */
    onAdvanced: () => void;
    onTemplate: (card: TemplateCard) => void;
    inert?: boolean;
  }
  let {
    engine,
    gpu,
    projects,
    settings,
    editor,
    meshes,
    patternView,
    viewportView,
    simulation,
    canDrape,
    canExportModel,
    resetShortcut,
    fitShortcut,
    onHome,
    onAdvanced,
    onTemplate,
    inert = false,
  }: Props = $props();

  type ViewMode = '3d' | 'pattern' | 'both';

  /** Both views side by side need a wide window. */
  const wide = new MediaQuery('(min-width: 1200px)', false);
  /** The library starts open in a wide window (Templates), closed in a narrower one (the 3D view gets the room). */
  let libraryTab: LibraryTab | '' = $state(wide.current ? 'templates' : '');
  let mode = $state<ViewMode>('3d');
  /** Advanced › How it is drafted (ticket 14): its panel is beside the pattern, which shows alone. */
  let drafting = $state(false);
  const shown: ViewMode = $derived(drafting ? 'pattern' : mode === 'both' && !wide.current ? '3d' : mode);

  /** The library's tab before the steps opened: they close it, so the pattern has the room. */
  let tabBeforeDrafting: LibraryTab | '' = '';

  /** The steps' panel (with the notes of the template files), once asked for. */
  let Drafting = $state.raw<typeof DraftingPanel | null>(null);

  async function showDrafting() {
    // Nothing on screen changes until the panel is here: it opens at once, with its text.
    try {
      Drafting ??= (await import('../drafting/DraftingPanel.svelte')).default;
    } catch (error) {
      console.error(error);
      toast(errorText(error, 'drafting.failed'), { tone: 'danger' });
      return;
    }
    if (!drafting) {
      tabBeforeDrafting = libraryTab;
      libraryTab = '';
    }
    drafting = true;
    await tick();
    // The pattern's room changes: all of it in view again, after the canvas has its new size.
    requestAnimationFrame(() => requestAnimationFrame(() => patternView.zoomToFit()));
  }

  function closeDrafting() {
    if (!drafting) return;
    drafting = false;
    libraryTab ||= tabBeforeDrafting;
  }

  function chooseView(value: ViewMode) {
    closeDrafting();
    mode = value;
  }
  const modes = $derived([
    { value: '3d', label: t('viewMode.3d') },
    { value: 'pattern', label: t('viewMode.pattern') },
    ...(wide.current ? [{ value: 'both', label: t('viewMode.both') }] : []),
  ]);

  const project = $derived(engine.snapshot?.project ?? null);

  /** The sliders of the design's number options (ticket 04): the cloth follows them on coarse meshes. */
  const slider = new LiveSlider({
    dispatch: (command) => engine.dispatch(command),
    tryDispatch: (command) => engine.tryDispatch(command),
    setCoarse: (coarse) => meshes.setCoarse(coarse),
  });

  /** The strip: the project's designs, live or detached. */
  const designs = $derived(project?.designs ?? []);

  /** The design whose parts, handles and places the 3D view shows (v2 ticket 08). */
  const liveDesign = $derived(shownDesign(designs));
  const detailDrag = new DetailDrag();

  function selectPart(kind: PartKind) {
    const design = shownDesign(engine.snapshot?.project?.designs ?? []);
    const part = design?.live ? partsOf(design).find((p) => p.kind === kind) : undefined;
    editor.select(part?.pieces ?? []);
  }

  let presets: FabricPreset[] = [];
  /** The library's fabrics, read once from the engine. */
  function library(): FabricPreset[] {
    if (presets.length === 0) presets = fabricPresets();
    return presets;
  }
  const subject = $derived(
    project
      ? studioSubject({
          project,
          selected: editor.selectedPieces,
          presets: engine.status === 'ready' ? library() : [],
          defaultPreset: engine.status === 'ready' ? defaultFabricPreset() : '',
          sizeCharts: engine.status === 'ready' ? sizeCharts() : [],
          dispatch: (command) => engine.dispatch(command),
          slider,
          selectPart,
        })
      : null,
  );

  /** The collection covers the toolbar and the views; its code, once asked for. */
  let collection = $state(false);
  let Collection = $state.raw<typeof CollectionGrid | null>(null);

  async function toggleCollection() {
    if (collection) return closeCollection();
    try {
      Collection ??= (await import('../collection/CollectionGrid.svelte')).default;
    } catch (error) {
      console.error(error);
      toast(errorText(error, 'mockup.failed'), { tone: 'danger' });
      return;
    }
    editor.clearSelection();
    collection = true;
  }

  /** The line sheet's dialog, once asked for. */
  let LineSheet = $state.raw<typeof LineSheetDialog | null>(null);
  let lineSheetOpen = $state(false);

  async function openLineSheet() {
    try {
      LineSheet ??= (await import('../linesheet/LineSheetDialog.svelte')).default;
    } catch (error) {
      console.error(error);
      toast(errorText(error, 'mockup.failed'), { tone: 'danger' });
      return;
    }
    lineSheetOpen = true;
  }

  async function closeCollection() {
    collection = false;
    await tick();
    document.querySelector<HTMLElement>('[data-collection-toggle]')?.focus();
  }

  function chooseDesign(design: number) {
    collection = false;
    if (!designs.find((d) => d.id === design)?.shown) engine.dispatch({ type: 'showDesign', design });
  }

  /** The design editor has no 2D tools: the pattern view selects (the advanced editor draws). */
  $effect(() => {
    patternView.tools.cancel();
    patternView.tools.setTool('select');
  });

  // Messages show under the header of the view that shows (ticket 62: over no command).
  let views: HTMLElement | undefined = $state();
  $effect(() => {
    void shown;
    const root = views;
    if (!root) return;
    const headers = [...root.querySelectorAll<HTMLElement>('.tl-pane-header')];
    const update = () => {
      const header = headers.find((element) => element.getClientRects().length > 0);
      const bottom = header ? header.getBoundingClientRect().bottom : root.getBoundingClientRect().top;
      document.documentElement.style.setProperty('--tl-toaster-top', `${Math.round(bottom) + 8}px`);
    };
    const observer = new ResizeObserver(update);
    for (const element of [root, ...headers]) observer.observe(element);
    update();
    return () => observer.disconnect();
  });
</script>

<div class="studio" {inert} data-testid="studio">
  <header class="top">
    <Button variant="ghost" icon={ChevronLeft} onclick={onHome}>{t('studio.home')}</Button>
    <div class="title">
      <h1 class="name" title={project?.name}>{project?.name ?? ''}</h1>
      <span class="save"><SaveStatus {projects} /></span>
    </div>
    <HistoryButtons {editor} />
    <Menu label={t('studio.advanced')} align="end">
      {#snippet trigger(props)}
        <button {...props} type="button" class="tl-btn tl-btn--ghost">
          <SlidersHorizontal class="tl-icon" aria-hidden="true" />
          <span class="label">{t('studio.advanced')}</span>
        </button>
      {/snippet}
      <MenuItem label={t('studio.howDrafted')} icon={ListOrdered} onSelect={showDrafting} />
      <MenuItem label={t('studio.editPattern')} icon={PencilRuler} onSelect={onAdvanced} />
    </Menu>
    <SettingsMenu {settings} persistence={projects.persistence} onExport={project ? () => projects.exportProject() : null} />
    <ExportMenu {engine} {projects} name={project?.name ?? null} viewport={viewportView} {simulation} {canExportModel} onlinesheet={designs.length > 0 ? openLineSheet : null} disabled={engine.status !== 'ready'} />
  </header>

  <div class="body">
    <Library bind:tab={libraryTab} {engine} {editor} {onTemplate} {detailDrag} shownBody={viewportView.mannequin} measuredBody={viewportView.measured} {settings} person={viewportView.person} />
    <main class="work">
      {#if subject && !collection}
        <ContextToolbar {subject} ondeselect={() => editor.clearSelection()}>
          {#snippet end()}
            <SegmentedControl label={t('viewMode.label')} items={modes} value={shown} onchange={(value) => chooseView(value as ViewMode)} />
          {/snippet}
        </ContextToolbar>
      {/if}
      <div class="views" bind:this={views} hidden={collection} data-mode={shown} data-layout={shown === 'both' ? 'split' : 'tabs'} data-drafting={drafting || null}>
        <div class="view" data-view="3d" hidden={shown === 'pattern'}>
          <ViewportPane {engine} {gpu} {editor} view={viewportView} {resetShortcut} {simulation} canSimulate={canDrape} {settings} simple>
            {#snippet overlay()}
              <GarmentHandles handles={viewportView.handles} design={liveDesign} selected={editor.selected} onselect={(pieces) => editor.select(pieces)} {slider} />
              <DetailPlaces drag={detailDrag} view={viewportView} design={liveDesign} dispatch={(command) => engine.dispatch(command)} />
            {/snippet}
          </ViewportPane>
        </div>
        <div class="view" data-view="pattern" hidden={shown === '3d'}>
          <PatternPane
            {engine}
            {gpu}
            view={patternView}
            {editor}
            {meshes}
            theme={settings.theme}
            onNewProject={() => projects.newProject()}
            {fitShortcut}
            simple
          />
        </div>
        {#if drafting && Drafting}
          <Drafting {engine} {patternView} onclose={closeDrafting} />
        {/if}
      </div>
      {#if collection && Collection}
        <div class="collection">
          <Collection {engine} viewport={viewportView} {simulation} canSimulate={gpu.canSimulate} {designs} outfit={project?.outfit ?? []} onchoose={chooseDesign} onclose={closeCollection} onlinesheet={openLineSheet} paused={lineSheetOpen} />
        </div>
      {/if}
      {#if project}
        <DesignStrip {engine} {designs} name={project?.name ?? ''} {collection} oncollection={toggleCollection} onchoose={() => (collection = false)} />
      {/if}
    </main>
  </div>
</div>

{#if LineSheet}
  <LineSheet bind:open={lineSheetOpen} {engine} viewport={viewportView} {simulation} canSimulate={gpu.canSimulate} name={project?.name ?? ''} />
{/if}

<style>
  .studio {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: auto minmax(0, 1fr);
    box-sizing: border-box;
    height: 100vh;
    height: 100dvh;
    padding: env(safe-area-inset-top) env(safe-area-inset-right) env(safe-area-inset-bottom) env(safe-area-inset-left);
    background: var(--surface-app);
  }
  .top {
    display: flex;
    align-items: center;
    gap: var(--tl-gap-target);
    min-width: 0;
    min-height: calc(var(--tl-h) + var(--space-3));
    padding: 0 var(--space-3) 0 var(--space-2);
    background: var(--surface-panel);
    border-bottom: 1px solid var(--line);
  }
  .top :global(.tl-btn) {
    flex: none;
  }
  .title {
    display: flex;
    flex: 1;
    align-items: baseline;
    gap: var(--space-3);
    min-width: 0;
    padding: 0 var(--space-2);
  }
  .name {
    min-width: 0;
    margin: 0;
    overflow: hidden;
    font-size: var(--tl-font);
    line-height: var(--tl-lh);
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .save {
    flex: none;
    font-size: var(--tl-label);
    color: var(--ink-muted);
  }
  .body {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    min-height: 0;
  }
  .work {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr) auto;
    min-width: 0;
    min-height: 0;
  }
  .work > :global(.strip) {
    grid-row: 3;
  }
  .collection {
    display: grid;
    grid-row: 1 / 3;
    min-width: 0;
    min-height: 0;
  }
  .views {
    display: grid;
    grid-row: 2;
    grid-template-columns: minmax(0, 1fr);
    min-height: 0;
    background: var(--line);
  }
  .views[hidden] {
    display: none;
  }
  .views[data-mode='both'] {
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 1px;
  }
  .view {
    display: grid;
    min-width: 0;
    min-height: 0;
  }
  .view[hidden] {
    display: none;
  }
  /* "How it is drafted": the pattern and the steps beside it; in a narrow window, below it. */
  .views[data-drafting] {
    grid-template-columns: minmax(0, 1fr) 320px;
    gap: 1px;
  }
  @media (min-width: 1200px) {
    .views[data-drafting] {
      grid-template-columns: minmax(0, 1fr) 380px;
    }
  }
  @media (max-width: 759px) {
    .views[data-drafting] {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: minmax(0, 1fr) minmax(0, 1fr);
    }
  }
  /* A narrow window: Advanced shows its icon only (its name stays for screen readers and in the tooltip). */
  @media (max-width: 759px) {
    .label {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
      white-space: nowrap;
    }
    .save {
      display: none;
    }
  }
</style>
