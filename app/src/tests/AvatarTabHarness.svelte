<!-- AvatarTab in a ToileProvider: its icon buttons have tooltips (test only). -->
<script lang="ts">
  import { ToileProvider } from '@toile/ui';
  import AvatarTab from '../studio/library/AvatarTab.svelte';
  import type { EngineStore } from '../engine.svelte.js';
  import type { Mannequin } from '../generated/toile_web.js';

  let { engine, shown = null, measured = null }: { engine: EngineStore; shown?: Mannequin | null; measured?: Mannequin | null } = $props();
</script>

<ToileProvider toaster={false}>
  <AvatarTab {engine} {shown} {measured} />
</ToileProvider>
