<!--
@component
One choice from a list that is too long for a segmented control: a fabric, a size, an avatar. Items
with a `group` show under a small heading ("My fabrics"), in the order of their first item.

Over 12 items, a search field sits at the top of the open list (ticket 45; the design system's
Select page). Typing keeps the items whose name or group heading has the text (letter case and
Vietnamese marks do not count: "lanh" finds "Vải lanh"). The field takes the focus when the list
opens from a mouse or the keyboard, not from a touch (no screen keyboard until the person taps the
field). The arrows, Home, End, Page Up, Page Down and Enter in the field move in the list and
choose, as on the closed field; Escape closes the list.
-->
<script lang="ts">
  import { Select } from 'bits-ui';
  import { tick } from 'svelte';
  import Check from '@lucide/svelte/icons/check';
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import Search from '@lucide/svelte/icons/search';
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
    /** A search field at the top of the open list. Default: more than 12 items. */
    search?: boolean;
    onchange?: (value: string) => void;
    class?: string;
  }
  let {
    items,
    value = $bindable(''),
    label,
    placeholder,
    disabled = false,
    search,
    onchange,
    class: cls,
  }: Props = $props();

  /** The number of items above which the list has a search field. */
  const SEARCH_ABOVE = 12;

  const locale = getLocale();
  const uid = $props.id();
  const labelId = `${uid}-label`;
  const prop = getPropContext();
  const current = $derived(items.find((i) => i.value === value));
  const labelledBy = $derived(label ? labelId : prop?.labelId);
  const searching = $derived(search ?? items.length > SEARCH_ABOVE);

  let open = $state(false);
  let query = $state('');
  let trigger: HTMLElement | null = $state(null);
  let field: HTMLInputElement | null = $state(null);
  /** The option that the arrows reached, for the field's `aria-activedescendant`. */
  let active: string | undefined = $state(undefined);
  /** The pointer of the last press on the closed field: a touch does not focus the search field. */
  let pointer = 'mouse';

  /** Text without letter case and Vietnamese marks: "Vải lanh" → "vai lanh". */
  function fold(text: string): string {
    return text.normalize('NFD').replace(/\p{M}/gu, '').replace(/đ/giu, 'd').toLowerCase();
  }
  const shown = $derived.by(() => {
    const words = fold(query).split(/\s+/).filter(Boolean);
    if (!searching || words.length === 0) return items;
    return items.filter((item) => {
      const text = fold(`${item.label} ${item.group ?? ''}`);
      return words.every((word) => text.includes(word));
    });
  });
  /** The items without a group, then each group. */
  const groups = $derived.by(() => {
    const list: { heading?: string; items: Item[] }[] = [{ items: [] }];
    for (const item of shown) {
      let group = list.find((g) => g.heading === item.group);
      if (!group) list.push((group = { heading: item.group, items: [] }));
      group.items.push(item);
    }
    return list.filter((g) => g.items.length > 0);
  });

  let listbox: HTMLElement | null = $state(null);

  /**
   * Scrolls the list to the highlighted option. With a search field the listbox itself scrolls,
   * not a Bits UI viewport: axe takes a listbox that a combobox controls for keyboard access,
   * not a scrolling viewport inside it.
   */
  function reveal() {
    const node = listbox?.querySelector<HTMLElement>('[data-highlighted]');
    if (!listbox || !node) return;
    const [list, item] = [listbox.getBoundingClientRect(), node.getBoundingClientRect()];
    if (item.top < list.top) listbox.scrollTop -= list.top - item.top;
    else if (item.bottom > list.bottom) listbox.scrollTop += item.bottom - list.bottom;
  }

  /** Sends a key to the closed field, where Bits UI moves the highlight and chooses. */
  function press(key: string) {
    trigger?.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }));
    active = trigger?.getAttribute('aria-activedescendant') ?? undefined;
    reveal();
  }

  /** The search field takes the focus (not after a touch: no screen keyboard until a tap). */
  function focusField() {
    if (open && searching && pointer !== 'touch') field?.focus();
  }

  const KEYS = new Set(['ArrowDown', 'ArrowUp', 'Home', 'End', 'PageDown', 'PageUp', 'Enter']);
  function onFieldKeydown(event: KeyboardEvent) {
    if (!KEYS.has(event.key) || event.isComposing) return;
    event.preventDefault();
    press(event.key);
    if (event.key === 'Enter') trigger?.focus();
  }

  async function onQuery() {
    await tick();
    // The first item that is left gets the highlight, so Enter takes it.
    press('Home');
  }

  async function onOpenChange(next: boolean) {
    open = next;
    if (next) {
      query = '';
      active = undefined;
      await tick();
      focusField();
    } else if (document.activeElement === field) {
      trigger?.focus();
    }
  }

  /** A press in the search field (or between it and the options) is in the list, not outside it. */
  function onInteractOutside(event: Event) {
    const menu = field?.closest('.tl-select__menu');
    if (menu && event.target instanceof Node && menu.contains(event.target)) event.preventDefault();
  }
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

{#snippet options()}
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
{/snippet}

<div class={['tl-control', cls]}>
  {#if label}<span class="tl-label" id={labelId}>{label}</span>{/if}
  <Select.Root
    type="single"
    bind:value={() => value, (v) => { value = v; onchange?.(v); }}
    bind:open={() => open, onOpenChange}
    {items}
    {disabled}
  >
    <Select.Trigger
      class="tl-field tl-select"
      aria-labelledby={labelledBy}
      bind:ref={trigger}
      onpointerdowncapture={(event: PointerEvent) => (pointer = event.pointerType)}
      onkeydowncapture={() => {
        pointer = 'keyboard';
        if (searching) requestAnimationFrame(reveal);
      }}
      onclick={() => setTimeout(focusField)}
    >
      <span class="tl-select__value">{current?.label ?? placeholder ?? uiText(locale(), 'ui.selectOption')}</span>
      <ChevronDown class="tl-icon" aria-hidden="true" />
    </Select.Trigger>
    <Select.Portal>
      {#if searching}
        <Select.Content sideOffset={4} collisionPadding={8} {onInteractOutside}>
          {#snippet child({ props, wrapperProps })}
            <div {...wrapperProps}>
              <div class="tl-menu tl-select__menu">
                <div class="tl-field tl-select__search">
                  <Search class="tl-icon" aria-hidden="true" />
                  <input
                    bind:this={field}
                    bind:value={query}
                    type="search"
                    autocomplete="off"
                    spellcheck="false"
                    aria-label={uiText(locale(), 'ui.search')}
                    placeholder={uiText(locale(), 'ui.search')}
                    aria-controls={props.id as string}
                    aria-activedescendant={active}
                    oninput={onQuery}
                    onkeydown={onFieldKeydown}
                  />
                </div>
                {#if shown.length === 0}
                  <p class="tl-select__empty" role="status">{uiText(locale(), 'ui.noMatch', { query })}</p>
                {/if}
                <div {...props} class="tl-select__list" bind:this={listbox}>{@render options()}</div>
              </div>
            </div>
          {/snippet}
        </Select.Content>
      {:else}
        <Select.Content
          class="tl-menu"
          sideOffset={4}
          collisionPadding={8}
          style="min-width: max(200px, var(--bits-select-anchor-width, 0px))"
        >
          <Select.Viewport>{@render options()}</Select.Viewport>
        </Select.Content>
      {/if}
    </Select.Portal>
  </Select.Root>
</div>
