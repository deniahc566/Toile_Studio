<!--
@component
Views of one thing that people switch between: Property, Fabric, Avatar. The `panel` snippet gets the
value of each tab and renders its content.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { Tabs } from 'bits-ui';

  interface Item {
    value: string;
    label: string;
    disabled?: boolean;
  }
  interface Props {
    items: Item[];
    value?: string;
    /** Accessible name of the tab list. */
    label: string;
    panel: Snippet<[string]>;
    onchange?: (value: string) => void;
    class?: string;
  }
  let { items, value = $bindable(items[0]?.value ?? ''), label, panel, onchange, class: cls }: Props = $props();
</script>

<Tabs.Root bind:value={() => value, (v) => { value = v; onchange?.(v); }} class={cls}>
  <Tabs.List class="tl-tabs" aria-label={label}>
    {#each items as item (item.value)}
      <Tabs.Trigger class="tl-tab" value={item.value} disabled={item.disabled}>{item.label}</Tabs.Trigger>
    {/each}
  </Tabs.List>
  {#each items as item (item.value)}
    <Tabs.Content class="tl-tabpanel" value={item.value}>
      {@render panel(item.value)}
    </Tabs.Content>
  {/each}
</Tabs.Root>
