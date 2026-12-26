<!--
The Toile window. v2 (ticket 03): it opens on the home screen (home/Home.svelte: the templates and
the recent projects); a template or a project opens in the design editor (studio/Studio.svelte, the
"Canva" layout); Advanced opens the MVP's window below (menu bar, tool rail, 2D and 3D panes,
inspector and status bar; ticket 15 finishes it). The screen is in the address (route.svelte.ts).
The engine, the selection, the views and the simulation are shared by the two editors.
Everything on screen comes from the engine snapshot; every change goes through engine.dispatch(),
which asks first before a change takes a design off its template (ticket 15, DetachDialog).
-->
<script lang="ts">
  import { scrubGesture } from './scrub-gesture.js';
  import ChevronLeft from '@lucide/svelte/icons/chevron-left';
  import PanelRight from '@lucide/svelte/icons/panel-right';
  import Scan from '@lucide/svelte/icons/scan';
  import { untrack } from 'svelte';
  import { MediaQuery } from 'svelte/reactivity';
  import ZoomIn from '@lucide/svelte/icons/zoom-in';
  import ZoomOut from '@lucide/svelte/icons/zoom-out';
  import {
    DartIcon,
    DrawIcon,
    GrainlineIcon,
    Inspector,
    InspectorSection,
    IconButton,
    InternalLineIcon,
    formatCount,
    Menu,
    MenuItem,
    MenuSeparator,
    NotchIcon,
    PleatIcon,
    Prop,
    SelectIcon,
    SewIcon,
    StatusBar,
    ToileProvider,
    ToolRail,
    isShortcutBlocked,
    toast,
    type Tool,
  } from '@toile/ui';
  import { locale, t, type MessageKey } from './i18n/i18n.svelte.js';
  import AppSplash, { isStarting } from './AppSplash.svelte';
  import Home from './home/Home.svelte';
  import { startTemplate, type TemplateCard } from './home/templates.js';
  import { newTemplateProject } from './design/design.js';
  import DetachDialog from './design/DetachDialog.svelte';
  import { Route, type Screen } from './route.svelte.js';
  import Studio from './studio/Studio.svelte';
  import Scissors from '@lucide/svelte/icons/scissors';
  import EditMenu from './EditMenu.svelte';
  import FileMenu from './FileMenu.svelte';
  import SaveStatus from './SaveStatus.svelte';
  import SettingsMenu from './SettingsMenu.svelte';
  import HistoryButtons from './HistoryButtons.svelte';
  import PatternPane from './PatternPane.svelte';
  import PatternChange from './reshape/PatternChange.svelte';
  import GradingPanel from './grade/GradingPanel.svelte';
  import PenModeStatus from './PenModeStatus.svelte';
  import PiecesPanel from './PiecesPanel.svelte';
  import FabricPanel from './FabricPanel.svelte';
  import PrintPanel from './look/PrintPanel.svelte';
  import ColorwaysPanel from './look/ColorwaysPanel.svelte';
  import MeshPanel from './MeshPanel.svelte';
  import PlacementPanel from './PlacementPanel.svelte';
  import MannequinPanel from './MannequinPanel.svelte';
  import DesignPanel from './design/DesignPanel.svelte';
  import { MeshStore } from './mesh/meshes.svelte.js';
  import PointPanel from './PointPanel.svelte';
  import MarksPanel from './MarksPanel.svelte';
  import DartsPanel from './DartsPanel.svelte';
  import SeamsPanel from './SeamsPanel.svelte';
  import SimulationMenu from './SimulationMenu.svelte';
  import { Seams } from './seams.svelte.js';
  import { Editor } from './editor.svelte.js';
  import ViewportPane from './ViewportPane.svelte';
  import PaneLayout, { type PaneTab } from './layout/PaneLayout.svelte';
  import type { EngineStore } from './engine.svelte.js';
  import type { GpuStore } from './gpu.svelte.js';
  import { InputSession } from './input/pointer-policy.svelte.js';
  import { PatternView } from './pattern/pattern-view.svelte.js';
  import { ProjectSession } from './projects.svelte.js';
  import { MyFabrics } from './fabric/my-fabrics.svelte.js';
  import type { ToolId } from './pattern/tools.svelte.js';
  import { formatZoom } from './pattern/zoom.js';
  import { isModAltCode, isModShortcut, isPlainKey, isShiftDigit, modAltShortcutLabel, shiftShortcutLabel } from './shortcuts.js';
  import { loadSampleAvatar } from './viewport/avatar.js';
  import { loadAvatarModel, loadBodyField } from './viewport/body-field.js';
  import { startAppClothWorker } from './viewport/cloth-solver.js';
  import { SLOW_FRAME_MS, proposeEdgeLength } from './viewport/cpu-speed.js';
  import { cameraCommandFor, cameraCommands, type CameraCommand } from './viewport/camera-commands.js';
  import { ViewportView } from './viewport/viewport-view.svelte.js';
  import { ViewSettings } from './viewport/view-settings.svelte.js';
  import { appPersons } from './person/service.js';
  import { Simulation, isSimulateShortcut } from './viewport/simulation.svelte.js';
  import type { Engine } from './generated/toile_web.js';

  interface Props {
    engine: EngineStore;
    gpu: GpuStore;
    /** The stored projects and autosave. Without it, nothing is saved (tests). */
    projects?: ProjectSession;
    /** My fabrics: the fabrics of the user, for all projects (ticket 35). Without storage, none (tests). */
    myFabrics?: MyFabrics;
    /** The pieces' meshes (Show mesh). Without it, nothing is meshed (tests). */
    meshes?: MeshStore;
    /** The view settings (theme, density, layout, fit map), kept on this device. Without it, nothing is kept (tests). */
    settings?: ViewSettings;
    /** The screen (home, design editor, advanced editor), kept in the address. Without it, the home screen and no address (tests). */
    route?: Route;
  }
  let {
    engine,
    gpu,
    projects = new ProjectSession(engine, null),
    myFabrics = new MyFabrics(null),
    meshes = new MeshStore(() => engine, null),
    settings = new ViewSettings(null),
    route = new Route(null),
  }: Props = $props();

  /** The selection and the edit commands. Undo and Redo act on the draft of the 2D tools first (ticket 43). */
  const editor: Editor = new Editor(
    () => engine,
    () => patternView.tools.activeDraft,
  );
  /** Pen mode and palm rejection: one for all canvases (2D and 3D). */
  const input = new InputSession();
  /** The seam selection and the seam commands (ticket 10). */
  const seams = new Seams(() => engine);
  /** The 2D view (zoom and pan) and its tools: UI state, not commands. */
  const patternView: PatternView = new PatternView(editor, input, seams);
  const canZoom = $derived(patternView.view !== null);
  /** The 3D camera: UI state, not commands. */
  const viewportView = new ViewportView(loadSampleAvatar, loadBodyField, input, startAppClothWorker, loadAvatarModel, appPersons);
  /** A person or the mannequin in the 3D view (v2 ticket 22). */
  $effect(() => viewportView.setPersonChoice(settings.personChoice));
  const canMoveCamera = $derived(viewportView.camera !== null);
  /** The cloth simulation in the 3D view (ticket 13): not part of the project. */
  const simulation = new Simulation(
    viewportView,
    () => {
      const core = engine.status === 'ready' ? engine.core : null;
      return core && 'meshJobs' in core ? (core as unknown as Engine) : null;
    },
    { setNeeded: (needed) => meshes.setNeeded('simulation', needed) },
    {
      shown: () => engine.snapshot?.project?.designs.find((design) => design.shown) ?? null,
      name: (id) => engine.snapshot?.project?.designs.find((design) => design.id === id)?.name ?? '',
      show: (design) => engine.dispatch({ type: 'showDesign', design }),
      revision: () => engine.snapshot?.revision ?? 0,
    },
  );
  /** The pane that the tabs show in portrait or a narrow window. */
  let paneTab: PaneTab = $state('2d');


  const tools: Tool[] = $derived([
    { id: 'select', label: t('tool.select'), icon: SelectIcon, shortcut: 'V' },
    { id: 'draw', label: t('tool.draw'), icon: DrawIcon, shortcut: 'P' },
    { id: 'sew', label: t('tool.sew'), icon: SewIcon, shortcut: 'S' },
    { id: 'line', label: t('tool.line'), icon: InternalLineIcon, shortcut: 'I' },
    { id: 'cut', label: t('tool.cut'), icon: Scissors, shortcut: 'C' },
    { id: 'notch', label: t('tool.notch'), icon: NotchIcon, shortcut: 'N' },
    { id: 'dart', label: t('tool.dart'), icon: DartIcon, shortcut: 'D' },
    { id: 'pleat', label: t('tool.pleat'), icon: PleatIcon, shortcut: 'K' },
    { id: 'grain', label: t('tool.grain'), icon: GrainlineIcon, shortcut: 'G' },
  ]);
  const toolLabel = $derived(tools.find((t) => t.id === patternView.tools.tool)?.label ?? '');

  const ready = $derived(engine.status === 'ready');
  /** The splash shows while the engine and the GPU start and the last project opens (ticket 24). */
  const starting = $derived(isStarting(engine.status, gpu.status, projects.restoring));
  const project = $derived(engine.snapshot?.project ?? null);
  const stateLabel = $derived(
    t(
      engine.status === 'loading'
        ? 'state.engineNotReady'
        : engine.status === 'failed'
          ? 'state.engineStopped'
          : project
            ? 'state.projectOpen'
            : projects.restoring
              ? 'state.openingProject'
              : 'state.noProject',
    ),
  );

  /**
   * The inspector (ticket 62): a column in a wide window, which the person can hide (kept on this
   * device); under 1200 px wide a sheet over the panes, closed at the start, so the 2D and 3D panes
   * keep their width. The header button and Mod+Alt+I show and hide it.
   */
  const narrowWindow = new MediaQuery('(max-width: 1199px)', false);
  /** A header under 600 px: the menus scroll sideways and the brand goes. */
  const narrowHeader = new MediaQuery('(max-width: 599px)', false);
  let sheetOpen = $state(false);
  const inspectorShown = $derived(narrowWindow.current ? sheetOpen : settings.inspector);
  function toggleInspector() {
    if (narrowWindow.current) sheetOpen = !sheetOpen;
    else settings.setInspector(!settings.inspector);
  }
  const inspectorShortcut = modAltShortcutLabel('I');

  /** The Open project dialog (File > Open project, Mod+O). */
  let openDialog = $state(false);

  /**
   * The screen that shows (v2, ticket 03). The design editor needs a project: without one (a reload
   * of #/design with no stored project, or after the engine stopped) the home screen shows.
   */
  const screen: Screen = $derived(route.screen === 'design' && !project && !starting ? 'home' : route.screen);

  /** Advanced › Edit pattern (ticket 15): the design's pieces in the pattern pane, all in view. */
  function editPattern() {
    paneTab = '2d';
    route.go('advanced');
  }

  // A question about a change does not stay over another screen (the browser's Back).
  $effect(() => {
    void screen;
    untrack(() => engine.detach.cancel());
  });

  /** A template card: a new design in a new project, in the design editor (the blank pattern: in the advanced editor). */
  function pickTemplate(card: TemplateCard) {
    const host = {
      newFromTemplate: (template: string) => newTemplateProject(projects, template),
      openSample: (key: string) => projects.openSample(key),
      newProject: () => projects.newProject(),
    };
    if (startTemplate(card, host)) route.go(card.opens);
  }

  // The engine has another project (new, open, open file): the old selection and draft go.
  // (The projects prop does not change.)
  // svelte-ignore state_referenced_locally
  projects.onreplace = (reason) => {
    patternView.tools.cancel();
    editor.clearSelection();
    seams.clearSelection();
    if (reason === 'open') patternView.zoomToFit();
  };

  // Another design on screen (v2 ticket 12): what was selected is not on screen any more, and the
  // pattern view goes to the design.
  const shownDesignId = $derived(engine.snapshot?.project?.designs.find((design) => design.shown)?.id ?? null);
  let lastShownDesign: number | null = null;
  $effect(() => {
    const id = shownDesignId;
    untrack(() => {
      if (id !== null && lastShownDesign !== null && id !== lastShownDesign) {
        patternView.tools.cancel();
        editor.clearSelection();
        seams.clearSelection();
        patternView.zoomToFit();
      }
      lastShownDesign = id;
    });
  });

  function newProject() {
    projects.newProject();
  }

  // Meshes: a round after each project change while Show mesh is on; the canvas draws them.
  $effect(() => {
    void engine.snapshot;
    meshes.update();
  });
  $effect(() => patternView.setShowMesh(meshes.show));
  $effect(() => {
    meshes.onchange = () => {
      patternView.invalidate();
      viewportView.invalidate();
    };
  });
  // The 3D view draws the placed pieces from their meshes (ticket 14): meshing runs while one is placed.
  const anyPlaced = $derived(project?.pieces.some((piece) => piece.placement) ?? false);
  $effect(() => meshes.setNeeded('3d', anyPlaced));
  // The simulation: the page's visibility, and a new cloth when the meshes or the placements
  // change. It simulates the pieces on the avatar (ticket 14), so it needs one placed.
  $effect(() => simulation.attach());
  $effect(() => {
    void meshes.status;
    void engine.snapshot;
    // A new avatar or collision field (ticket 44): the cloth is built again on it.
    void viewportView.mannequin;
    void viewportView.body;
    untrack(() => {
      try {
        simulation.sync();
      } catch (error) {
        viewportView.onerror(error);
      }
    });
  });
  const canSimulate = $derived(canMoveCamera && anyPlaced);
  /** The simulation needs a device: the GPU solver with WebGPU, the CPU solver with WebGL2 (ticket 41). */
  const canDrape = $derived(canSimulate && gpu.canSimulate);
  // The design editor (v2 ticket 04): the cloth is always on and follows each change.
  $effect(() => {
    void engine.snapshot;
    const live = screen === 'design' && canDrape;
    untrack(() => simulation.live(live));
  });
  const webgl2 = $derived(gpu.status === 'ready' && gpu.api === 'webgl2');
  // Without WebGPU (ticket 41): if the CPU is slow for this cloth, propose a larger mesh edge
  // length for the pieces on the avatar (once a page load), at most what their fabrics allow.
  let edgeProposed = false;
  $effect(() => {
    const frameMs = simulation.cpuFrameMs;
    if (frameMs === null || edgeProposed || !(frameMs > SLOW_FRAME_MS)) return;
    untrack(() => {
      const proposal = project ? proposeEdgeLength(project.pieces.filter((piece) => piece.placement), frameMs) : null;
      if (!proposal) return;
      edgeProposed = true;
      const { pieces, length } = proposal;
      toast(t('simulation.slow', { ms: Math.round(frameMs) }), {
        duration: 0,
        action: { label: t('simulation.useEdge', { length }), run: () => engine.dispatch({ type: 'setMeshEdgeLength', pieces, length }) },
      });
    });
  });
  function runSimulationCommand(run: () => void) {
    paneTab = '3d';
    run();
  }
  /** The mesh counts in the status bar: the selected pieces, or all. */
  const meshCounts = $derived(meshes.show && meshes.status ? meshes.counts(editor.selected) : null);

  /** Zoom commands of the View menu, with their shortcuts (`label`: a key of the catalogs). */
  const zoomCommands: { label: MessageKey; icon: typeof ZoomIn | undefined; shortcut: string; run: () => void }[] = [
    { label: 'zoom.in', icon: ZoomIn, shortcut: '+', run: () => patternView.zoomIn() },
    { label: 'zoom.out', icon: ZoomOut, shortcut: '−', run: () => patternView.zoomOut() },
    { label: 'zoom.fit', icon: Scan, shortcut: shiftShortcutLabel('1'), run: () => patternView.zoomToFit() },
    { label: 'zoom.actual', icon: undefined, shortcut: shiftShortcutLabel('0'), run: () => patternView.setZoom(1) },
  ];

  /** Fit map (View menu, 3D pane header): turned on, it shows the 3D pane (in tabs). */
  function toggleFitMap() {
    const on = !settings.fitMap;
    settings.setFitMap(on);
    if (on) paneTab = '3d';
  }

  /** Camera commands show the 3D pane (in tabs). */
  function runCameraCommand(command: CameraCommand) {
    paneTab = '3d';
    if (command.preset) viewportView.setView(command.preset);
    else viewportView.resetCamera();
  }

  /**
   * The keys of the design editor (v2): undo, redo and Esc (Clear selection), the camera, Mod+S.
   * Not Delete: the pieces of a design come from its template (ticket 01). Not Simulate: the cloth
   * follows each change by itself (ticket 04).
   */
  function studioKeydown(event: KeyboardEvent) {
    const deleting = event.key === 'Delete' || event.key === 'Backspace';
    if (!deleting && editor.keydown(event)) {
      event.preventDefault();
      return;
    }
    if (isModShortcut(event, 's')) {
      event.preventDefault();
      void projects.autosave.flush();
      return;
    }
    const cameraCommand = canMoveCamera ? cameraCommandFor(event) : null;
    if (cameraCommand) {
      event.preventDefault();
      if (cameraCommand.preset) viewportView.setView(cameraCommand.preset);
      else viewportView.resetCamera();
    }
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.defaultPrevented || event.repeat || isShortcutBlocked(event.target, event)) return;
    if (screen === 'home') return;
    if (screen === 'design') {
      studioKeydown(event);
      return;
    }
    // The Draw tool's keys first (Esc, Enter, Backspace while drawing), then undo, redo, delete.
    if (patternView.tools.keydown(event) || seams.keydown(event, editor.selected.length > 0) || editor.keydown(event)) {
      event.preventDefault();
      return;
    }
    // Mod+O: the Open project dialog. Mod+S: save now (autosave saves anyway; no browser dialog).
    if (isModShortcut(event, 'o') || isModShortcut(event, 's')) {
      event.preventDefault();
      if (event.key.toLowerCase() === 'o') openDialog = ready && projects.available;
      else void projects.autosave.flush();
      return;
    }
    if (isModAltCode(event, 'KeyI')) {
      event.preventDefault();
      toggleInspector();
      return;
    }
    if (isSimulateShortcut(event)) {
      event.preventDefault();
      if (canDrape || simulation.running) runSimulationCommand(() => simulation.toggle());
      return;
    }
    const cameraCommand = canMoveCamera ? cameraCommandFor(event) : null;
    if (cameraCommand) {
      event.preventDefault();
      runCameraCommand(cameraCommand);
      return;
    }
    const command = isModShortcut(event, 'n')
      ? newProject
      : isPlainKey(event, ['m', 'M']) && project
        ? () => meshes.setShow(!meshes.show)
        : !canZoom
        ? null
        : isPlainKey(event, ['+', '='])
          ? zoomCommands[0].run
          : isPlainKey(event, ['-', '_'])
            ? zoomCommands[1].run
            : isShiftDigit(event, '1')
              ? zoomCommands[2].run
              : isShiftDigit(event, '0')
                ? zoomCommands[3].run
                : null;
    if (command) {
      event.preventDefault();
      command();
    }
  }
</script>

<svelte:window {onkeydown} onpointerdown={(event) => scrubGesture(engine, event)} />

<ToileProvider theme={settings.theme} density={settings.density} locale={locale()}>
  {#if starting}<AppSplash />{/if}
  {#if screen === 'home'}
    <Home {engine} {projects} {settings} onTemplate={pickTemplate} onOpened={() => route.go('design')} inert={starting} />
  {:else if screen === 'design'}
    <Studio
      {engine}
      {gpu}
      {projects}
      {settings}
      {editor}
      {meshes}
      {patternView}
      {viewportView}
      {simulation}
      {canDrape}
      canExportModel={canSimulate}
      resetShortcut={cameraCommands[0].shortcut}
      fitShortcut={shiftShortcutLabel('1')}
      onHome={() => route.go('home')}
      onAdvanced={editPattern}
      onTemplate={pickTemplate}
      inert={starting}
    />
  {:else}
  <!-- The advanced editor: the MVP's window (v2 ticket 15). -->
  <div class="app" inert={starting}>
    <!-- One row in every window size (ticket 62): the settings are in the Settings panel. -->
    <header class={['top', narrowHeader.current && 'narrow']}>
      <IconButton icon={ChevronLeft} label={t('studio.home')} onclick={() => route.go('home')} />
      <!-- Under 600 px the brand is only for screen readers (it stays the page's heading). -->
      <h1 class={['brand', narrowHeader.current && 'tl-sr-only']}>Toile</h1>
      <div class="menus">
        <FileMenu {engine} {projects} onNewProject={newProject} viewport={viewportView} canExportGltf={canSimulate} bind:dialogOpen={openDialog} />
        <EditMenu {editor} />
        <Menu label={t('menu.view')}>
          {#snippet trigger(props)}
            <button {...props} type="button" class="tl-btn tl-btn--ghost">{t('menu.view')}</button>
          {/snippet}
          {#each zoomCommands as command (command.label)}
            <MenuItem
              label={t(command.label)}
              icon={command.icon}
              shortcut={command.shortcut}
              disabled={!canZoom}
              onSelect={command.run}
            />
          {/each}
          <MenuSeparator />
          <MenuItem
            label={t('view.showMesh')}
            shortcut="M"
            checked={meshes.show}
            disabled={!project}
            onSelect={() => meshes.setShow(!meshes.show)}
          />
          <MenuSeparator />
          <MenuItem label={t('view.fitMap')} checked={settings.fitMap} disabled={!canMoveCamera} onSelect={toggleFitMap} />
          {#each cameraCommands as command (command.label)}
            <MenuItem
              label={t(command.label)}
              shortcut={command.shortcut}
              disabled={!canMoveCamera}
              onSelect={() => runCameraCommand(command)}
            />
          {/each}
        </Menu>
        <SimulationMenu {simulation} {engine} available={canDrape} onCommand={() => (paneTab = '3d')} />
      </div>
      <HistoryButtons {editor} />
      <span class="project-name">{project?.name ?? ''}</span>
      <IconButton
        icon={PanelRight}
        label={t('inspector.show')}
        shortcut={inspectorShortcut}
        pressed={inspectorShown}
        aria-controls="app-inspector"
        onclick={toggleInspector}
      />
      <SettingsMenu {settings} persistence={projects.persistence} onExport={project ? () => projects.exportProject() : null} />
    </header>

    <div class="body">
      <nav class="rail" aria-label={t('tool.tools')}>
        <ToolRail
          {tools}
          bind:value={() => patternView.tools.tool, (id) => patternView.tools.setTool(id as ToolId)}
          label={t('tool.tools2d')}
        />
      </nav>

      <main class="panes">
        <PaneLayout bind:tab={paneTab} split={settings.split} onsplit={(split) => settings.setSplit(split)}>
          {#snippet pattern()}
            <PatternPane
              {engine}
              {gpu}
              view={patternView}
              {editor}
              {meshes}
              theme={settings.theme}
              onNewProject={newProject}
              onOpenProject={projects.available ? () => (openDialog = true) : undefined}
              fitShortcut={shiftShortcutLabel('1')}
            />
          {/snippet}
          {#snippet viewport()}
            <ViewportPane
              {engine}
              {gpu}
              {editor}
              view={viewportView}
              resetShortcut={cameraCommands[0].shortcut}
              {simulation}
              canSimulate={canDrape}
              {settings}
            />
          {/snippet}
        </PaneLayout>
      </main>

      <Inspector class="app-inspector" id="app-inspector" sheet={narrowWindow.current} open={inspectorShown}>
        <InspectorSection title={t('project.title')}>
          {#if project}
            <Prop label={t('project.name')}><span class="value">{project.name}</span></Prop>
            <Prop label={t('project.pieces')}><span class="value tl-mono">{project.pieceCount}</span></Prop>
          {:else}
            <p class="tl-muted empty">{t('project.none')}</p>
          {/if}
        </InspectorSection>
        <PiecesPanel {editor} {myFabrics} />
        <PointPanel {editor} />
        <GradingPanel {editor} {engine} view={patternView} />
        <MarksPanel {editor} />
        <DartsPanel {editor} />
        <PatternChange {editor} view={patternView} />
        <SeamsPanel {seams} sizes={project?.grading} onjoin={(seam) => editor.joinSeam(seam)} onselect={() => editor.clearSelection()} />
        <FabricPanel {editor} {engine} {myFabrics} />
        <PrintPanel {editor} {engine} />
        <ColorwaysPanel {editor} {engine} />
        <MeshPanel {editor} {engine} {meshes} />
        <PlacementPanel {editor} {engine} />
        <DesignPanel {editor} {engine} />
        <MannequinPanel {editor} {engine} />
      </Inspector>
    </div>

    <footer>
      <StatusBar state={engine.status === 'failed' ? 'error' : 'idle'} {stateLabel}>
        {#if project}
          <span class="tl-statusbar__item"><b>{formatCount(project.pieceCount)}</b> {t('status.pieces', { count: project.pieceCount })}</span>
        {/if}
        <span class="tl-statusbar__item">{t('status.tool')} <b>{toolLabel}</b></span>
        {#if patternView.view}
          <span class="tl-statusbar__item" data-testid="zoom">{t('status.zoom')} <b>{formatZoom(patternView.view.zoom)}</b></span>
        {/if}
        <PenModeStatus {input} />
        {#if webgl2}
          <!-- Ticket 40: WebGPU is the normal case, so only WebGL2 shows. -->
          <span class="tl-statusbar__item" data-testid="graphics-status">{t('status.graphics')} <b>WebGL2</b></span>
        {/if}
        <!-- Ticket 62: one short phrase per item, the numbers in the language ("1 509 đỉnh", "796 ms mỗi khung"). -->
        {#if project && meshCounts}
          <span class="tl-statusbar__item" data-testid="mesh-status">
            {#if meshCounts.meshing > 0 || meshes.stopped}
              {t('status.mesh')} <b>{t(meshes.stopped ? 'status.meshStopped' : 'status.meshing')}</b> ·
            {/if}
            <b>{formatCount(meshCounts.vertices)}</b> {t('status.vertices')} · <b>{formatCount(meshCounts.triangles)}</b> {t('status.triangles')}
            {#if meshCounts.failed > 0}· <b>{formatCount(meshCounts.failed)}</b> {t('status.notMeshed')}{/if}
          </span>
        {/if}
        {#if simulation.state !== 'off'}
          <span class="tl-statusbar__item" data-testid="simulation-status">
            {t('status.cloth')} <b>{simulation.label}</b>
            {#if simulation.state === 'running' && simulation.frameMs !== null}· <b>{formatCount(simulation.frameMs)}</b> {t('status.msPerFrame')}{/if}
            {#if simulation.vertices > 0}· <b>{formatCount(simulation.vertices)}</b> {t('status.vertices')}{/if}
          </span>
        {/if}
        {#if project}
          <span class="tl-statusbar__spacer"></span>
          <SaveStatus {projects} />
        {/if}
      </StatusBar>
    </footer>
  </div>
  {/if}
  <DetachDialog {engine} />
</ToileProvider>

<style>
  :global(html, body) {
    height: 100%;
    overflow: hidden;
    overscroll-behavior: none;
  }
  .app {
    display: grid;
    /* The header's one row must not widen the window: its menus scroll instead. */
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: auto 1fr auto;
    box-sizing: border-box;
    height: 100vh;
    height: 100dvh;
    /* viewport-fit=cover (Home Screen app): the chrome stays out of the rounded corners and the home indicator. */
    padding: env(safe-area-inset-top) env(safe-area-inset-right) env(safe-area-inset-bottom) env(safe-area-inset-left);
    background: var(--surface-app);
  }
  /* One row: the project name takes the room that is left (and is cut with an ellipsis); in a
     narrow window the menus scroll sideways and the brand goes (it stays the page's heading). */
  .top {
    display: flex;
    align-items: center;
    gap: var(--tl-gap);
    min-width: 0;
    padding: var(--space-1) var(--space-2) var(--space-1) var(--space-3);
    background: var(--surface-panel);
    border-bottom: 1px solid var(--line);
  }
  .brand {
    flex: none;
    margin: 0;
    font-size: 15px;
    line-height: 20px;
    font-weight: 600;
  }
  .menus {
    display: flex;
    flex: none;
    gap: var(--tl-gap-target);
    min-width: 0;
    max-width: 100%;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .menus::-webkit-scrollbar {
    display: none;
  }
  .menus :global(.tl-btn) {
    flex: none;
  }
  .project-name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    color: var(--ink-muted);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .narrow .menus {
    flex: 0 1 auto;
  }
  .body {
    position: relative;
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    min-height: 0;
  }
  .rail {
    display: flex;
  }
  .panes {
    display: grid;
    min-height: 0;
    min-width: 0;
  }
  .empty {
    margin: 0;
  }
  .value {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .body :global(.app-inspector) {
    overflow: auto;
  }

</style>
