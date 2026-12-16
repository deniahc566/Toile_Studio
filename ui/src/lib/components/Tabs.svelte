<!--
@component
Views of one thing that people switch between: Property, Fabric, Avatar. The `panel` snippet gets the
value of each tab and renders its content.
With `showAll`, there is no tab list and every panel shows (a wide window shows side by side what a
narrow one shows in tabs; the app lays the panels out). The panels stay mounted when it changes, so a
canvas in a panel keeps its state.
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
    /** Show every panel, and no tab list. */
    showAll?: boolean;
    class?: string;
  }
  let {
    items,
    value = $bindable(items[0]?.value ?? ''),
    label,
    panel,
    onchange,
    showAll = false,
    class: cls,
  }: Props = $props();

  // Without the tab list, a panel is a plain block: no tabpanel role, not hidden, not a tab stop.
  const allPanels = { role: undefined, hidden: undefined, tabindex: undefined, 'aria-labelledby': undefined };
</script>

<Tabs.Root bind:value={() => value, (v) => { value = v; onchange?.(v); }} class={cls}>
  {#if !showAll}
    <Tabs.List class="tl-tabs" aria-label={label}>
      {#each items as item (item.value)}
        <Tabs.Trigger class="tl-tab" value={item.value} disabled={item.disabled}>{item.label}</Tabs.Trigger>
      {/each}
    </Tabs.List>
  {/if}
  {#each items as item (item.value)}
    <Tabs.Content value={item.value}>
      {#snippet child({ props })}
        <div {...props} {...showAll ? allPanels : {}} class="tl-tabpanel">
          {@render panel(item.value)}
        </div>
      {/snippet}
    </Tabs.Content>
  {/each}
</Tabs.Root>
