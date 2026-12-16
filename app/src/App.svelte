<!--
The Toile window: menu bar, tool rail, 2D and 3D panes, inspector and status bar.
Everything on screen comes from the engine snapshot; every change goes through engine.dispatch().
-->
<script lang="ts">
  import FilePlus from '@lucide/svelte/icons/file-plus';
  import Scan from '@lucide/svelte/icons/scan';
  import ZoomIn from '@lucide/svelte/icons/zoom-in';
  import ZoomOut from '@lucide/svelte/icons/zoom-out';
  import {
    DrawIcon,
    Inspector,
    InspectorSection,
    Menu,
    MenuItem,
    MenuSeparator,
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
  import HistoryButtons from './HistoryButtons.svelte';
  import PatternPane from './PatternPane.svelte';
  import PenModeStatus from './PenModeStatus.svelte';
  import PiecesPanel from './PiecesPanel.svelte';
  import { Editor } from './editor.svelte.js';
  import ViewportPane from './ViewportPane.svelte';
  import PaneLayout, { type PaneTab } from './layout/PaneLayout.svelte';
  import type { EngineStore } from './engine.svelte.js';
  import type { GpuStore } from './gpu.svelte.js';
  import { InputSession } from './input/pointer-policy.svelte.js';
  import { PatternView } from './pattern/pattern-view.svelte.js';
  import type { ToolId } from './pattern/tools.svelte.js';
  import { formatZoom } from './pattern/zoom.js';
  import { isModShortcut, isPlainKey, isShiftDigit, modShortcutLabel, shiftShortcutLabel } from './shortcuts.js';
  import { loadSampleAvatar } from './viewport/avatar.js';
  import { cameraCommandFor, cameraCommands, type CameraCommand } from './viewport/camera-commands.js';
  import { ViewportView } from './viewport/viewport-view.svelte.js';

  let { engine, gpu }: { engine: EngineStore; gpu: GpuStore } = $props();

  /** The selection and the edit commands. */
  const editor = new Editor(() => engine);
  /** Pen mode and palm rejection: one for all canvases (2D now, 3D later). */
  const input = new InputSession();
  /** The 2D view (zoom and pan) and its tools: UI state, not commands. */
  const patternView = new PatternView(editor, input);
  const canZoom = $derived(patternView.view !== null);
  /** The 3D camera: UI state, not commands. */
  const viewportView = new ViewportView(loadSampleAvatar);
  const canMoveCamera = $derived(viewportView.camera !== null);
  /** The pane that the tabs show in portrait or a narrow window. */
  let paneTab: PaneTab = $state('2d');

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
          : 'No project',
  );

  function newProject() {
    patternView.tools.cancel();
    editor.clearSelection();
    engine.dispatch({ type: 'newProject' });
  }

  /** Zoom commands of the View menu, with their shortcuts. */
  const zoomCommands = [
    { label: 'Zoom in', icon: ZoomIn, shortcut: '+', run: () => patternView.zoomIn() },
    { label: 'Zoom out', icon: ZoomOut, shortcut: '−', run: () => patternView.zoomOut() },
    { label: 'Zoom to fit', icon: Scan, shortcut: shiftShortcutLabel('1'), run: () => patternView.zoomToFit() },
    { label: 'Zoom to 100 %', icon: undefined, shortcut: shiftShortcutLabel('0'), run: () => patternView.setZoom(1) },
  ];

  /** Camera commands show the 3D pane (in tabs). */
  function runCameraCommand(command: CameraCommand) {
    paneTab = '3d';
    if (command.preset) viewportView.setView(command.preset);
    else viewportView.resetCamera();
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.defaultPrevented || event.repeat || isShortcutBlocked(event.target)) return;
    // The Draw tool's keys first (Esc, Enter, Backspace while drawing), then undo, redo, delete.
    if (patternView.tools.keydown(event) || editor.keydown(event)) {
      event.preventDefault();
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
        <Menu label="File">
          {#snippet trigger(props)}
            <button {...props} type="button" class="tl-btn tl-btn--ghost">File</button>
          {/snippet}
          <MenuItem
            label="New project"
            icon={FilePlus}
            shortcut={modShortcutLabel('N')}
            disabled={!ready}
            onSelect={newProject}
          />
        </Menu>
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
          <MenuSeparator />
          {#each cameraCommands as command (command.label)}
            <MenuItem
              label={command.label}
              shortcut={command.shortcut}
              disabled={!canMoveCamera}
              onSelect={() => runCameraCommand(command)}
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
        <PaneLayout bind:tab={paneTab}>
          {#snippet pattern()}
            <PatternPane
              {engine}
              {gpu}
              view={patternView}
              {editor}
              {theme}
              onNewProject={newProject}
              fitShortcut={shiftShortcutLabel('1')}
            />
          {/snippet}
          {#snippet viewport()}
            <ViewportPane {engine} {gpu} view={viewportView} resetShortcut={cameraCommands[0].shortcut} />
          {/snippet}
        </PaneLayout>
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
        <PenModeStatus {input} />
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
