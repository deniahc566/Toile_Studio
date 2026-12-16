<!--
@component
The ornamental rule: two hairlines and a lozenge. It separates a title from the text on brand
surfaces (splash, empty states, dialogs of the export flow). In panels, use a plain `line` divider.
-->
<script lang="ts">
  import Motif from './Motif.svelte';

  interface Props {
    class?: string;
  }
  let { class: cls }: Props = $props();
</script>

<Motif name="rule" class={['tl-rule', cls].filter(Boolean).join(' ')} />
