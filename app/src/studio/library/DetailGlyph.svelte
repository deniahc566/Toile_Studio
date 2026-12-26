<!--
A small drawing of a detail (v2 ticket 05): the front of a T-shirt with the neckline, the collar
(v2 ticket 07) or the sleeve of the detail. It is decoration: the name of the detail is the text next to it.
-->
<script lang="ts">
  let { id }: { id: string } = $props();

  /** The neck, from the left shoulder to the right (viewBox 48 × 40, the centre at x = 24). */
  const NECKS: Record<string, { left: string; neck: string; right: string }> = {
    round: { left: 'M14 9 L19.5 8', neck: 'M19.5 8 Q24 17 28.5 8', right: 'M28.5 8 L34 9' },
    v: { left: 'M14 9 L19.5 8', neck: 'M19.5 8 L24 18 L28.5 8', right: 'M28.5 8 L34 9' },
    boat: { left: 'M14 9 L15.5 9', neck: 'M15.5 9 Q24 13 32.5 9', right: 'M32.5 9 L34 9' },
    square: { left: 'M14 9 L19 8', neck: 'M19 8 L19 15 L29 15 L29 8', right: 'M29 8 L34 9' },
    // v2 ticket 18: the round neck with a gathered strip around it.
    ruffle: { left: 'M14 9 L19.5 8', neck: 'M19.5 8 Q24 17 28.5 8 M19.5 8 L17 10 q0 3 2.6 2 q0 3 2.8 2 q1.6 2.6 3.2 0 q2.8 1 2.8 -2 q2.6 1 2.6 -2 L28.5 8', right: 'M28.5 8 L34 9' },
  };
  /** The collars (v2 ticket 07): the neck as the round one, with the collar on it. */
  const COLLARS: Record<string, string> = {
    shirt: 'M19.5 8 L17 14 L22.5 12.5 L24 10.5 L25.5 12.5 L31 14 L28.5 8 M24 12.5 L24 36',
    mandarin: 'M19.5 8 L20 4.5 Q24 7 28 4.5 L28.5 8',
    'peter-pan': 'M19.5 8 C14.5 10 16 16.5 20.5 15.5 Q24 14.5 24 11 Q24 14.5 27.5 15.5 C32 16.5 33.5 10 28.5 8',
  };
  /** The left sleeve, from the shoulder to the underarm; the right one is its mirror image. */
  const SLEEVES: Record<string, string> = {
    sleeveless: 'M14 9 Q18 14 14 19',
    cap: 'M14 9 L10 12 L12.5 15 L14 14',
    short: 'M14 9 L7 14 L10 19 L14 17',
    'three-quarter': 'M14 9 L6 14 L5 27 L8.5 27.5 L11 18 L14 17.5',
    long: 'M14 9 L6 14 L4 33 L8 34 L11 19 L14 18',
    puff: 'M14 9 C8 6 4 12 6.5 16 L10 18 L14 17',
    cuff: 'M14 9 L6 14 L4 33 L8 34 L11 19 L14 18 M4.6 29.5 L8.8 30.5',
    ruffle: 'M14 9 L8.5 13 L11.5 17.5 L14 16 M8.5 13 L3.5 17 q2.2 -0.4 2 1.8 q2.2 -0.8 2 1.6 q2 -1 2.4 1.2 L11.5 17.5',
  };

  const neckline = $derived(id.startsWith('neckline-') ? id.slice('neckline-'.length) : 'round');
  const sleeve = $derived(id.startsWith('sleeve-') ? id.slice('sleeve-'.length) : 'short');
  const neck = $derived(NECKS[neckline] ?? NECKS.round);
  const collar = $derived(id.startsWith('collar-') ? COLLARS[id.slice('collar-'.length)] : undefined);
  const arm = $derived(SLEEVES[sleeve] ?? SLEEVES.short);

  /** The details of a skirt or of a side seam (v2 ticket 18): drawn on a skirt, not on a T-shirt. */
  const SKIRT = 'M17 7 L31 7 L37 34 L11 34 Z M16.4 10 L31.6 10';
  const ON_SKIRT: Record<string, string> = {
    slit: 'M14.3 24 L11 34 M33.7 24 L37 34 M15.8 25 L13 34 M32.2 25 L35 34 M14.3 24 L16.2 23.4 M33.7 24 L31.8 23.4',
    ruffle: 'M11 34 L9.5 38.5 q2.4 -1.8 4.8 0 q2.4 -1.8 4.8 0 q2.4 -1.8 4.8 0 q2.4 -1.8 4.8 0 q2.4 -1.8 4.8 0 q2.4 -1.8 5 0 L37 34 M15 34 L14.3 36 M21 34 L20.7 36 M27 34 L27.3 36 M33 34 L33.7 36',
    'pocket-patch': 'M17 15 L22 15 L22 21 L17 21 Z M26 15 L31 15 L31 21 L26 21 Z M17 16.8 L22 16.8 M26 16.8 L31 16.8',
    'pocket-inseam': 'M17.3 13 Q21.5 16 14.5 23 M30.7 13 Q26.5 16 33.5 23',
    // v2 ticket 24: two box pleats, two folds each.
    pleats: 'M19.5 10 L17 34 M22.5 10 L21.5 34 M25.5 10 L26.5 34 M28.5 10 L31 34',
  };
  const skirt = $derived(Object.entries(ON_SKIRT).find(([key]) => id.startsWith(`${key}-`))?.[1]);
</script>

<svg viewBox="0 0 48 40" width="100%" height="100%" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">
  {#if skirt}
    <path d={SKIRT} />
    <path d={skirt} />
  {:else}
    <path d="M14 18 L14 36 L34 36 L34 18" />
    <path d={neck.left} />
    <path d={neck.neck} />
    <path d={neck.right} />
    {#if collar}<path d={collar} />{/if}
    <path d={arm} />
    <path d={arm} transform="translate(48 0) scale(-1 1)" />
    {#if id.startsWith('pocket-chest-')}<path d="M26 19 L31 19 L31 24 L28.5 25.5 L26 24 Z M26 20.5 L31 20.5" />{/if}
  {/if}
</svg>
