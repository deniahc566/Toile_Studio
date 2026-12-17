<!-- FabricPanel in a ToileProvider: its color swatches have tooltips (test only). -->
<script lang="ts">
  import { ToileProvider } from '@toile/ui';
  import FabricPanel from '../FabricPanel.svelte';
  import type { Editor } from '../editor.svelte.js';
  import type { EngineStore } from '../engine.svelte.js';
  import type { MyFabrics } from '../fabric/my-fabrics.svelte.js';

  let { editor, engine, myFabrics }: { editor: Editor; engine: EngineStore; myFabrics?: MyFabrics } = $props();
</script>

<ToileProvider toaster={false}>
  <FabricPanel {editor} {engine} {myFabrics} />
</ToileProvider>
