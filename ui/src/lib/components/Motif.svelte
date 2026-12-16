<!--
@component
An engraved motif: the mark, a dress form, shears, a spool, a thimble, a tape measure, a rose sprig,
the rule or the whole toile repeat. One ink, `currentColor` (`ornament-ink` by default).
For brand surfaces only (splash, empty states, onboarding, export, the tech pack cover). Never in the
pattern canvas, the inspector, menus or the tool rail.
-->
<script lang="ts">
  import { prepareMotif } from '../motifs/prepare.js';
  import type { MotifName } from '../motifs/motifs.js';

  interface Props {
    name: MotifName;
    /** What the picture shows, when it carries meaning. Without it the motif is decoration. */
    label?: string;
    /** Draw the lines one after another, like an engraver. Off with reduced motion. */
    engrave?: boolean;
    class?: string;
  }
  let { name, label, engrave = false, class: cls }: Props = $props();
  const uid = $props.id();
  const svg = $derived(prepareMotif(name, { uid, label, engrave }));
</script>

<span class={['tl-motif', engrave && 'tl-engrave', cls]}>{@html svg}</span>
