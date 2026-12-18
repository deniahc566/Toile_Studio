<!--
@component
A command. Label it with a verb and a noun in sentence case: "Sew edges", "Export pattern".
Use `primary` for the one main command of a view. A command that deletes is `quiet-danger` in a
panel (the danger color on no fill, at the end of its section, with an undo message after it) and
`danger` (filled) only for the confirm button of a dialog.
`tooltip` (usually the label again) with `shortcut` shows the key on hover and keyboard focus, as
`IconButton` does. `size="dense"` has less space at the sides and the same height (44 px at touch
density): for a row of text buttons in a narrow place, such as a floating toolbar.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { HTMLButtonAttributes } from 'svelte/elements';
  import { mergeProps } from 'bits-ui';
  import Tooltip from './Tooltip.svelte';
  import type { IconComponent, TriggerProps } from '../types.js';

  interface Props extends HTMLButtonAttributes {
    variant?: 'default' | 'primary' | 'ghost' | 'danger' | 'quiet-danger';
    size?: 'default' | 'dense';
    icon?: IconComponent;
    /** A toggle command: true or false sets aria-pressed. */
    pressed?: boolean;
    /** The tooltip's text: the command name, with `shortcut`. No tooltip without it. */
    tooltip?: string;
    shortcut?: string;
    tooltipSide?: 'top' | 'right' | 'bottom' | 'left';
    ref?: HTMLButtonElement | null;
    children?: Snippet;
  }
  let {
    variant = 'default',
    size = 'default',
    icon: Icon,
    pressed,
    tooltip,
    shortcut,
    tooltipSide = 'bottom',
    type = 'button',
    class: cls,
    ref = $bindable(null),
    children,
    ...rest
  }: Props = $props();
</script>

{#snippet button(attributes: TriggerProps)}
  <button
    bind:this={ref}
    {type}
    class={['tl-btn', variant !== 'default' && `tl-btn--${variant}`, size === 'dense' && 'tl-btn--dense', cls]}
    aria-pressed={pressed}
    {...attributes}
  >
    {#if Icon}<Icon class="tl-icon" aria-hidden="true" />{/if}
    {@render children?.()}
  </button>
{/snippet}

{#if tooltip}
  <Tooltip text={tooltip} {shortcut} side={tooltipSide}>
    {#snippet trigger(props)}
      {@render button(mergeProps(props, rest))}
    {/snippet}
  </Tooltip>
{:else}
  {@render button(rest)}
{/if}
