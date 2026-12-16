<!--
@component
The tools of the 2D or the 3D window, in a vertical bar. One tool is active. Arrow keys move between
tools; each tool's single-key shortcut selects it from anywhere outside a text field. Compact density
shows icons with tooltips; touch density also shows labels.
-->
<script lang="ts">
  import { Toolbar } from 'bits-ui';
  import Tooltip from './Tooltip.svelte';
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
    onchange?: (id: string) => void;
    class?: string;
  }
  let { tools, value = $bindable(''), label, shortcuts = true, onchange, class: cls }: Props = $props();

  function choose(id: string) {
    if (!id || id === value) return;
    value = id;
    onchange?.(id);
  }

  function isTextTarget(target: EventTarget | null): boolean {
    if (!(target instanceof HTMLElement)) return false;
    if (target.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName)) return true;
    return Boolean(target.closest('[role="dialog"], [role="alertdialog"], [role="menu"], [role="listbox"]'));
  }

  function onWindowKeydown(e: KeyboardEvent) {
    if (!shortcuts || e.defaultPrevented || e.repeat || e.metaKey || e.ctrlKey || e.altKey) return;
    if (isTextTarget(e.target)) return;
    const key = e.key.toLowerCase();
    const tool = tools.find((t): t is Tool => t !== 'separator' && t.shortcut?.toLowerCase() === key);
    if (!tool) return;
    e.preventDefault();
    choose(tool.id);
  }
</script>

<svelte:window onkeydown={onWindowKeydown} />

<Toolbar.Root orientation="vertical" class={['tl-rail', cls]} aria-label={label}>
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
