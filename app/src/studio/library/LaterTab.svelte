<!--
A library tab whose content comes in a later ticket (v2, ticket 03): a motif and one or two plain
sentences that say what comes and what to do now. It is an empty state, so the panel stays calm.
-->
<script lang="ts">
  import { Motif, type MotifName } from '@toile/ui';
  import type { Snippet } from 'svelte';

  let { motif, text, children }: { motif: MotifName; text: string; children?: Snippet } = $props();
</script>

<div class="later">
  <Motif name={motif} class="art" />
  <p class="text">{text}</p>
  {@render children?.()}
</div>

<style>
  .later {
    display: grid;
    justify-items: center;
    gap: var(--space-3);
    padding: var(--space-6) var(--space-2);
    text-align: center;
  }
  .later :global(.art) {
    width: 56px;
  }
  .text {
    max-width: 30ch;
    margin: 0;
    color: var(--ink-muted);
  }
</style>
