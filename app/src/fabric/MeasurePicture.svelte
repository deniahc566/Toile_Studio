<!--
One picture of the Measure a fabric guide (ticket 26): the square on a kitchen scale, a strip over a
box edge at the 41.5° line, a hanging strip with two marks and a weight, and the bias strip. Drawn
as the design system's engraving (05-ornament.md): one ink (`ornament-ink`), outlines 1.2, details
0.6, hatching 0.45 at a pitch of 2 on the side away from the light (upper left). No text inside:
the steps beside the picture say what it shows.
-->
<script lang="ts">
  type Kind = 'weight' | 'bending' | 'stretch' | 'bias';
  let { kind, label }: { kind: Kind; label: string } = $props();

  const uid = $props.id();
  const hatch = `${uid}-hatch`;
  const threads = `${uid}-threads`;
  const cross = `${uid}-cross`;

  // The 41.5° line from the box edge at (100, 40).
  const angle = (41.5 * Math.PI) / 180;
  const along = (d: number) => [100 + d * Math.cos(angle), 40 + d * Math.sin(angle)] as const;
  const [tipX, tipY] = along(52);
  const [lineX, lineY] = along(92);
  const [arcX, arcY] = along(24);
</script>

<svg class="picture" viewBox="0 0 200 110" role="img" aria-label={label}>
  <defs>
    <pattern id={hatch} width="2" height="2" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
      <line x1="0" y1="0" x2="0" y2="2" stroke-width="0.45" />
    </pattern>
    <pattern id={threads} width="2.4" height="4" patternUnits="userSpaceOnUse">
      <line x1="1.2" y1="0" x2="1.2" y2="4" stroke-width="0.4" />
    </pattern>
    <pattern id={cross} width="3" height="3" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
      <line x1="1.5" y1="0" x2="1.5" y2="3" stroke-width="0.4" />
      <line x1="0" y1="1.5" x2="3" y2="1.5" stroke-width="0.4" />
    </pattern>
  </defs>

  {#if kind === 'weight'}
    <!-- The square of fabric on the platform of a kitchen scale. -->
    <path class="outline" d="M66 58 L134 58 L146 46 L78 46 Z" />
    <path class="detail" d="M78 46 C 76 44 72 45 70 47" />
    <path class="thin" fill="url(#{threads})" d="M68 57 L133 57 L143 47 L79 47 Z" />
    <rect class="outline" x="46" y="60" width="108" height="5" rx="1.5" />
    <rect class="outline" x="94" y="65" width="12" height="5" />
    <rect class="outline" x="52" y="70" width="96" height="28" rx="4" />
    <path class="shade" fill="url(#{hatch})" d="M124 71 L147 71 L147 94 Q147 97 144 97 L124 97 Z" />
    <rect class="detail" x="62" y="77" width="30" height="12" rx="1" />
    <circle class="detail" cx="106" cy="83" r="3" />
    <circle class="detail" cx="116" cy="83" r="3" />
    <path class="detail" d="M56 98 L60 102 L140 102 L144 98" />
  {:else if kind === 'bending'}
    <!-- A box, the strip on it and over its edge, the 41.5° line from the edge. -->
    <rect class="outline" x="20" y="40" width="80" height="62" />
    <path class="shade" fill="url(#{hatch})" d="M70 41 L99 41 L99 101 L70 101 Z" />
    <path class="outline" d="M34 38.6 L100 38.6 C 114 38.6 128 46 {tipX} {tipY}" fill="none" />
    <path class="detail" d="M34 38.6 L34 40" />
    <line class="detail dashed" x1="100" y1="40" x2={lineX} y2={lineY} />
    <line class="detail dotted" x1="100" y1="40" x2="134" y2="40" />
    <path class="detail" d="M124 40 A 24 24 0 0 1 {arcX} {arcY}" fill="none" />
    <circle class="ink" cx={tipX} cy={tipY} r="1.4" />
  {:else}
    <!-- A strip hangs from a clip; two marks 10 cm apart; a weight on a clip at its bottom. -->
    <line class="outline" x1="62" y1="8" x2="138" y2="8" />
    <rect class="outline" x="88" y="9" width="24" height="8" rx="1" />
    <rect class="thin" fill="url(#{kind === 'bias' ? cross : threads})" x="93" y="17" width="14" height="61" />
    <rect class="outline" x="93" y="17" width="14" height="61" fill="none" />
    <line class="detail" x1="90" y1="30" x2="110" y2="30" />
    <line class="detail" x1="90" y1="64" x2="110" y2="64" />
    <line class="detail" x1="120" y1="30" x2="120" y2="64" />
    <path class="detail" d="M117 33 L120 30 L123 33 M117 61 L120 64 L123 61" fill="none" />
    <rect class="outline" x="88" y="77" width="24" height="7" rx="1" />
    <line class="detail" x1="100" y1="84" x2="100" y2="89" />
    {#if kind === 'bias'}
      <rect class="outline" x="93" y="89" width="14" height="12" rx="2" />
      <path class="shade" fill="url(#{hatch})" d="M101 90 L106 90 L106 100 L101 100 Z" />
    {:else}
      <path class="outline" d="M86 107 L90 92 Q100 88 110 92 L114 107 Z" />
      <path class="shade" fill="url(#{hatch})" d="M103 91 Q108 91 110 93 L113 106 L103 106 Z" />
    {/if}
  {/if}
</svg>

<style>
  .picture {
    display: block;
    width: 100%;
    max-width: 240px;
    height: auto;
    color: var(--ornament-ink);
    stroke: currentColor;
    stroke-linecap: round;
    stroke-linejoin: round;
    fill: none;
  }
  .outline {
    stroke-width: 1.2;
  }
  .detail {
    stroke-width: 0.6;
  }
  .thin,
  .shade {
    stroke: none;
  }
  .dashed {
    stroke-dasharray: 3 2;
  }
  .dotted {
    stroke-dasharray: 0.6 1.6;
  }
  .ink {
    stroke: none;
    fill: currentColor;
  }
</style>
