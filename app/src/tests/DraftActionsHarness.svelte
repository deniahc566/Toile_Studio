<!-- The draft overlay in a ToileProvider: its buttons have tooltips (test only). -->
<script lang="ts">
  import { ToileProvider } from '@toile/ui';
  import DraftActions from '../pattern/DraftActions.svelte';
  import type { Tools } from '../pattern/tools.svelte.js';

  let { tools, onfocuslost }: { tools: Tools; onfocuslost?: () => void } = $props();
</script>

<ToileProvider toaster={false}>
  <DraftActions {tools} {onfocuslost} />
</ToileProvider>
