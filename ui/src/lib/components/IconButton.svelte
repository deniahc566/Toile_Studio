<!--
@component
A command shown as an icon only. `label` is its accessible name and its tooltip, with the shortcut.
At touch density a `caption` (one or two short words that are part of the label: "Fit map",
"Points" for "Show placement points") shows under the icon, as the tool rail shows its labels: a
finger has no hover to show the tooltip. A long press shows the tooltip.
-->
<script lang="ts">
  import type { HTMLButtonAttributes } from 'svelte/elements';
  import { mergeProps } from 'bits-ui';
  import Tooltip from './Tooltip.svelte';
  import type { IconComponent } from '../types.js';

  interface Props extends Omit<HTMLButtonAttributes, 'children'> {
    icon: IconComponent;
    /** A short verb or verb + noun: "Undo", "Add notch". */
    label: string;
    /** Words under the icon at touch density; a part of `label`. */
    caption?: string;
    shortcut?: string;
    variant?: 'default' | 'ghost' | 'primary' | 'danger';
    pressed?: boolean;
    tooltipSide?: 'top' | 'right' | 'bottom' | 'left';
  }
  let {
    icon: Icon,
    label,
    caption,
    shortcut,
    variant = 'ghost',
    pressed,
    tooltipSide = 'bottom',
    class: cls,
    type = 'button',
    ...rest
  }: Props = $props();
</script>

<Tooltip text={label} {shortcut} side={tooltipSide}>
  {#snippet trigger(props)}
    <button
      {...mergeProps(props, rest)}
      {type}
      class={['tl-btn', 'tl-btn--icon', caption && 'tl-btn--captioned', variant !== 'default' && `tl-btn--${variant}`, cls]}
      aria-label={label}
      aria-pressed={pressed}
    >
      <Icon class="tl-icon" aria-hidden="true" />
      {#if caption}<span class="tl-btn__caption" aria-hidden="true">{caption}</span>{/if}
    </button>
  {/snippet}
</Tooltip>
