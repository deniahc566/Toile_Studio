<!--
@component
One choice from a list that is too long for a segmented control: a fabric, a size, an avatar.
-->
<script lang="ts">
  import { Select } from 'bits-ui';
  import Check from '@lucide/svelte/icons/check';
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import { getPropContext } from '../context.js';

  interface Item {
    value: string;
    label: string;
    disabled?: boolean;
  }
  interface Props {
    items: Item[];
    value?: string;
    label?: string;
    /** Shown when nothing is selected: "Select a fabric". */
    placeholder?: string;
    disabled?: boolean;
    onchange?: (value: string) => void;
    class?: string;
  }
  let {
    items,
    value = $bindable(''),
    label,
    placeholder = 'Select an option',
    disabled = false,
    onchange,
    class: cls,
  }: Props = $props();

  const uid = $props.id();
  const labelId = `${uid}-label`;
  const prop = getPropContext();
  const current = $derived(items.find((i) => i.value === value));
  const labelledBy = $derived(label ? labelId : prop?.labelId);
</script>

<div class={['tl-control', cls]}>
  {#if label}<span class="tl-label" id={labelId}>{label}</span>{/if}
  <Select.Root
    type="single"
    bind:value={() => value, (v) => { value = v; onchange?.(v); }}
    {items}
    {disabled}
  >
    <Select.Trigger class="tl-field tl-select" aria-labelledby={labelledBy}>
      <span class="tl-select__value">{current?.label ?? placeholder}</span>
      <ChevronDown class="tl-icon" aria-hidden="true" />
    </Select.Trigger>
    <Select.Portal>
      <Select.Content
        class="tl-menu"
        sideOffset={4}
        collisionPadding={8}
        style="min-width: max(200px, var(--bits-select-anchor-width, 0px))"
      >
        <Select.Viewport>
          {#each items as item (item.value)}
            <Select.Item class="tl-menu__item" value={item.value} label={item.label} disabled={item.disabled}>
              {#snippet children({ selected })}
                <span class="tl-menu__check">
                  {#if selected}<Check class="tl-icon" aria-hidden="true" />{/if}
                </span>
                <span class="tl-menu__text">{item.label}</span>
              {/snippet}
            </Select.Item>
          {/each}
        </Select.Viewport>
      </Select.Content>
    </Select.Portal>
  </Select.Root>
</div>
