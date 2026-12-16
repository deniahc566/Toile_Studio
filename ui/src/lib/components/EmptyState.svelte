<!--
@component
What a pane shows when it has nothing in it yet: "No pieces", "No fabric", "No avatar". A plate with a
motif, a title in the display serif, one or two STE sentences and at most two actions, on the toile
repeat. The plate keeps the text on a plain ground, so it meets 4.5:1.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import Motif from './Motif.svelte';
  import ToileBackground from './ToileBackground.svelte';
  import type { MotifName } from '../motifs/motifs.js';

  interface Props {
    title: string;
    motif?: MotifName;
    /** Show the toile repeat behind the plate. Turn it off in small panes (under 320 px). */
    toile?: boolean;
    children?: Snippet;
    actions?: Snippet;
    class?: string;
  }
  let { title, motif = 'dress-form', toile = true, children, actions, class: cls }: Props = $props();
  const uid = $props.id();
</script>

<section class={['tl-empty', cls]} aria-labelledby="{uid}-t">
  {#if toile}<ToileBackground class="tl-empty__toile" />{/if}
  <div class="tl-plate tl-empty__plate">
    <Motif name={motif} class="tl-empty__art" />
    <h2 class="tl-empty__title" id="{uid}-t">{title}</h2>
    {#if children}<p class="tl-empty__text">{@render children()}</p>{/if}
    {#if actions}<div class="tl-row tl-empty__actions">{@render actions()}</div>{/if}
  </div>
</section>
