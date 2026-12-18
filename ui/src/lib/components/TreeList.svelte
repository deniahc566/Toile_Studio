<!--
@component
The pieces, seams or layers of a garment as a tree. Click selects; Shift-click selects a range;
Cmd/Ctrl-click adds or removes one. Keys: arrows move (Shift extends the selection, Cmd/Ctrl moves
without selecting), Right opens, Left closes or goes to the parent, Home and End, Space selects,
Enter activates.
-->
<script lang="ts" module>
  import type { IconComponent } from '../types.js';

  export interface TreeNode {
    id: string;
    label: string;
    icon?: IconComponent;
    /** Short data at the right, in mono: "S2", "412 mm". */
    meta?: string;
    /**
     * A small color chip at the right of the name, and its name ("Denim") in muted text after it
     * (ticket 62: a chip alone looked like an empty check box). The row's accessible name is "Front, Denim".
     */
    swatch?: { color: string; name: string };
    children?: TreeNode[];
  }
</script>

<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { Attachment } from 'svelte/attachments';
  import ContextMenu from './ContextMenu.svelte';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';

  interface Props {
    items: TreeNode[];
    selected?: string[];
    expanded?: string[];
    /** Accessible name: "Pieces". */
    label: string;
    /** Enter or double click on a row. */
    onactivate?: (id: string) => void;
    class?: string;
    /**
     * The commands of a context menu (MenuItem, MenuSub), for the selected rows. Right click, long
     * press, or Shift + F10 and the Menu key on a row open it. A right click on a row outside the
     * selection selects that row first.
     */
    menu?: Snippet<[string[]]>;
  }
  let { items, selected = $bindable([]), expanded = $bindable([]), label, onactivate, class: cls, menu: rowMenu }: Props = $props();

  function selectUnderPointer(e: MouseEvent) {
    const id = (e.target as HTMLElement | null)?.closest<HTMLElement>('[data-row-id]')?.dataset.rowId;
    if (id && !selected.includes(id)) {
      selected = [id];
      anchor = id;
    }
  }

  interface Row {
    node: TreeNode;
    level: number;
    parent: string | null;
    posinset: number;
    setsize: number;
    hasChildren: boolean;
    open: boolean;
  }

  const rows: Row[] = $derived.by(() => {
    const out: Row[] = [];
    const openIds = new Set(expanded);
    const walk = (nodes: TreeNode[], level: number, parent: string | null) => {
      nodes.forEach((node, i) => {
        const hasChildren = Boolean(node.children?.length);
        const open = hasChildren && openIds.has(node.id);
        out.push({ node, level, parent, posinset: i + 1, setsize: nodes.length, hasChildren, open });
        if (open) walk(node.children!, level + 1, node.id);
      });
    };
    walk(items, 1, null);
    return out;
  });

  /** No row has children: no twisty column (it would be an empty square of space). */
  const flat = $derived(items.every((node) => !node.children?.length));

  let focusId = $state<string | null>(null);
  const tabId = $derived(
    rows.some((r) => r.node.id === focusId)
      ? focusId
      : (rows.find((r) => selected.includes(r.node.id))?.node.id ?? rows[0]?.node.id ?? null),
  );
  let anchor: string | null = null;
  const elements = new Map<string, HTMLElement>();

  const register =
    (id: string): Attachment<HTMLElement> =>
    (el) => {
      elements.set(id, el);
      return () => {
        if (elements.get(id) === el) elements.delete(id);
      };
    };

  function focusRow(id: string) {
    focusId = id;
    elements.get(id)?.focus();
  }

  function selectRange(to: string) {
    const ids = rows.map((r) => r.node.id);
    const a = ids.indexOf(anchor ?? to);
    const b = ids.indexOf(to);
    const [lo, hi] = a < b ? [a, b] : [b, a];
    selected = ids.slice(lo, hi + 1);
  }

  function choose(id: string, mods: { shiftKey: boolean; metaKey: boolean; ctrlKey: boolean }) {
    if (mods.shiftKey && anchor) {
      selectRange(id);
    } else if (mods.metaKey || mods.ctrlKey) {
      selected = selected.includes(id) ? selected.filter((s) => s !== id) : [...selected, id];
      anchor = id;
    } else {
      selected = [id];
      anchor = id;
    }
  }

  function setOpen(id: string, open: boolean) {
    const ids = new Set(expanded);
    if (open) ids.add(id);
    else ids.delete(id);
    expanded = [...ids];
  }

  function moveTo(row: Row | undefined, e: KeyboardEvent) {
    if (!row) return;
    const id = row.node.id;
    focusRow(id);
    if (e.metaKey || e.ctrlKey) return;
    if (e.shiftKey) {
      anchor ??= tabId;
      selectRange(id);
    } else {
      selected = [id];
      anchor = id;
    }
  }

  function onkeydown(e: KeyboardEvent, row: Row, index: number) {
    const id = row.node.id;
    switch (e.key) {
      case 'ArrowDown':
        moveTo(rows[index + 1], e);
        break;
      case 'ArrowUp':
        moveTo(rows[index - 1], e);
        break;
      case 'Home':
        moveTo(rows[0], e);
        break;
      case 'End':
        moveTo(rows[rows.length - 1], e);
        break;
      case 'ArrowRight':
        if (row.hasChildren && !row.open) setOpen(id, true);
        else if (row.open) moveTo(rows[index + 1], e);
        break;
      case 'ArrowLeft':
        if (row.open) setOpen(id, false);
        else if (row.parent) moveTo(rows.find((r) => r.node.id === row.parent), e);
        break;
      case ' ':
        choose(id, { shiftKey: e.shiftKey, metaKey: e.metaKey, ctrlKey: e.ctrlKey });
        break;
      case 'Enter':
        onactivate?.(id);
        break;
      default:
        return;
    }
    e.preventDefault();
  }
</script>

{#snippet list()}
<ul class={['tl-tree', cls]} role="tree" aria-label={label} aria-multiselectable="true" oncontextmenu={rowMenu ? selectUnderPointer : undefined}>
  {#each rows as row, index (row.node.id)}
    {@const id = row.node.id}
    <li
      {@attach register(id)}
      class="tl-tree__row"
      data-row-id={id}
      aria-label={row.node.swatch ? `${row.node.label}, ${row.node.swatch.name}` : undefined}
      role="treeitem"
      aria-level={row.level}
      aria-setsize={row.setsize}
      aria-posinset={row.posinset}
      aria-expanded={row.hasChildren ? row.open : undefined}
      aria-selected={selected.includes(id)}
      tabindex={id === tabId ? 0 : -1}
      onfocus={() => (focusId = id)}
      onclick={(e) => {
        focusId = id;
        choose(id, e);
      }}
      ondblclick={() => onactivate?.(id)}
      onkeydown={(e) => onkeydown(e, row, index)}
    >
      {#each { length: row.level - 1 }, i (i)}<span class="tl-tree__indent"></span>{/each}
      {#if !flat}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <span
          class="tl-tree__twisty"
          onclick={(e) => {
            if (!row.hasChildren) return;
            e.stopPropagation();
            setOpen(id, !row.open);
          }}
        >
          {#if row.hasChildren}<ChevronRight class="tl-icon" aria-hidden="true" />{/if}
        </span>
      {/if}
      {#if row.node.icon}<row.node.icon class="tl-icon" aria-hidden="true" />{/if}
      <span class="tl-tree__name">{row.node.label}</span>
      {#if row.node.swatch}
        <span class="tl-tree__swatch" style:background-color={row.node.swatch.color} aria-hidden="true"></span>
        <span class="tl-tree__swatch-name" aria-hidden="true">{row.node.swatch.name}</span>
      {/if}
      {#if row.node.meta}<span class="tl-tree__meta">{row.node.meta}</span>{/if}
    </li>
  {/each}
</ul>
{/snippet}

{#if rowMenu}
  <ContextMenu>
    {@render list()}
    {#snippet menu()}
      {@render rowMenu(selected)}
    {/snippet}
  </ContextMenu>
{:else}
  {@render list()}
{/if}
