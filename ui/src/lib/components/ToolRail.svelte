<!--
@component
The tools of the 2D or the 3D window, in a vertical bar. One tool is active. Arrow keys move between
tools; each tool's single-key shortcut selects it from anywhere outside a text field. Compact density
shows icons with tooltips; touch density also shows labels.

v2 (ticket 03): the same bar is the library of the design editor (Templates, Details, Fabrics …).
`labels="always"` shows the labels at both densities in a wider bar, and `toggle` lets a click on
the active item clear the choice (the value is then ''): the library closes its panel.
-->
<script lang="ts">
  import { Toolbar } from 'bits-ui';
  import Tooltip from './Tooltip.svelte';
  import { isShortcutBlocked } from '../shortcuts.js';
  import type { IconComponent } from '../types.js';

  export interface Tool {
    id: string;
    /** Verb or verb + noun: "Select", "Add notch". */
    label: string;
    icon: IconComponent;
    /** One key: "V". */
    shortcut?: string;
  }
  interface Props {
    tools: (Tool | 'separator')[];
    value?: string;
    /** Accessible name: "2D tools". */
    label: string;
    /** Listen for the tools' shortcut keys on the window. Default: true. */
    shortcuts?: boolean;
    /** `touch`: labels at touch density only (the 2D tools). `always`: at both densities, in a wider bar (the library). */
    labels?: 'touch' | 'always';
    /** A click on the active item clears the choice (value ''). Default: false, one item is always active. */
    toggle?: boolean;
    onchange?: (id: string) => void;
    class?: string;
  }
  let { tools, value = $bindable(''), label, shortcuts = true, labels = 'touch', toggle = false, onchange, class: cls }: Props = $props();

  function choose(id: string) {
    if (id === value || (!id && !toggle)) return;
    value = id;
    onchange?.(id);
  }

  function onWindowKeydown(e: KeyboardEvent) {
    if (!shortcuts || e.defaultPrevented || e.repeat || e.metaKey || e.ctrlKey || e.altKey) return;
    if (isShortcutBlocked(e.target, e)) return;
    const key = e.key.toLowerCase();
    const tool = tools.find((t): t is Tool => t !== 'separator' && t.shortcut?.toLowerCase() === key);
    if (!tool) return;
    e.preventDefault();
    choose(tool.id);
  }
</script>

<svelte:window onkeydown={onWindowKeydown} />

<Toolbar.Root orientation="vertical" class={['tl-rail', labels === 'always' && 'tl-rail--labelled', cls]} aria-label={label}>
  <Toolbar.Group type="single" bind:value={() => value, choose} class="tl-rail__group">
    {#each tools as tool, i (tool === 'separator' ? `sep-${i}` : tool.id)}
      {#if tool === 'separator'}
        <div class="tl-rail__sep" role="separator"></div>
      {:else}
        <Tooltip text={tool.label} shortcut={tool.shortcut} side="right">
          {#snippet trigger(props)}
            <Toolbar.GroupItem {...props} value={tool.id} class="tl-rail__tool" aria-label={tool.label}>
              <tool.icon class="tl-icon" aria-hidden="true" />
              <span class="tl-rail__label" aria-hidden="true">{tool.label}</span>
            </Toolbar.GroupItem>
          {/snippet}
        </Tooltip>
      {/if}
    {/each}
  </Toolbar.Group>
</Toolbar.Root>
