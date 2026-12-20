<!--
The template cards (v2, ticket 03): on the home screen and in the editor's Templates tab. Each card
is one large button (a picture, the name, one line) that starts a new design in a new project. A
card that is not available yet ("Soon") is shown but cannot be chosen. `compact`: two narrow
columns, for the library panel.
-->
<script lang="ts">
  import { Badge } from '@toile/ui';
  import GarmentPicture from './GarmentPicture.svelte';
  import { TEMPLATE_CARDS, type TemplateCard } from './templates.js';
  import { t } from '../i18n/i18n.svelte.js';

  interface Props {
    /** A card was chosen. */
    onpick: (card: TemplateCard) => void;
    /** No card can be chosen (the engine is not ready). */
    disabled?: boolean;
    compact?: boolean;
    /** The accessible name of the list. */
    label: string;
  }
  let { onpick, disabled = false, compact = false, label }: Props = $props();
  const uid = $props.id();
</script>

<ul class={['cards', compact && 'compact']} aria-label={label}>
  {#each TEMPLATE_CARDS as card (card.id)}
    <li>
      <button
        type="button"
        class="card tl-focusable"
        class:soon={card.soon}
        data-template={card.id}
        disabled={disabled || card.soon}
        aria-describedby="{uid}-{card.id}"
        onclick={() => onpick(card)}
      >
        <span class="picture"><GarmentPicture kind={card.picture} /></span>
        <span class="name">
          {t(card.name)}
          {#if card.soon}<Badge class="badge">{t('template.soon')}</Badge>{/if}
        </span>
        <span class="description" id="{uid}-{card.id}">{t(card.description)}</span>
      </button>
    </li>
  {/each}
</ul>

<style>
  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(176px, 220px));
    gap: var(--space-4);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .cards.compact {
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-3);
  }
  .card {
    display: grid;
    grid-template-rows: auto auto 1fr;
    gap: var(--space-1);
    box-sizing: border-box;
    width: 100%;
    height: 100%;
    padding: var(--space-2) var(--space-2) var(--space-3);
    font: inherit;
    color: var(--ink);
    text-align: left;
    background: var(--surface-panel);
    border: 1px solid var(--line);
    border-radius: var(--radius-md);
    cursor: pointer;
    transition:
      border-color var(--duration-fast) var(--easing-standard),
      transform var(--duration-fast) var(--easing-out);
  }
  .card:hover:not(:disabled) {
    border-color: var(--line-strong);
  }
  /* Press feedback (ticket 62): the card answers at pointer down. */
  .card:active:not(:disabled) {
    transform: var(--tl-press);
    filter: var(--tl-press-filter);
  }
  .card:disabled {
    cursor: not-allowed;
  }
  .picture {
    display: block;
    aspect-ratio: 6 / 5;
    padding: var(--space-3) var(--space-4);
    color: var(--ink);
    background: var(--surface-app);
    border-radius: var(--radius-sm);
  }
  .compact .picture {
    padding: var(--space-2) var(--space-3);
  }
  .soon .picture {
    color: var(--ink-muted);
  }
  .name {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-1) var(--space-2);
    padding: var(--space-1) var(--space-1) 0;
    font-weight: 600;
  }
  .description {
    padding: 0 var(--space-1);
    font-size: var(--tl-label);
    line-height: var(--tl-lh);
    color: var(--ink-muted);
  }
</style>
