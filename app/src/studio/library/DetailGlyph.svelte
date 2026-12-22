<!--
A small drawing of a detail (v2 ticket 05): the front of a T-shirt with the neckline or the sleeve
of the detail. It is decoration: the name of the detail is the text next to it.
-->
<script lang="ts">
  let { id }: { id: string } = $props();

  /** The neck, from the left shoulder to the right (viewBox 48 × 40, the centre at x = 24). */
  const NECKS: Record<string, { left: string; neck: string; right: string }> = {
    round: { left: 'M14 9 L19.5 8', neck: 'M19.5 8 Q24 17 28.5 8', right: 'M28.5 8 L34 9' },
    v: { left: 'M14 9 L19.5 8', neck: 'M19.5 8 L24 18 L28.5 8', right: 'M28.5 8 L34 9' },
    boat: { left: 'M14 9 L15.5 9', neck: 'M15.5 9 Q24 13 32.5 9', right: 'M32.5 9 L34 9' },
    square: { left: 'M14 9 L19 8', neck: 'M19 8 L19 15 L29 15 L29 8', right: 'M29 8 L34 9' },
  };
  /** The left sleeve, from the shoulder to the underarm; the right one is its mirror image. */
  const SLEEVES: Record<string, string> = {
    sleeveless: 'M14 9 Q18 14 14 19',
    cap: 'M14 9 L10 12 L12.5 15 L14 14',
    short: 'M14 9 L7 14 L10 19 L14 17',
    'three-quarter': 'M14 9 L6 14 L5 27 L8.5 27.5 L11 18 L14 17.5',
    long: 'M14 9 L6 14 L4 33 L8 34 L11 19 L14 18',
    puff: 'M14 9 C8 6 4 12 6.5 16 L10 18 L14 17',
  };

  const neckline = $derived(id.startsWith('neckline-') ? id.slice('neckline-'.length) : 'round');
  const sleeve = $derived(id.startsWith('sleeve-') ? id.slice('sleeve-'.length) : 'short');
  const neck = $derived(NECKS[neckline] ?? NECKS.round);
  const arm = $derived(SLEEVES[sleeve] ?? SLEEVES.short);
</script>

<svg viewBox="0 0 48 40" width="100%" height="100%" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">
  <path d="M14 18 L14 36 L34 36 L34 18" />
  <path d={neck.left} />
  <path d={neck.neck} />
  <path d={neck.right} />
  <path d={arm} />
  <path d={arm} transform="translate(48 0) scale(-1 1)" />
</svg>
