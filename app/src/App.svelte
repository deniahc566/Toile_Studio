<!--
The Toile window: menu bar, tool rail, 2D and 3D panes, inspector and status bar.
Everything on screen comes from the engine snapshot; every change goes through engine.dispatch().
-->
<script lang="ts">
  import Scan from '@lucide/svelte/icons/scan';
  import ZoomIn from '@lucide/svelte/icons/zoom-in';
  import ZoomOut from '@lucide/svelte/icons/zoom-out';
  import {
    DrawIcon,
    Inspector,
    InspectorSection,
    Menu,
    MenuItem,
    Prop,
    SegmentedControl,
    SelectIcon,
    StatusBar,
    ToileProvider,
    ToolRail,
    isShortcutBlocked,
    type Theme,
    type Tool,
  } from '@toile/ui';
  import EditMenu from './EditMenu.svelte';
  import FileMenu from './FileMenu.svelte';
  import SaveStatus from './SaveStatus.svelte';
  import HistoryButtons from './HistoryButtons.svelte';
  import PatternPane from './PatternPane.svelte';
  import PiecesPanel from './PiecesPanel.svelte';
  import { Editor } from './editor.svelte.js';
  import type { EngineStore } from './engine.svelte.js';
  import type { GpuStore } from './gpu.svelte.js';
  import { PatternView } from './pattern/pattern-view.svelte.js';
  import { ProjectSession } from './projects.svelte.js';
  import type { ToolId } from './pattern/tools.svelte.js';
  import { formatZoom } from './pattern/zoom.js';
  import { isModShortcut, isPlainKey, isShiftDigit, shiftShortcutLabel } from './shortcuts.js';

  interface Props {
    engine: EngineStore;
    gpu: GpuStore;
    /** The stored projects and autosave. Without it, nothing is saved (tests). */
    projects?: ProjectSession;
  }
  let { engine, gpu, projects = new ProjectSession(engine, null) }: Props = $props();

  /** The selection and the edit commands. */
  const editor = new Editor(() => engine);
  /** The 2D view (zoom and pan) and its tools: UI state, not commands. */
  const patternView = new PatternView(editor);
  const canZoom = $derived(patternView.view !== null);

  let theme: Theme = $state('dark');

  const tools: Tool[] = [
    { id: 'select', label: 'Select', icon: SelectIcon, shortcut: 'V' },
    { id: 'draw', label: 'Draw piece', icon: DrawIcon, shortcut: 'P' },
  ];
  const toolLabel = $derived(tools.find((t) => t.id === patternView.tools.tool)?.label ?? '');

  const ready = $derived(engine.status === 'ready');
  const project = $derived(engine.snapshot?.project ?? null);
  const stateLabel = $derived(
    engine.status === 'loading'
      ? 'Engine not ready'
      : engine.status === 'failed'
        ? 'Engine stopped'
        : project
          ? 'Project open'
          : projects.restoring
            ? 'Opening project'
            : 'No project',
  );

  /** The Open project dialog (File > Open project, Mod+O). */
  let openDialog = $state(false);

  // The engine has another project (new, open, open file): the old selection and draft go.
  // (The projects prop does not change.)
  // svelte-ignore state_referenced_locally
  projects.onreplace = (reason) => {
    patternView.tools.cancel();
    editor.clearSelection();
    if (reason === 'open') patternView.zoomToFit();
  };

  function newProject() {
    projects.newProject();
  }

  /** Zoom commands of the View menu, with their shortcuts. */
  const zoomCommands = [
    { label: 'Zoom in', icon: ZoomIn, shortcut: '+', run: () => patternView.zoomIn() },
    { label: 'Zoom out', icon: ZoomOut, shortcut: '−', run: () => patternView.zoomOut() },
    { label: 'Zoom to fit', icon: Scan, shortcut: shiftShortcutLabel('1'), run: () => patternView.zoomToFit() },
    { label: 'Zoom to 100 %', icon: undefined, shortcut: shiftShortcutLabel('0'), run: () => patternView.setZoom(1) },
  ];

  function onkeydown(event: KeyboardEvent) {
    if (event.defaultPrevented || event.repeat || isShortcutBlocked(event.target)) return;
    // The Draw tool's keys first (Esc, Enter, Backspace while drawing), then undo, redo, delete.
    if (patternView.tools.keydown(event) || editor.keydown(event)) {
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
    const command = isModShortcut(event, 'n')
      ? newProject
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

<svelte:window {onkeydown} />

<ToileProvider bind:theme>
  <div class="app">
    <header class="top">
      <h1 class="brand">Toile</h1>
      <div class="menus">
        <FileMenu {engine} {projects} onNewProject={newProject} bind:dialogOpen={openDialog} />
        <EditMenu {editor} />
        <Menu label="View">
          {#snippet trigger(props)}
            <button {...props} type="button" class="tl-btn tl-btn--ghost">View</button>
          {/snippet}
          {#each zoomCommands as command (command.label)}
            <MenuItem
              label={command.label}
              icon={command.icon}
              shortcut={command.shortcut}
              disabled={!canZoom}
              onSelect={command.run}
            />
          {/each}
        </Menu>
      </div>
      <HistoryButtons {editor} />
      {#if project}<span class="project-name">{project.name}</span>{/if}
      <span class="grow"></span>
      <SegmentedControl
        label="Theme"
        bind:value={() => theme, (v) => (theme = v as Theme)}
        items={[
          { value: 'dark', label: 'Dark' },
          { value: 'light', label: 'Light' },
        ]}
      />
    </header>

    <div class="body">
      <nav class="rail" aria-label="Tools">
        <ToolRail
          {tools}
          bind:value={() => patternView.tools.tool, (id) => patternView.tools.setTool(id as ToolId)}
          label="2D tools"
        />
      </nav>

      <main class="panes">
        <PatternPane
          {engine}
          {gpu}
          view={patternView}
          {editor}
          {theme}
          onNewProject={newProject}
          fitShortcut={shiftShortcutLabel('1')}
        />
        <section class="pane" aria-labelledby="pane-3d-title">
          <h2 class="pane-title" id="pane-3d-title">3D view</h2>
          <div class="view tl-viewport tl-surface"></div>
        </section>
      </main>

      <Inspector class="app-inspector">
        <InspectorSection title="Project">
          {#if project}
            <Prop label="Name"><span class="value">{project.name}</span></Prop>
            <Prop label="Pieces"><span class="value tl-mono">{project.pieceCount}</span></Prop>
          {:else}
            <p class="tl-muted empty">No project is open.</p>
          {/if}
        </InspectorSection>
        <PiecesPanel {editor} />
      </Inspector>
    </div>

    <footer>
      <StatusBar state={engine.status === 'failed' ? 'error' : 'idle'} {stateLabel}>
        {#if project}
          <span class="tl-statusbar__item"><b>{project.pieceCount}</b> {project.pieceCount === 1 ? 'piece' : 'pieces'}</span>
        {/if}
        <span class="tl-statusbar__item">Tool <b>{toolLabel}</b></span>
        {#if patternView.view}
          <span class="tl-statusbar__item" data-testid="zoom">Zoom <b>{formatZoom(patternView.view.zoom)}</b></span>
        {/if}
        {#if project}
          <span class="tl-statusbar__spacer"></span>
          <SaveStatus {projects} />
        {/if}
      </StatusBar>
    </footer>
  </div>
</ToileProvider>

<style>
  :global(html, body) {
    height: 100%;
    overflow: hidden;
    overscroll-behavior: none;
  }
  .app {
    display: grid;
    grid-template-rows: auto 1fr auto;
    height: 100vh;
    height: 100dvh;
    background: var(--surface-app);
  }
  .top {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2) var(--space-3);
    padding: var(--space-1) var(--space-3);
    background: var(--surface-panel);
    border-bottom: 1px solid var(--line);
  }
  .brand {
    margin: 0;
    font-size: 15px;
    line-height: 20px;
    font-weight: 600;
  }
  .menus {
    display: flex;
  }
  .project-name {
    color: var(--ink-muted);
  }
  .grow {
    flex: 1;
  }
  .body {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    min-height: 0;
  }
  .rail {
    display: flex;
  }
  .panes {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 1px;
    min-height: 0;
    background: var(--line);
  }
  .pane {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    min-height: 0;
    background: var(--surface-panel);
  }
  /* The same height as the 2D pane header, which has a button (--tl-h follows the density). */
  .pane-title {
    display: flex;
    align-items: center;
    min-height: var(--tl-h);
    margin: 0;
    padding: 0 var(--space-3);
    font-size: 11px;
    line-height: 16px;
    font-weight: 600;
    color: var(--ink-muted);
    border-bottom: 1px solid var(--line);
  }
  .view {
    position: relative;
    overflow: hidden;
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

  /* Portrait or a narrow window: 2D above 3D. (Ticket 12 changes this to tabs.) */
  @media (orientation: portrait), (max-width: 959px) {
    .panes {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: repeat(2, minmax(0, 1fr));
    }
  }
  /* Very narrow window (Split View, phone): the inspector goes under the panes. */
  @media (max-width: 719px) {
    .body {
      grid-template-columns: auto minmax(0, 1fr);
      grid-template-rows: minmax(0, 1fr) auto;
    }
    .rail {
      grid-row: 1 / 3;
    }
    .body :global(.app-inspector) {
      width: auto;
      max-height: 40vh;
      border-left: 0;
      border-top: 1px solid var(--line);
    }
  }
</style>
