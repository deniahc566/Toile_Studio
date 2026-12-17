<!--
@component
The splash screen while the engine and the GPU start: the mark draws itself like an engraving, then
the name and the line. With reduced motion the mark shows at once. It is a status region, so a
screen reader says "Opening Toile" once.
-->
<script lang="ts">
  import Motif from './Motif.svelte';
  import Rule from './Rule.svelte';
  import { getLocale } from '../context.js';
  import { uiText } from '../i18n.js';

  interface Props {
    name?: string;
    line?: string;
    engrave?: boolean;
    class?: string;
  }
  let { name = 'Toile', line, engrave = true, class: cls }: Props = $props();
  const locale = getLocale();
</script>

<div class={['tl-splash', cls]} role="status" aria-label={uiText(locale(), 'ui.opening', { name })}>
  <Motif name="mark" {engrave} class="tl-splash__mark" />
  <p class="tl-splash__name" aria-hidden="true">{name}</p>
  <Rule class="tl-splash__rule" />
  <p class="tl-splash__line" aria-hidden="true">{line ?? uiText(locale(), 'ui.splashLine')}</p>
</div>
