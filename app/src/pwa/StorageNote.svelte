<!--
In the Open project dialog (under the project list) and the Settings panel: does the browser keep
the projects on this device? "Projects are kept on this device", or a warning with "Export project"
in a calm banner (ticket 62: not a message over the canvases).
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
  /* The icon at the left of the text; Export project under the text. */
  .note {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    align-items: start;
    gap: var(--space-2) var(--space-2);
    margin-top: var(--space-3);
  }
  /* A calm banner: a line in the warning color around it, no fill (ticket 62). */
  .note[data-tone='warning'] {
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-md);
    box-shadow: inset 0 0 0 1px var(--status-warning);
  }
  p {
    margin: 0;
  }
  .note :global(.tl-btn) {
    grid-column: 2;
    justify-self: start;
  }
  .note :global(.success) {
    color: var(--status-success);
  }
  .note :global(.warning) {
    color: var(--status-warning);
  }
</style>
