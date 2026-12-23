<!-- The strip with the engine's designs, as the design editor gives them, in a ToileProvider (DesignStrip.test.ts). -->
<script lang="ts">
  import { ToileProvider } from '@toile/ui';
  import type { EngineStore } from '../engine.svelte.js';
  import DesignStrip from '../studio/DesignStrip.svelte';

  let { engine }: { engine: EngineStore } = $props();
</script>

<ToileProvider toaster={false}>
  <DesignStrip {engine} designs={engine.snapshot?.project?.designs ?? []} name={engine.snapshot?.project?.name ?? ''} />
</ToileProvider>
