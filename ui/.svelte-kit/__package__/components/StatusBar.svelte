<!--
@component
The line at the bottom of the window: the drape state, then counts and measurements in mono.
Only the state is a live region; the numbers are not read out each time they change.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import OctagonAlert from '@lucide/svelte/icons/octagon-exclamation-point';

  interface Item {
    label: string;
    value: string;
  }
  interface Props {
    state?: 'idle' | 'running' | 'settled' | 'error';
    /** "Drape active", "Drape settled", "Drape stopped. A seam is open." */
    stateLabel: string;
    items?: Item[];
    children?: Snippet;
    class?: string;
  }
  let { state = 'idle', stateLabel, items = [], children, class: cls }: Props = $props();
</script>

<div class={['tl-statusbar', cls]}>
  <span class="tl-statusbar__state" role="status">
    {#if state === 'error'}
      <OctagonAlert class="tl-icon" aria-hidden="true" />
    {:else}
      <span class={['tl-dot', state !== 'idle' && `tl-dot--${state}`]} aria-hidden="true"></span>
    {/if}
    {stateLabel}
  </span>
  {#each items as item (item.label)}
    <span class="tl-statusbar__item">{item.label} <b>{item.value}</b></span>
  {/each}
  {@render children?.()}
</div>
