<!--
The picture of a template card (v2, ticket 03): a flat drawing of the garment, as a pattern maker
draws it (front view, one line weight, seams and darts as thin lines). It is decoration: the card's
name says what it is. A rendered 3D picture of each template comes with the mockup images
(ticket 10).
-->
<script lang="ts">
  import type { GarmentKind } from './templates.js';

  let { kind, class: cls }: { kind: GarmentKind; class?: string } = $props();
</script>

<svg class={['garment', cls]} viewBox="0 0 120 140" aria-hidden="true" focusable="false">
  {#if kind === 'tshirt'}
    <path class="outline" d="M46 16 Q60 31 74 16 L96 24 L114 48 L100 58 L92 47 L93 128 L27 128 L28 47 L20 58 L6 48 L24 24 Z" />
    <path class="seam" d="M42.5 17.3 Q60 36.5 77.5 17.3 M24 24 Q30.5 36 28 47 M96 24 Q89.5 36 92 47" />
    <path class="stitch" d="M27.2 122.5 L92.8 122.5 M8.6 51.6 L19 55.8 M111.4 51.6 L101 55.8" />
  {:else if kind === 'shirt'}
    <path class="outline" d="M47 14 L73 14 L96 24 L114 108 L103 111 L93 62 L93 122 Q76 131 60 130 Q44 131 27 122 L27 62 L17 111 L6 108 L24 24 Z" />
    <path class="seam" d="M47 14 L60 27 L73 14 M47 14 L44 27 L60 27 L76 27 L73 14 M56 27 L56 130 M64 27 L64 130 M24 24 Q31 42 27 62 M96 24 Q89 42 93 62 M9 99 L19 102 M111 99 L101 102" />
    {#each [38, 54, 70, 86, 102, 118] as y (y)}<circle class="seam" cx="60" cy={y} r="1.5" />{/each}
  {:else if kind === 'skirt'}
    <path class="outline" d="M42 22 L78 22 L79 31 Q86 44 88 56 L98 122 L22 122 L32 56 Q34 44 41 31 Z" />
    <path class="seam" d="M41 31 L79 31 M51 31 L52 48 M69 31 L68 48" />
    <path class="stitch" d="M23 116.5 L97 116.5" />
  {:else if kind === 'dress'}
    <path class="outline" d="M46 14 Q60 26 74 14 L84 18 Q79 30 83 42 L77 60 L81 68 Q86 80 88 92 L94 128 L26 128 L32 92 Q34 80 39 68 L43 60 L37 42 Q41 30 36 18 Z" />
    <path class="seam" d="M43 60 L77 60 M83 44 L70 49 M50 47 L52 60 L50 75 M70 47 L68 60 L70 75" />
    <path class="stitch" d="M27 123 L93 123" />
  {:else if kind === 'leggings'}
    <path class="outline" d="M40 16 L80 16 Q89 34 88 52 L80 128 L69 128 L61 62 L59 62 L51 128 L40 128 L32 52 Q31 34 40 16 Z" />
    <path class="seam" d="M39 22 L81 22 M60 16 L60 62" />
    <path class="stitch" d="M41 123 L50.6 123 M69.4 123 L79 123" />
  {:else if kind === 'waistcoat'}
    <path class="outline" d="M44 16 L60 70 L76 16 L85 19 Q80 48 94 56 L90 112 L78 110 L68 128 L60 118 L52 128 L42 110 L30 112 L26 56 Q40 48 35 19 Z" />
    <path class="seam" d="M40 17.5 Q38 50 47 70 L49 122 M80 17.5 Q82 50 73 70 L71 122 M60 70 L60 118 M33 96 L45 95 M75 95 L87 96" />
    {#each [76, 86, 96, 106] as y (y)}<circle class="seam" cx="60" cy={y} r="1.5" />{/each}
  {:else if kind === 'jacket'}
    <path class="outline" d="M46 16 L60 64 L74 16 L86 20 L98 32 L113 96 L101 101 L88 58 L86 86 L90 120 L65 122 Q61 122 60 118 Q59 122 55 122 L30 120 L34 86 L32 58 L19 101 L7 96 L22 32 L34 20 Z" />
    <path class="seam" d="M34 20 Q38 42 32 58 M86 20 Q82 42 88 58 M60 64 L60 118 M36 98 L48 98 M72 98 L84 98" />
    <!-- The collar and the notched lapels (v2 ticket 35). -->
    <path class="seam" d="M46 16 L42 26 L48 29 L42 34 L60 64 L78 34 L72 29 L78 26 L74 16 M48 29 L52 20 M72 29 L68 20" />
    {#each [70, 84] as y (y)}<circle class="seam" cx="60" cy={y} r="1.8" />{/each}
  {:else if kind === 'bodice'}
    <path class="outline" d="M44 14 Q60 32 76 14 L94 20 Q88 38 97 54 L91 126 L29 126 L23 54 Q32 38 26 20 Z" />
    <path class="seam" d="M44 126 L47.5 90 L51 126 M69 126 L72.5 90 L76 126" />
    <path class="stitch" d="M60 32 L60 126" />
  {:else}
    <path class="stitch blank" d="M32 22 L88 22 L94 118 L26 118 Z" />
    <path class="seam" d="M60 56 V84 M46 70 H74" />
  {/if}
</svg>

<style>
  .garment {
    display: block;
    width: 100%;
    height: 100%;
    fill: none;
    stroke: currentColor;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .outline {
    stroke-width: 1.6;
  }
  .seam {
    stroke-width: 1;
  }
  .stitch {
    stroke-width: 1;
    stroke-dasharray: 2.5 2;
  }
  .blank {
    stroke-width: 1.6;
    stroke-dasharray: 5 4;
  }
</style>
