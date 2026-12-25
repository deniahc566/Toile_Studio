<!-- GradingPanel in a ToileProvider: its icon buttons have tooltips (test only). -->
<script lang="ts">
  import { ToileProvider } from '@toile/ui';
  import type { Editor } from '../editor.svelte.js';
  import type { EngineStore } from '../engine.svelte.js';
  import GradingPanel from '../grade/GradingPanel.svelte';
  import type { PatternView } from '../pattern/pattern-view.svelte.js';

  let { editor, engine, view }: { editor: Editor; engine: EngineStore; view: PatternView } = $props();
</script>

<ToileProvider toaster={false}>
  <GradingPanel {editor} {engine} {view} />
</ToileProvider>
