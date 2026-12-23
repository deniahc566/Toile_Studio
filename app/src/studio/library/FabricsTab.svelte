<!--
The Fabrics tab of the library (v2 ticket 11): the colorways of the project (ColorwaysPanel). The 3D
view shows each fabric's look (weave or knit, sheen); the toolbar's Fabric option changes the fabric
of the selected part. The colorways move to the design when ticket 01's design exists.
-->
<script lang="ts">
  import type { Editor } from '../../editor.svelte.js';
  import type { EngineStore } from '../../engine.svelte.js';
  import { t } from '../../i18n/i18n.svelte.js';
  import ColorwaysPanel from '../../look/ColorwaysPanel.svelte';

  let { editor, engine }: { editor: Editor; engine: EngineStore } = $props();
</script>

<p class="note">{t('library.fabricsNote')}</p>
<ColorwaysPanel {editor} {engine} />

<style>
  .note {
    margin: 0 0 var(--space-2);
    color: var(--ink-muted);
  }
</style>
