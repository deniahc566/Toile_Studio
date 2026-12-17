<!--
@component
The panel at the right that shows the properties of the selection, in InspectorSection blocks. In a
wide window it is a column. `sheet` puts it over the panes at the right edge, with a shadow (a
window under about 1200 px wide: the panes keep their width). `open={false}` hides it; it stays in
the page, so its sections keep their state.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { getLocale } from '../context.js';
  import { uiText } from '../i18n.js';

  interface Props {
    label?: string;
    sheet?: boolean;
    open?: boolean;
    id?: string;
    children?: Snippet;
    class?: string;
  }
  let { label, sheet = false, open = true, id, children, class: cls }: Props = $props();
  const locale = getLocale();
</script>

<aside
  {id}
  class={['tl-inspector', sheet && 'tl-inspector--sheet', cls]}
  hidden={!open}
  aria-label={label ?? uiText(locale(), 'ui.properties')}
>
  {@render children?.()}
</aside>
