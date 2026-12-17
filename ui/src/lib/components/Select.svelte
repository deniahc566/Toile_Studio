<!--
@component
One choice from a list that is too long for a segmented control: a fabric, a size, an avatar. Items
with a `group` show under a small heading ("My fabrics"), in the order of their first item.
-->
<script lang="ts">
  import { Select } from 'bits-ui';
  import Check from '@lucide/svelte/icons/check';
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import { getLocale, getPropContext } from '../context.js';
  import { uiText } from '../i18n.js';

  interface Item {
    value: string;
    label: string;
    disabled?: boolean;
    /** The heading of the item's group. Items without a group come first, with no heading. */
    group?: string;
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
    placeholder,
    disabled = false,
    onchange,
    class: cls,
  }: Props = $props();

  const locale = getLocale();
  const uid = $props.id();
  const labelId = `${uid}-label`;
  const prop = getPropContext();
  const current = $derived(items.find((i) => i.value === value));
  const labelledBy = $derived(label ? labelId : prop?.labelId);
  /** The items without a group, then each group. */
  const groups = $derived.by(() => {
    const list: { heading?: string; items: Item[] }[] = [{ items: [] }];
    for (const item of items) {
      let group = list.find((g) => g.heading === item.group);
      if (!group) list.push((group = { heading: item.group, items: [] }));
      group.items.push(item);
    }
    return list.filter((g) => g.items.length > 0);
  });
</script>

{#snippet option(item: Item)}
  <Select.Item class="tl-menu__item" value={item.value} label={item.label} disabled={item.disabled}>
    {#snippet children({ selected })}
      <span class="tl-menu__check">
        {#if selected}<Check class="tl-icon" aria-hidden="true" />{/if}
      </span>
      <span class="tl-menu__text">{item.label}</span>
    {/snippet}
  </Select.Item>
{/snippet}

<div class={['tl-control', cls]}>
  {#if label}<span class="tl-label" id={labelId}>{label}</span>{/if}
  <Select.Root
    type="single"
    bind:value={() => value, (v) => { value = v; onchange?.(v); }}
    {items}
    {disabled}
  >
    <Select.Trigger class="tl-field tl-select" aria-labelledby={labelledBy}>
      <span class="tl-select__value">{current?.label ?? placeholder ?? uiText(locale(), 'ui.selectOption')}</span>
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
          {#each groups as group (group.heading ?? '')}
            {#if group.heading}
              <Select.Group>
                <Select.GroupHeading class="tl-menu__group">{group.heading}</Select.GroupHeading>
                {#each group.items as item (item.value)}{@render option(item)}{/each}
              </Select.Group>
            {:else}
              {#each group.items as item (item.value)}{@render option(item)}{/each}
            {/if}
          {/each}
        </Select.Viewport>
      </Select.Content>
    </Select.Portal>
  </Select.Root>
</div>
