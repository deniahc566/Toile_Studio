<!--
@component
One choice from a list that is too long for a segmented control: a fabric, a size, an avatar. Items
with a `group` show under a small heading ("My fabrics"), in the order of their first item.

Over 12 items the open list has a search field at its top (ticket 45; the design system's Select
page): Bits UI's Popover and Command, behind the same closed field. Typing keeps the items whose
name or group heading has every word, without letter case or Vietnamese marks ("lanh" finds "Vải
lanh"). The field takes the focus when a mouse or the keyboard opens the list, not a touch (no screen
keyboard until the person taps the field). In the field the arrows move, Enter chooses and Escape
closes.

`action` (ticket 62) shows the list from a button ("Add fabric", a plus icon), not a field: a
choice runs `onchange` and the button stays as it is, so it never looks like a second field.
-->
<script lang="ts">
  import { Command, Popover, Select } from 'bits-ui';
  import Check from '@lucide/svelte/icons/check';
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import Search from '@lucide/svelte/icons/search';
  import Button from './Button.svelte';
  import TextField from './TextField.svelte';
  import { getLocale, getPropContext } from '../context.js';
  import { uiText } from '../i18n.js';
  import type { IconComponent } from '../types.js';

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
    /** Open the list from a button with this label and icon (an action), not from a field. */
    action?: { label: string; icon?: IconComponent };
    class?: string;
  }
  let { items, value = $bindable(''), label, placeholder, disabled = false, onchange, action, class: cls }: Props = $props();

  /** The number of items above which the list has a search field. */
  const SEARCH_ABOVE = 12;

  const locale = getLocale();
  const uid = $props.id();
  const labelId = `${uid}-label`;
  const prop = getPropContext();
  const current = $derived(items.find((i) => i.value === value));
  const labelledBy = $derived(label ? labelId : prop?.labelId);
  const searching = $derived(items.length > SEARCH_ABOVE);
  /** The list in a popover: with a search field, or from an action button. */
  const popover = $derived(searching || action !== undefined);
  /** How the list is named: by the action's label, else by the field's label (its own, or its Prop's). */
  const naming = $derived(action ? { 'aria-label': action.label } : { 'aria-labelledby': labelledBy });
  /** The field's own attributes: a combobox with its placeholder state (an action is a plain button). */
  const fieldAttrs = $derived({ role: 'combobox', 'aria-labelledby': labelledBy, 'data-placeholder': current ? undefined : '' });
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

  /** Text without letter case and Vietnamese marks: "Vải lanh" → "vai lanh". */
  function fold(text: string): string {
    return text.normalize('NFD').replace(/\p{M}/gu, '').replace(/đ/giu, 'd').toLowerCase();
  }
  /** What the search finds in each item: its name and group heading, folded once per list. */
  const searchText = $derived(new Map(items.map((item) => [item.value, fold(`${item.label} ${item.group ?? ''}`)])));
  let words: { search: string; words: string[] } = { search: '', words: [] };
  /** Command's filter: 1 when the item has every word of the search, else 0 (hidden). */
  function filter(_value: string, search: string, keywords?: string[]): number {
    if (words.search !== search) words = { search, words: fold(search).split(/\s+/).filter(Boolean) };
    const text = keywords?.[0] ?? '';
    return words.words.every((word) => text.includes(word)) ? 1 : 0;
  }

  let open = $state(false);
  let query = $state('');
  /** The highlighted option of the open list (Command's value). */
  let highlighted = $state('');
  let command: HTMLElement | null = $state(null);
  let content: HTMLElement | null = $state(null);
  /** The pointer of the last press on the closed field: a touch does not focus the search field. */
  let pointer = 'mouse';

  function choose(next: string) {
    open = false;
    if (!action) value = next;
    onchange?.(next);
  }
</script>

{#snippet text(item: Item)}
  <span class="tl-menu__check">{#if item.value === value}<Check class="tl-icon" aria-hidden="true" />{/if}</span>
  <span class="tl-menu__text">{item.label}</span>
{/snippet}

{#snippet list()}
  <Command.Viewport class="tl-select__list" role="listbox" {...naming}>
    <Command.Empty class="tl-select__empty">{uiText(locale(), 'ui.noMatch', { query })}</Command.Empty>
    {#each groups as group (group.heading ?? '')}
      {#snippet options()}
        {#each group.items as item (item.value)}
          <Command.Item
            class="tl-menu__item"
            value={item.value}
            keywords={[searchText.get(item.value) ?? '']}
            disabled={item.disabled}
            onSelect={() => choose(item.value)}
          >
            {@render text(item)}
          </Command.Item>
        {/each}
      {/snippet}
      {#if group.heading}
        <Command.Group value={group.heading}>
          <Command.GroupHeading class="tl-menu__group">{group.heading}</Command.GroupHeading>
          <Command.GroupItems>{@render options()}</Command.GroupItems>
        </Command.Group>
      {:else}
        {@render options()}
      {/if}
    {/each}
  </Command.Viewport>
{/snippet}

{#snippet trigger()}
  <span class="tl-select__value">{current?.label ?? placeholder ?? uiText(locale(), 'ui.selectOption')}</span>
  <ChevronDown class="tl-icon" aria-hidden="true" />
{/snippet}

<div class={['tl-control', cls]}>
  {#if label}<span class="tl-label" id={labelId}>{label}</span>{/if}
  {#if popover}
    <Popover.Root
      bind:open={
        () => open,
        (next) => {
          open = next;
          if (next) [query, highlighted] = ['', value];
        }
      }
    >
      <Popover.Trigger
        {disabled}
        onpointerdowncapture={(event: PointerEvent) => (pointer = event.pointerType)}
        onkeydown={(event: KeyboardEvent) => {
          pointer = 'keyboard';
          if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
            event.preventDefault();
            open = true;
          }
        }}
      >
        {#snippet child({ props })}
          {#if action}
            <Button {...props} icon={action.icon}>{action.label}</Button>
          {:else}
            <button {...props} {...fieldAttrs} type="button" class="tl-field tl-select">{@render trigger()}</button>
          {/if}
        {/snippet}
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Content
          class="tl-menu tl-select__menu"
          {...naming}
          sideOffset={4}
          collisionPadding={8}
          bind:ref={content}
          onOpenAutoFocus={(event) => {
            // The search field after a mouse or the keyboard, the list after a touch.
            event.preventDefault();
            (pointer === 'touch' || !searching ? command : content?.querySelector('input'))?.focus();
          }}
        >
          <Command.Root class="tl-select__command" bind:value={highlighted} bind:ref={command} {filter}>
            {#if searching}<Command.Input bind:value={query} aria-label={uiText(locale(), 'ui.search')}>
              {#snippet child({ props })}
                <TextField
                  {...props}
                  bind:value={query}
                  icon={Search}
                  class="tl-select__search"
                  type="search"
                  autocomplete="off"
                  spellcheck="false"
                  placeholder={uiText(locale(), 'ui.search')}
                />
              {/snippet}
            </Command.Input>{/if}
            <!-- The viewport is the listbox (the field's aria-controls, aria-activedescendant and the
                 scrolling): axe takes a listbox that a combobox controls for keyboard access. -->
            <Command.List class="tl-select__frame">
              {#snippet child({ props })}<div {...props} role={undefined}>{@render list()}</div>{/snippet}
            </Command.List>
          </Command.Root>
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  {:else}
    <Select.Root type="single" bind:value={() => value, choose} {items} {disabled}>
      <Select.Trigger class="tl-field tl-select" aria-labelledby={labelledBy}>{@render trigger()}</Select.Trigger>
      <Select.Portal>
        <Select.Content
          class="tl-menu"
          sideOffset={4}
          collisionPadding={8}
          style="min-width: max(200px, var(--bits-select-anchor-width, 0px))"
        >
          <Select.Viewport>
            {#each groups as group (group.heading ?? '')}
              {#snippet options()}
                {#each group.items as item (item.value)}
                  <Select.Item class="tl-menu__item" value={item.value} label={item.label} disabled={item.disabled}>
                    {@render text(item)}
                  </Select.Item>
                {/each}
              {/snippet}
              {#if group.heading}
                <Select.Group>
                  <Select.GroupHeading class="tl-menu__group">{group.heading}</Select.GroupHeading>
                  {@render options()}
                </Select.Group>
              {:else}
                {@render options()}
              {/if}
            {/each}
          </Select.Viewport>
        </Select.Content>
      </Select.Portal>
    </Select.Root>
  {/if}
</div>
