<!-- PrintPanel and ColorwaysPanel in a ToileProvider: their icon buttons have tooltips (test only). -->
<script lang="ts">
  import { ToileProvider } from '@toile/ui';
  import PrintPanel from '../look/PrintPanel.svelte';
  import ColorwaysPanel from '../look/ColorwaysPanel.svelte';
  import type { Editor } from '../editor.svelte.js';
  import type { EngineStore } from '../engine.svelte.js';

  let { editor, engine }: { editor: Editor; engine: EngineStore } = $props();
</script>

<ToileProvider toaster={false}>
  <PrintPanel {editor} {engine} />
  <ColorwaysPanel {editor} {engine} />
</ToileProvider>
