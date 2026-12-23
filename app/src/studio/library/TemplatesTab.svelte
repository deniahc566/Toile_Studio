<!--
The Templates tab of the library: the template cards (as on the home screen). A card starts a new
design in a new project; the design that is open now stays in its project.
-->
<script lang="ts">
  import { t } from '../../i18n/i18n.svelte.js';
  import TemplateCards from '../../home/TemplateCards.svelte';
  import type { TemplateCard } from '../../home/templates.js';

  let { onpick, disabled = false }: { onpick: (card: TemplateCard) => void; disabled?: boolean } = $props();
</script>

<p class="hint">{t('library.templatesHint')}</p>
<TemplateCards compact label={t('library.templates')} {disabled} {onpick} />

<style>
  .hint {
    margin: 0 0 var(--space-3);
    color: var(--ink-muted);
  }
</style>
