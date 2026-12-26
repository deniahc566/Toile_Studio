<!--
A fold angle and the side it turns to (v2 tickets 23 and 25): of the selected internal lines, or of
a seam. The angle is shown from 0 to 180; its sign is the side, set with two buttons.
-->
<script lang="ts">
  import { Button, NumberField, Prop } from '@toile/ui';
  import { t, type MessageKey } from './i18n/i18n.svelte.js';

  interface Props {
    /** The signed angle of the engine, degrees. */
    angle: number;
    label: MessageKey;
    sideLabel: MessageKey;
    /** The two buttons; the first is the side a flat fold turns to when it gets an angle. */
    sides: readonly { label: MessageKey; sign: number }[];
    /** The id of the side's caption, which names the buttons. */
    id: string;
    onchange: (angle: number) => void;
  }
  let { angle, label, sideLabel, sides, id, onchange }: Props = $props();

  /** The side the user chose while the fold is flat: it gets it when it gets an angle. */
  let chosen = $state<number | null>(null);
  const side = $derived(angle === 0 ? (chosen ?? sides[0].sign) : Math.sign(angle));

  function turnToward(sign: number) {
    chosen = sign;
    if (angle !== 0) onchange(sign * Math.abs(angle));
  }
</script>

<Prop label={t(label)}>
  <NumberField
    unit="°"
    step={5}
    precision={1}
    min={0}
    max={180}
    aria-label={t(label)}
    bind:value={() => Math.abs(angle), (value) => onchange(side * value)}
  />
</Prop>
<p class="caption" {id}>{t(sideLabel)}</p>
<div class="sides" role="group" aria-labelledby={id}>
  {#each sides as option (option.sign)}
    <Button pressed={side === option.sign} onclick={() => turnToward(option.sign)}>{t(option.label)}</Button>
  {/each}
</div>

<style>
  .caption {
    margin: 0;
    padding-top: var(--space-1);
    color: var(--ink-muted);
  }
  .sides {
    display: flex;
    flex-wrap: wrap;
    gap: var(--tl-gap-target);
    padding-top: var(--space-1);
  }
</style>
