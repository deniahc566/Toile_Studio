<!--
The Prints tab of the library (v2 ticket 11): the print and the logos of the selected part
(PrintPanel: upload a print, its repeat width, angle and offset; logos and their place). Without a
selection it says to select a part first.
-->
<script lang="ts">
  import type { Editor } from '../../editor.svelte.js';
  import type { EngineStore } from '../../engine.svelte.js';
  import { t } from '../../i18n/i18n.svelte.js';
  import PrintPanel from '../../look/PrintPanel.svelte';

  let { editor, engine }: { editor: Editor; engine: EngineStore } = $props();
</script>

{#if editor.selectedPieces.length === 0}
  <p class="note">{t('library.printsSelect')}</p>
{/if}
<PrintPanel {editor} {engine} />

<style>
  .note {
    margin: 0;
    color: var(--ink-muted);
  }
</style>
