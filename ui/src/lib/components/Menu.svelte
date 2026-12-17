<!--
@component
A list of commands that opens from a button. Put MenuItem, MenuGroup and MenuSeparator in it.

    <Menu label="More">
      <MenuItem label="Duplicate piece" shortcut="⌘D" onSelect={duplicate} />
    </Menu>

For your own trigger, use the `trigger` snippet and spread its props on a button.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { DropdownMenu, mergeProps } from 'bits-ui';
  import Ellipsis from '@lucide/svelte/icons/ellipsis';
  import Tooltip from './Tooltip.svelte';
  import type { TriggerProps } from '../types.js';
  import { getLocale } from '../context.js';
  import { uiText } from '../i18n.js';

  interface Props {
    open?: boolean;
    /** Accessible name of the default trigger (an icon button) and its tooltip. */
    label?: string;
    trigger?: Snippet<[TriggerProps]>;
    align?: 'start' | 'center' | 'end';
    side?: 'top' | 'right' | 'bottom' | 'left';
    children: Snippet;
  }
  let { open = $bindable(false), label: given, trigger, align = 'start', side = 'bottom', children }: Props = $props();
  const locale = getLocale();
  const label = $derived(given ?? uiText(locale(), 'ui.more'));
</script>

<DropdownMenu.Root bind:open>
  <DropdownMenu.Trigger>
    {#snippet child({ props })}
      {#if trigger}
        {@render trigger(props)}
      {:else}
        <Tooltip text={label}>
          {#snippet trigger(tip)}
            <button {...mergeProps(tip, props)} type="button" class="tl-btn tl-btn--ghost tl-btn--icon" aria-label={label}>
              <Ellipsis class="tl-icon" aria-hidden="true" />
            </button>
          {/snippet}
        </Tooltip>
      {/if}
    {/snippet}
  </DropdownMenu.Trigger>
  <DropdownMenu.Portal>
    <DropdownMenu.Content class="tl-menu" {align} {side} sideOffset={4} collisionPadding={8}>
      {@render children()}
    </DropdownMenu.Content>
  </DropdownMenu.Portal>
</DropdownMenu.Root>
