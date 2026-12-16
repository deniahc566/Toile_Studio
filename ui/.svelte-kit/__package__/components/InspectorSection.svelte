<!--
@component
A titled block of properties that opens and closes: "Piece", "Fabric", "Simulation". The title is a
heading (h3 by default), so a screen reader can move between sections.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { Collapsible } from 'bits-ui';
  import ChevronDown from '@lucide/svelte/icons/chevron-down';

  interface Props {
    title: string;
    open?: boolean;
    level?: 2 | 3 | 4;
    children?: Snippet;
  }
  let { title, open = $bindable(true), level = 3, children }: Props = $props();
</script>

<Collapsible.Root bind:open class="tl-section">
  <svelte:element this={`h${level}`} class="tl-section__h">
    <Collapsible.Trigger class="tl-section__head">
      <ChevronDown class="tl-icon" aria-hidden="true" />
      <span class="tl-section__title">{title}</span>
    </Collapsible.Trigger>
  </svelte:element>
  <Collapsible.Content class="tl-section__body">
    {@render children?.()}
  </Collapsible.Content>
</Collapsible.Root>
