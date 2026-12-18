<!--
@component
The panel at the right that shows the properties of the selection, in InspectorSection blocks. In a
wide window it is a column. `sheet` puts it over the panes at the right edge, with a shadow (a
window under about 1200 px wide: the panes keep their width). `open={false}` hides it; it stays in
the page, so its sections keep their state.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { getUiText } from '../context.js';

  interface Props {
    label?: string;
    sheet?: boolean;
    open?: boolean;
    id?: string;
    children?: Snippet;
    class?: string;
  }
  let { label, sheet = false, open = true, id, children, class: cls }: Props = $props();
  const ui = getUiText();
</script>

<aside
  {id}
  class={['tl-inspector', sheet && 'tl-inspector--sheet', cls]}
  hidden={!open}
  aria-label={label ?? ui.text('ui.properties')}
>
  {@render children?.()}
</aside>
