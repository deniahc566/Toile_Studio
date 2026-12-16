<!-- Test wrapper: Tabs with a field in each panel, and a switch between tabs and all panels. -->
<script lang="ts">
  import Tabs from '../lib/components/Tabs.svelte';

  let { showAll = false }: { showAll?: boolean } = $props();
  let value = $state('2d');
</script>

<Tabs
  label="Views"
  bind:value
  {showAll}
  items={[
    { value: '2d', label: '2D' },
    { value: '3d', label: '3D' },
  ]}
>
  {#snippet panel(tab)}
    <input aria-label="Field {tab}" />
  {/snippet}
</Tabs>
