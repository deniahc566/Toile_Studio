<!--
Under the project list of the Open project dialog: does the browser keep the projects on this
device? "Projects are kept on this device", or a warning with "Export project".
-->
<script lang="ts">
  import { t } from '../i18n/i18n.svelte.js';
  import CircleCheck from '@lucide/svelte/icons/circle-check';
  import Share from '@lucide/svelte/icons/share';
  import TriangleAlert from '@lucide/svelte/icons/triangle-exclamation-point';
  import { Button } from '@toile/ui';
  import type { StoragePersistence } from './persistence.svelte.js';

  interface Props {
    persistence: StoragePersistence;
    /** Exports the open project. Null if no project is open. */
    onExport: (() => void) | null;
  }
  let { persistence, onExport }: Props = $props();

  $effect(() => {
    void persistence.check();
  });

  const message = $derived(persistence.message);
</script>

{#if message}
  <div class="note" data-testid="storage-note" data-tone={message.tone}>
    {#if message.tone === 'success'}
      <CircleCheck class="tl-icon success" aria-hidden="true" />
    {:else}
      <TriangleAlert class="tl-icon warning" aria-hidden="true" />
    {/if}
    <p>{message.text}</p>
    {#if message.tone === 'warning' && onExport}
      <Button icon={Share} onclick={onExport}>{t('file.exportProject')}</Button>
    {/if}
  </div>
{/if}

<style>
  .note {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2) var(--space-3);
    margin-top: var(--space-3);
  }
  p {
    flex: 1 1 16em;
    margin: 0;
  }
  .note :global(.success) {
    color: var(--status-success);
  }
  .note :global(.warning) {
    color: var(--status-warning);
  }
</style>
