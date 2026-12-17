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

<!-- The other labels (in the language in use) give the width, hidden: `tl-steady`; they are not text of the page. -->
<span
  class="tl-statusbar__item tl-steady"
  data-testid="save-state"
  data-state={saveState}
  data-alt1={t('save.saving')}
  data-alt2={t('save.notSaved')}><span>{label}</span></span
>
