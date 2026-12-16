<!--
@component
A colorway or fabric color. The name (with its code) is the accessible name and the tooltip.
-->
<script lang="ts">
  import type { HTMLButtonAttributes } from 'svelte/elements';
  import { mergeProps } from 'bits-ui';
  import Tooltip from './Tooltip.svelte';

  interface Props extends Omit<HTMLButtonAttributes, 'children' | 'color'> {
    /** Any CSS color. This is fabric data, not a token. */
    color: string;
    /** "Navy 19-3933". */
    name: string;
    pressed?: boolean;
  }
  let { color, name, pressed, class: cls, type = 'button', ...rest }: Props = $props();
</script>

<Tooltip text={name}>
  {#snippet trigger(props)}
    <button
      {...mergeProps(props, rest)}
      {type}
      class={['tl-swatch', cls]}
      style:background-color={color}
      aria-label={name}
      aria-pressed={pressed}
    ></button>
  {/snippet}
</Tooltip>
