<!-- Test wrapper: a TreeList with a swatch and a context menu that has a submenu. -->
<script lang="ts">
  import ToileProvider from '../lib/components/ToileProvider.svelte';
  import TreeList from '../lib/components/TreeList.svelte';
  import MenuItem from '../lib/components/MenuItem.svelte';
  import MenuSub from '../lib/components/MenuSub.svelte';

  let { picked = () => {} }: { picked?: (ids: string[], name: string) => void } = $props();
  let selected = $state<string[]>([]);
  const items = [
    { id: 'a', label: 'Front', swatch: { color: '#34425e', name: 'Denim' } },
    { id: 'b', label: 'Back', swatch: { color: '#f3f1ea', name: 'Cotton poplin' } },
    { id: 'c', label: 'Sleeve' },
  ];
</script>

<ToileProvider toaster={false}>
  <TreeList {items} label="Pieces" bind:selected>
    {#snippet menu(ids)}
      <MenuSub label="Fabric">
        <MenuItem label="Denim" swatch="#34425e" onSelect={() => picked(ids, 'Denim')} />
        <MenuItem label="Linen" onSelect={() => picked(ids, 'Linen')} />
      </MenuSub>
    {/snippet}
  </TreeList>
</ToileProvider>
