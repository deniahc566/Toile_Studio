<!--
@component
A short state on a row or a piece: "Draft", "S2 Δ 3.4 mm", "Tight at bust", "Settled". Status tones
always show their icon, so the state does not depend on color.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import CircleCheck from '@lucide/svelte/icons/circle-check';
  import TriangleAlert from '@lucide/svelte/icons/triangle-exclamation-point';
  import OctagonAlert from '@lucide/svelte/icons/octagon-exclamation-point';

  interface Props {
    tone?: 'neutral' | 'danger' | 'warning' | 'success';
    children: Snippet;
    class?: string;
  }
  let { tone = 'neutral', children, class: cls }: Props = $props();
  const icons = { danger: OctagonAlert, warning: TriangleAlert, success: CircleCheck } as const;
  const Icon = $derived(tone === 'neutral' ? null : icons[tone]);
</script>

<span class={['tl-badge', tone !== 'neutral' && `tl-badge--${tone}`, cls]}>
  {#if Icon}<Icon class="tl-icon" aria-hidden="true" />{/if}
  {@render children()}
</span>
