<!--
@component
A command shown as an icon only. `label` is its accessible name and its tooltip, with the shortcut.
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
    shortcut?: string;
    variant?: 'default' | 'ghost' | 'primary' | 'danger';
    pressed?: boolean;
    tooltipSide?: 'top' | 'right' | 'bottom' | 'left';
  }
  let {
    icon: Icon,
    label,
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
      class={['tl-btn', 'tl-btn--icon', variant !== 'default' && `tl-btn--${variant}`, cls]}
      aria-label={label}
      aria-pressed={pressed}
    >
      <Icon class="tl-icon" aria-hidden="true" />
    </button>
  {/snippet}
</Tooltip>
