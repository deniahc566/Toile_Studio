<!--
The autosave state in the status bar: "Saved", "Save in progress" or "Not saved". It always has the width of
the longest label, so the items after it do not move. Not a live region: it changes at each edit.
A failed save also shows a danger message.
-->
<script lang="ts">
  import type { ProjectSession } from './projects.svelte.js';
  import { t } from './i18n/i18n.svelte.js';

  let { projects }: { projects: ProjectSession } = $props();

  const saveState = $derived(projects.available ? projects.autosave.state : 'off');
  const label = $derived(t(saveState === 'saved' ? 'save.saved' : saveState === 'saving' ? 'save.saving' : 'save.notSaved'));
</script>

<span
  class="tl-statusbar__item save"
  data-testid="save-state"
  data-state={saveState}
  data-saving={t('save.saving')}
  data-not-saved={t('save.notSaved')}><span>{label}</span></span
>

<style>
  /* The hidden labels in the same grid cell give the width (in the language in use); they are not text of the page. */
  .save {
    display: inline-grid;
  }
  .save > span,
  .save::before,
  .save::after {
    grid-area: 1 / 1;
  }
  .save::before {
    content: attr(data-saving);
    visibility: hidden;
  }
  .save::after {
    content: attr(data-not-saved);
    visibility: hidden;
  }
</style>
