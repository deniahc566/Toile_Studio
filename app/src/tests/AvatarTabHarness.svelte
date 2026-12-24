<!-- AvatarTab in a ToileProvider: its icon buttons have tooltips (test only). -->
<script lang="ts">
  import { ToileProvider } from '@toile/ui';
  import AvatarTab from '../studio/library/AvatarTab.svelte';
  import type { EngineStore } from '../engine.svelte.js';
  import type { Mannequin } from '../generated/toile_web.js';
  import { ViewSettings } from '../viewport/view-settings.svelte.js';
  import type { PersonStatus } from '../viewport/viewport-view.svelte.js';

  interface Props {
    engine: EngineStore;
    shown?: Mannequin | null;
    measured?: Mannequin | null;
    settings?: ViewSettings;
    person?: PersonStatus;
  }
  let { engine, shown = null, measured = null, settings = new ViewSettings(null), person = 'off' }: Props = $props();
</script>

<ToileProvider toaster={false}>
  <AvatarTab {engine} {shown} {measured} {settings} {person} />
</ToileProvider>
