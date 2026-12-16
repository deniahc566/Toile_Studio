<!--
@component
The toile repeat as a faint ground (`ornament-tint`, or `salon-ink` with `tone="salon"`). It fills
its positioned parent and never takes pointer events. Put text on a plate (`.tl-plate`), never
straight on the repeat.
-->
<script lang="ts">
  import { motifParts } from '../motifs/prepare.js';

  interface Props {
    /** Size of one repeat in CSS pixels. */
    size?: number;
    tone?: 'ornament' | 'salon';
    class?: string;
  }
  let { size = 240, tone = 'ornament', class: cls }: Props = $props();
  const uid = $props.id();
  const parts = motifParts('repeat', uid);
  const svg = $derived(
    `<svg aria-hidden="true" focusable="false" width="100%" height="100%" fill="none" stroke="currentColor" ` +
      `stroke-linecap="round" stroke-linejoin="round"><defs><pattern id="${uid}-p" width="${size}" height="${size}" ` +
      `patternUnits="userSpaceOnUse" viewBox="${parts.viewBox}">${parts.body}</pattern></defs>` +
      `<rect width="100%" height="100%" stroke="none" fill="url(#${uid}-p)"/></svg>`,
  );
</script>

<span class={['tl-toile', tone === 'salon' && 'tl-toile--salon', cls]}>{@html svg}</span>
