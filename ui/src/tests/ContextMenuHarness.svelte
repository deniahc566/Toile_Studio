<!-- Test wrapper: a ContextMenu area with one item. -->
<script lang="ts">
  import ToileProvider from '../lib/components/ToileProvider.svelte';
  import ContextMenu from '../lib/components/ContextMenu.svelte';
  import MenuItem from '../lib/components/MenuItem.svelte';

  let { longPress = true, opened = () => {} }: { longPress?: boolean; opened?: () => void } = $props();
  let open = $state(false);
  $effect(() => {
    if (open) opened();
  });
</script>

<ToileProvider toaster={false}>
  <ContextMenu bind:open {longPress}>
    <div data-testid="area" style="width: 200px; height: 100px">Area</div>
    {#snippet menu()}
      <MenuItem label="Delete piece" />
    {/snippet}
  </ContextMenu>
</ToileProvider>
