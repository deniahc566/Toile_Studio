<!--
The strip of designs at the bottom of the design editor (v2, ticket 03): the designs of the project
(the collection), those that follow a template and the detached ones alike (ticket 15). The current
one is marked. Until ticket 12 the strip says that more designs come later.
-->
<script lang="ts">
  import GarmentPicture from '../home/GarmentPicture.svelte';
  import type { GarmentKind } from '../home/templates.js';
  import { t } from '../i18n/i18n.svelte.js';

  interface Props {
    /** The designs, in order. */
    designs: { id: string; name: string; picture: GarmentKind }[];
    current: string;
  }
  let { designs, current }: Props = $props();
  const uid = $props.id();
</script>

<section class="strip" aria-labelledby="{uid}-title">
  <h2 class="tl-sr-only" id="{uid}-title">{t('strip.label')}</h2>
  <ul class="designs" aria-labelledby="{uid}-title">
    {#each designs as design (design.id)}
      <li class="design" aria-current={design.id === current ? 'true' : undefined}>
        <span class="picture"><GarmentPicture kind={design.picture} /></span>
        <span class="name" title={design.name}>{design.name}</span>
      </li>
    {/each}
  </ul>
  <p class="later">{t('strip.later')}</p>
</section>

<style>
  .strip {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    min-width: 0;
    padding: var(--space-2) var(--space-3);
    background: var(--surface-panel);
    border-top: 1px solid var(--line);
  }
  .designs {
    display: flex;
    flex: none;
    gap: var(--space-2);
    max-width: 60%;
    margin: 0;
    padding: 0;
    overflow-x: auto;
    list-style: none;
  }
  .design {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
    max-width: 240px;
    height: var(--tl-h);
    padding: var(--space-1) var(--space-3) var(--space-1) var(--space-1);
    border: 1px solid var(--line);
    border-radius: var(--radius-md);
  }
  .design[aria-current='true'] {
    background: var(--selection-wash);
    border-color: var(--selection-line);
  }
  .picture {
    flex: none;
    width: calc(var(--tl-h) - 8px);
    height: calc(var(--tl-h) - 8px);
    color: var(--ink);
  }
  .name {
    min-width: 0;
    overflow: hidden;
    font-weight: 500;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  /* The note wraps in a narrow window: no clipped text. */
  .later {
    flex: 1;
    min-width: 0;
    margin: 0;
    font-size: var(--tl-label);
    line-height: 1.3;
    color: var(--ink-muted);
  }
</style>
