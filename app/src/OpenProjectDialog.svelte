<!--
The Open project dialog: the projects on this device (name, last save), with Open, Rename and
Delete, and "Open file" for a .toile file (the Files app and iCloud Drive on iPad).
-->
<script lang="ts">
  import FileUp from '@lucide/svelte/icons/file-up';
  import Pencil from '@lucide/svelte/icons/pencil';
  import Trash2 from '@lucide/svelte/icons/trash-2';
  import { Button, ConfirmDialog, Dialog, IconButton, TextField } from '@toile/ui';
  import type { ProjectInfo, ProjectSession } from './projects.svelte.js';
  import StorageNote from './pwa/StorageNote.svelte';

  interface Props {
    open?: boolean;
    projects: ProjectSession;
    /** Opens the file picker. */
    onOpenFile: () => void;
  }
  let { open = $bindable(false), projects, onOpenFile }: Props = $props();

  const time = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'short' });

  $effect(() => {
    if (open) void projects.refresh();
  });

  let renaming: ProjectInfo | null = $state(null);
  let renameOpen = $state(false);
  let newName = $state('');
  let nameError = $state('');

  let deleting: ProjectInfo | null = $state(null);
  let deleteOpen = $state(false);

  async function openProject(info: ProjectInfo) {
    if (await projects.open(info.id)) open = false;
  }

  function startRename(info: ProjectInfo) {
    renaming = info;
    newName = info.name;
    nameError = '';
    renameOpen = true;
  }

  async function rename(event?: Event) {
    event?.preventDefault();
    if (!renaming) return;
    if (!newName.trim()) {
      nameError = 'The name is empty. Type a name.';
      return;
    }
    if (await projects.rename(renaming.id, newName)) renameOpen = false;
  }

  function startDelete(info: ProjectInfo) {
    deleting = info;
    deleteOpen = true;
  }
</script>

<Dialog bind:open title="Open project" description="Select a project on this device, or open a .toile file.">
  {#if projects.projects.length > 0}
    <ul class="projects" aria-label="Projects on this device">
      {#each projects.projects as info (info.id)}
        {@const isOpen = info.id === projects.current?.id}
        <li class="row" aria-current={isOpen ? 'true' : undefined}>
          <button type="button" class="open tl-focusable" onclick={() => openProject(info)}>
            <span class="name">{info.name}</span>
            <span class="time">{isOpen ? 'Open now · ' : ''}{time.format(info.modified)}</span>
          </button>
          <IconButton icon={Pencil} label="Rename project" onclick={() => startRename(info)} />
          <IconButton icon={Trash2} label="Delete project" onclick={() => startDelete(info)} />
        </li>
      {/each}
    </ul>
  {:else}
    <p class="empty">No projects are on this device.</p>
  {/if}
  {#if projects.persistence}
    <StorageNote persistence={projects.persistence} onExport={projects.current ? () => projects.exportProject() : null} />
  {/if}
  {#snippet footer()}
    <Button onclick={() => (open = false)}>Close</Button>
    <Button variant="primary" icon={FileUp} onclick={onOpenFile}>Open file</Button>
  {/snippet}
</Dialog>

<Dialog bind:open={renameOpen} title="Rename project">
  <form id="rename-project" onsubmit={rename}>
    <TextField label="Name" bind:value={newName} error={nameError || undefined} autocomplete="off" />
  </form>
  {#snippet footer()}
    <Button onclick={() => (renameOpen = false)}>Cancel</Button>
    <Button variant="primary" type="submit" form="rename-project">Rename project</Button>
  {/snippet}
</Dialog>

<ConfirmDialog
  bind:open={deleteOpen}
  title="Delete the project"
  description={`Toile deletes "${deleting?.name ?? ''}" from this device. You cannot undo this.`}
  confirmLabel="Delete project"
  onconfirm={() => {
    if (deleting) void projects.remove(deleting.id);
  }}
/>

<style>
  .projects {
    display: grid;
    max-height: min(50vh, 360px);
    margin: 0;
    padding: 0;
    overflow: auto;
    list-style: none;
    border: 1px solid var(--line);
    border-radius: var(--radius-md);
  }
  .row {
    display: flex;
    align-items: center;
    gap: var(--space-1);
    padding-right: var(--space-1);
  }
  .row + .row {
    border-top: 1px solid var(--line);
  }
  .row[aria-current='true'] {
    background: var(--surface-control);
  }
  .open {
    flex: 1;
    display: grid;
    min-width: 0;
    min-height: var(--tl-h);
    padding: var(--space-2) var(--space-3);
    font: inherit;
    color: inherit;
    text-align: left;
    background: none;
    border: 0;
    border-radius: var(--radius-md);
    cursor: pointer;
  }
  .open:hover {
    background: var(--surface-control-hover);
  }
  /* Inside the list: the focus ring of tl-focusable goes in, so the scroll box does not cut it. */
  .open:focus-visible {
    outline-offset: calc(-1 * var(--stroke-focus));
  }
  .name {
    overflow: hidden;
    font-weight: 500;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .time {
    font-size: 11px;
    line-height: 16px;
    color: var(--ink-muted);
  }
  .empty {
    margin: 0;
    color: var(--ink-muted);
  }
</style>
