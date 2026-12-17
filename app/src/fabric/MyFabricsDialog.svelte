<!--
Manage My fabrics (ticket 35): the list of the fabrics that the user keeps on this device. Each row
has the color, a name field (Enter or leaving the field renames the fabric), the date, and Delete.
Delete asks once: "Delete" then "Keep". A project that has a copy of the fabric keeps it. A change
here goes to storage at once (MyFabrics); it is not an undo step of a project.
-->
<script lang="ts">
  import { t } from '../i18n/i18n.svelte.js';
  import Trash from '@lucide/svelte/icons/trash-2';
  import { Button, Dialog, TextField } from '@toile/ui';
  import { fabricDate } from './my-fabrics.js';
  import type { MyFabrics } from './my-fabrics.svelte.js';
  import { formatDate } from './measure.js';

  let { open = $bindable(false), myFabrics }: { open?: boolean; myFabrics: MyFabrics } = $props();

  /** The fabric that Delete asks about. */
  let asking = $state<string | null>(null);
  /** The text in each name field, until it is renamed. */
  let names = $state<Record<string, string>>({});

  $effect(() => {
    if (open) {
      asking = null;
      names = {};
      void myFabrics.refresh();
    }
  });

  async function rename(id: string, current: string) {
    const text = (names[id] ?? current).trim();
    if (!text || text === current) {
      delete names[id];
      return;
    }
    if (await myFabrics.rename(id, text)) delete names[id];
  }

  async function remove(id: string) {
    asking = null;
    await myFabrics.remove(id);
  }
</script>

<Dialog
  bind:open
  class="my-fabrics-dialog"
  title={t('fabric.mine')}
  description={t('myFabrics.description')}
>
  {#if myFabrics.items.length === 0}
    <p class="empty">{t('myFabrics.empty')}</p>
  {:else}
    <ul class="list" data-testid="my-fabrics-list">
      {#each myFabrics.items as fabric (fabric.id)}
        <li class="row">
          <span class="chip" style:background-color={fabric.color} aria-hidden="true"></span>
          <TextField
            aria-label={t('myFabrics.nameOf', { name: fabric.name })}
            value={names[fabric.id] ?? fabric.name}
            oninput={(event) => (names[fabric.id] = event.currentTarget.value)}
            onkeydown={(event) => event.key === 'Enter' && rename(fabric.id, fabric.name)}
            onblur={() => rename(fabric.id, fabric.name)}
          />
          <span class="date tl-muted">{t(fabric.measurements ? 'myFabrics.measured' : 'myFabrics.saved', { date: formatDate(fabricDate(fabric)) })}</span>
          {#if asking === fabric.id}
            <span class="ask" role="group" aria-label={t('myFabrics.askDelete', { name: fabric.name })}>
              <Button variant="danger" onclick={() => remove(fabric.id)}>{t('common.delete')}</Button>
              <Button onclick={() => (asking = null)}>{t('common.keep')}</Button>
            </span>
          {:else}
            <Button icon={Trash} aria-label={t('myFabrics.deleteNamed', { name: fabric.name })} onclick={() => (asking = fabric.id)}>{t('common.delete')}</Button>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}

  {#snippet footer()}
    <Button variant="primary" onclick={() => (open = false)}>{t('common.close')}</Button>
  {/snippet}
</Dialog>

<style>
  :global(.my-fabrics-dialog) {
    width: min(620px, calc(100% - 32px));
  }
  .empty {
    margin: 0;
  }
  .list {
    display: grid;
    gap: var(--space-2);
    margin: 0;
    padding: 0;
    list-style: none;
    max-height: calc(100dvh - 260px);
    overflow-y: auto;
  }
  .row {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto auto;
    gap: var(--space-2);
    align-items: center;
  }
  .chip {
    width: 16px;
    height: 16px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--line);
  }
  .date {
    white-space: nowrap;
  }
  .ask {
    display: flex;
    gap: var(--tl-gap-target);
  }
  @media (max-width: 480px) {
    .row {
      grid-template-columns: auto minmax(0, 1fr) auto;
    }
    .date {
      display: none;
    }
  }
</style>
