<!--
@component
A command. Label it with a verb and a noun in sentence case: "Sew edges", "Export pattern".
Use `primary` for the one main command of a view, `danger` for a command that deletes.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { HTMLButtonAttributes } from 'svelte/elements';
  import type { IconComponent } from '../types.js';

  interface Props extends HTMLButtonAttributes {
    variant?: 'default' | 'primary' | 'ghost' | 'danger';
    icon?: IconComponent;
    /** A toggle command: true or false sets aria-pressed. */
    pressed?: boolean;
    ref?: HTMLButtonElement | null;
    children?: Snippet;
  }
  let {
    variant = 'default',
    icon: Icon,
    pressed,
    type = 'button',
    class: cls,
    ref = $bindable(null),
    children,
    ...rest
  }: Props = $props();
</script>

<button
  bind:this={ref}
  {type}
  class={['tl-btn', variant !== 'default' && `tl-btn--${variant}`, cls]}
  aria-pressed={pressed}
  {...rest}
>
  {#if Icon}<Icon class="tl-icon" aria-hidden="true" />{/if}
  {@render children?.()}
</button>
