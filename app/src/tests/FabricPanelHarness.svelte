<!-- FabricPanel in a ToileProvider: its color swatches have tooltips (test only). -->
<script lang="ts">
  import { ToileProvider } from '@toile/ui';
  import FabricPanel from '../FabricPanel.svelte';
  import type { Editor } from '../editor.svelte.js';
  import type { EngineStore } from '../engine.svelte.js';

  let { editor, engine }: { editor: Editor; engine: EngineStore } = $props();
</script>

<ToileProvider toaster={false}>
  <FabricPanel {editor} {engine} />
</ToileProvider>
