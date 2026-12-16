<!-- MeasureFabricDialog in a ToileProvider, open, with a fixed date (test only). -->
<script lang="ts">
  import { ToileProvider } from '@toile/ui';
  import MeasureFabricDialog from '../fabric/MeasureFabricDialog.svelte';
  import type { EngineStore } from '../engine.svelte.js';

  let { engine, pieces, open = $bindable(true) }: { engine: EngineStore; pieces: number[]; open?: boolean } = $props();
</script>

<ToileProvider toaster={false}>
  <MeasureFabricDialog bind:open {engine} {pieces} today={() => '2026-12-16'} />
</ToileProvider>
