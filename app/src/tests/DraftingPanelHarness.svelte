<!-- DraftingPanel in a ToileProvider: its Close button has a tooltip (test only). -->
<script lang="ts">
  import { ToileProvider } from '@toile/ui';
  import DraftingPanel from '../drafting/DraftingPanel.svelte';
  import type { EngineStore } from '../engine.svelte.js';
  import type { PatternView } from '../pattern/pattern-view.svelte.js';

  let { engine, patternView, onclose }: { engine: EngineStore; patternView: PatternView; onclose: () => void } = $props();
</script>

<ToileProvider toaster={false}>
  <DraftingPanel {engine} {patternView} {onclose} />
</ToileProvider>
