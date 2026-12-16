<!--
The File menu: New project, Open project (the dialog of the projects on this device), Open file
(a .toile file from the file picker), Open sample (a copy of the sample bodice, ticket 16), Export
project (share sheet on iPad, else a download).
App.svelte has the keys (Mod+N, Mod+O); `dialogOpen` is bindable for Mod+O.
-->
<script lang="ts">
  import FilePlus from '@lucide/svelte/icons/file-plus';
  import FileUp from '@lucide/svelte/icons/file-up';
  import FolderOpen from '@lucide/svelte/icons/folder-open';
  import Share from '@lucide/svelte/icons/share';
  import Shirt from '@lucide/svelte/icons/shirt';
  import { Menu, MenuItem, MenuSeparator } from '@toile/ui';
  import OpenProjectDialog from './OpenProjectDialog.svelte';
  import type { EngineStore } from './engine.svelte.js';
  import { exportFile } from './export.js';
  import type { ProjectSession } from './projects.svelte.js';
  import { modShortcutLabel } from './shortcuts.js';

  interface Props {
    engine: EngineStore;
    projects: ProjectSession;
    onNewProject: () => void;
    dialogOpen?: boolean;
  }
  let { engine, projects, onNewProject, dialogOpen = $bindable(false) }: Props = $props();

  const ready = $derived(engine.status === 'ready');
  const project = $derived(engine.snapshot?.project ?? null);

  let input: HTMLInputElement | undefined = $state();

  /** Opens the file picker. Call it from a click or a key (the browser needs that). */
  function openFile() {
    input?.click();
  }

  async function onFileChange() {
    const file = input?.files?.[0];
    if (input) input.value = '';
    if (!file) return;
    dialogOpen = false;
    await projects.openFile(file);
  }

  function exportProject() {
    const bytes = engine.save();
    if (bytes && project) void exportFile(bytes, project.name);
  }
</script>

<Menu label="File">
  {#snippet trigger(props)}
    <button {...props} type="button" class="tl-btn tl-btn--ghost">File</button>
  {/snippet}
  <MenuItem label="New project" icon={FilePlus} shortcut={modShortcutLabel('N')} disabled={!ready} onSelect={onNewProject} />
  <MenuItem
    label="Open project"
    icon={FolderOpen}
    shortcut={modShortcutLabel('O')}
    disabled={!ready || !projects.available}
    onSelect={() => (dialogOpen = true)}
  />
  <MenuItem label="Open file" icon={FileUp} disabled={!ready} onSelect={openFile} />
  <MenuItem label="Open sample" icon={Shirt} disabled={!ready} onSelect={() => projects.openSample('bodice')} />
  <MenuSeparator />
  <MenuItem label="Export project" icon={Share} disabled={!ready || !project} onSelect={exportProject} />
</Menu>

<!-- The file picker (the Files app and iCloud Drive on iPad). -->
<input bind:this={input} type="file" accept=".toile" hidden onchange={onFileChange} data-testid="open-file-input" />

<OpenProjectDialog bind:open={dialogOpen} {projects} onOpenFile={openFile} />
