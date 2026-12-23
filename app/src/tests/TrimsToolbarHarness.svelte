<!-- The toolbar in a ToileProvider: its color swatches have tooltips (test only). -->
<script lang="ts">
  import { ToileProvider } from '@toile/ui';
  import ContextToolbar from '../studio/ContextToolbar.svelte';
  import type { ToolbarSubject } from '../studio/toolbar.js';

  let { subject }: { subject: ToolbarSubject } = $props();
</script>

<ToileProvider toaster={false}>
  <ContextToolbar {subject} />
</ToileProvider>
