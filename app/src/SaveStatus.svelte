<!--
The autosave state in the status bar: "Saved", "Saving" or "Not saved". It always has the width of
the longest label, so the items after it do not move. Not a live region: it changes at each edit.
A failed save also shows a danger message.
-->
<script lang="ts">
  import type { ProjectSession } from './projects.svelte.js';

  let { projects }: { projects: ProjectSession } = $props();

  const saveState = $derived(projects.available ? projects.autosave.state : 'off');
  const label = $derived(saveState === 'saved' ? 'Saved' : saveState === 'saving' ? 'Saving' : 'Not saved');
</script>

<span class="tl-statusbar__item save" data-testid="save-state" data-state={saveState}><span>{label}</span></span>

<style>
  /* The hidden labels in the same grid cell give the width; they are not text of the page. */
  .save {
    display: inline-grid;
  }
  .save > span,
  .save::before,
  .save::after {
    grid-area: 1 / 1;
  }
  .save::before {
    content: 'Saving';
    visibility: hidden;
  }
  .save::after {
    content: 'Not saved';
    visibility: hidden;
  }
</style>
