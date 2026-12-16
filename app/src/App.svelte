<!--
The Toile window: menu bar, tool rail, 2D and 3D panes, inspector and status bar.
Everything on screen comes from the engine snapshot; every change goes through engine.dispatch().
-->
<script lang="ts">
  import FilePlus from '@lucide/svelte/icons/file-plus';
  import RotateCw from '@lucide/svelte/icons/rotate-cw';
  import {
    Button,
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
  import type { EngineStore } from './engine.svelte.js';
  import { isModShortcut, modShortcutLabel } from './shortcuts.js';

  let { engine }: { engine: EngineStore } = $props();

  let theme: Theme = $state('dark');

  const tools: Tool[] = [{ id: 'select', label: 'Select', icon: SelectIcon, shortcut: 'V' }];
  let tool = $state('select');
  const toolLabel = $derived(tools.find((t) => t.id === tool)?.label ?? '');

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
    engine.dispatch({ type: 'newProject' });
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.defaultPrevented || event.repeat || isShortcutBlocked(event.target)) return;
    if (isModShortcut(event, 'n')) {
      event.preventDefault();
      newProject();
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
      </div>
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
        <ToolRail {tools} bind:value={tool} label="2D tools" />
      </nav>

      <main class="panes">
        <section class="pane" aria-labelledby="pane-2d-title">
          <h2 class="pane-title" id="pane-2d-title">2D pattern</h2>
          <div class="view tl-canvas tl-surface">
            {#if engine.status === 'failed'}
              <div class="notice">
                <p>The engine stopped. Reload the page.</p>
                <Button icon={RotateCw} onclick={() => location.reload()}>Reload page</Button>
              </div>
            {:else if !project}
              <div class="notice">
                <p>Start a new project.</p>
                <Button variant="primary" icon={FilePlus} disabled={!ready} onclick={newProject}>New project</Button>
              </div>
            {:else if project.pieceCount === 0}
              <div class="notice"><p>The project has no pieces.</p></div>
            {/if}
          </div>
        </section>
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
      </Inspector>
    </div>

    <footer>
      <StatusBar state={engine.status === 'failed' ? 'error' : 'idle'} {stateLabel}>
        {#if project}
          <span class="tl-statusbar__item"><b>{project.pieceCount}</b> {project.pieceCount === 1 ? 'piece' : 'pieces'}</span>
        {/if}
        <span class="tl-statusbar__item">Tool <b>{toolLabel}</b></span>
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
  .pane-title {
    margin: 0;
    padding: var(--space-1) var(--space-3);
    font-size: 11px;
    line-height: 16px;
    font-weight: 600;
    color: var(--ink-muted);
    border-bottom: 1px solid var(--line);
  }
  .view {
    position: relative;
    display: grid;
    place-items: center;
    overflow: hidden;
  }
  .notice {
    display: grid;
    justify-items: center;
    gap: var(--space-3);
    max-width: 280px;
    margin: var(--space-4);
    padding: var(--space-4);
    text-align: center;
    background: var(--surface-raised);
    border: 1px solid var(--line);
    border-radius: var(--radius-md);
  }
  .notice p,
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
