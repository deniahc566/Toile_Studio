<!--
@component
One choice from two to five options that are always visible: "2D | 3D | Both". There is always one
choice; a click on the current choice does not clear it.
-->
<script lang="ts">
  import { ToggleGroup } from 'bits-ui';
  import type { IconComponent } from '../types.js';

  interface Item {
    value: string;
    label: string;
    icon?: IconComponent;
    /** Show the icon only. The label is then the accessible name. */
    iconOnly?: boolean;
    disabled?: boolean;
  }
  interface Props {
    items: Item[];
    value?: string;
    /** Accessible name of the group: "View". */
    label: string;
    disabled?: boolean;
    onchange?: (value: string) => void;
    class?: string;
  }
  let { items, value = $bindable(items[0]?.value ?? ''), label, disabled = false, onchange, class: cls }: Props = $props();

  function choose(next: string) {
    if (!next || next === value) return;
    value = next;
    onchange?.(next);
  }
</script>

<ToggleGroup.Root
  type="single"
  bind:value={() => value, choose}
  {disabled}
  aria-label={label}
  class={['tl-seg', cls]}
>
  {#each items as item (item.value)}
    <ToggleGroup.Item
      value={item.value}
      disabled={item.disabled}
      class="tl-seg__item"
      aria-label={item.iconOnly ? item.label : undefined}
    >
      {#if item.icon}<item.icon class="tl-icon" aria-hidden="true" />{/if}
      {#if !item.iconOnly}{item.label}{/if}
    </ToggleGroup.Item>
  {/each}
</ToggleGroup.Root>
