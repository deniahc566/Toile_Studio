/**
 * Garment tool icons, drawn for Toile on the Lucide grid: 24 × 24, stroke 1.5, round caps and joins.
 * Generic icons (check, chevron, undo) come from Lucide (@lucide/svelte).
 */
export type IconNode = [tag: 'path' | 'rect' | 'circle', attrs: Record<string, string | number>][];

export const toolIconNodes = {
  select: [['path', { d: 'M6 3.5l12 7.5-5.5 1.5L10 18.5z' }]],
  draw: [
    ['path', { d: 'M5 18.5L7 6l11 2.5 1.5 10z' }],
    ['path', { d: 'M4 17.5h2v2H4zM6 5h2v2H6zM17 7.5h2v2h-2zM18.5 17.5h2v2h-2z', 'stroke-width': 1 }],
  ],
  internal: [
    ['rect', { x: 4, y: 4, width: 16, height: 16, rx: 1 }],
    ['path', { d: 'M8 16c1.5-5 5-6.5 8-8' }],
  ],
  dart: [['path', { d: 'M3 5.5h18' }], ['path', { d: 'M8.5 5.5L12 19l3.5-13.5' }]],
  pleat: [
    ['path', { d: 'M5 4v16M12 4v16M19 4v16' }],
    ['path', { d: 'M5 12h5.5m0 0l-2-2m2 2l-2 2M12 12h5.5m0 0l-2-2m2 2l-2 2' }],
  ],
  notch: [['path', { d: 'M3 8h18' }], ['path', { d: 'M12 8v7M8.5 15h7' }]],
  sew: [
    ['path', { d: 'M4 5.5h16M4 18.5h16' }],
    ['path', { d: 'M7 7.5v9M12 7.5v9M17 7.5v9', 'stroke-dasharray': '2 2' }],
  ],
  fold: [['path', { d: 'M5 19L19 5', 'stroke-dasharray': '5 2 1 2' }], ['path', { d: 'M9 19H5v-4' }]],
  grainline: [['path', { d: 'M12 3v18M8 7l4-4 4 4M8 17l4 4 4-4' }]],
  allowance: [
    ['path', { d: 'M8 8h8v8H8z' }],
    ['path', { d: 'M4.5 4.5h15v15h-15z', 'stroke-dasharray': '2 2' }],
  ],
  drape: [
    ['path', { d: 'M5 5c3 1.5 11 1.5 14 0v14c-3-1.5-11-1.5-14 0z' }],
    ['path', { d: 'M10 9.5v5l4-2.5z' }],
  ],
  measure: [
    ['path', { d: 'M3 15.5L15.5 3l5.5 5.5L8.5 21z' }],
    ['path', { d: 'M7 11.5l2 2M10 8.5l2 2M13 5.5l2 2' }],
  ],
  piece: [['path', { d: 'M6 3.5h8.5l4 4V20.5H6z' }]],
} satisfies Record<string, IconNode>;

export type ToolIconName = keyof typeof toolIconNodes;
export const toolIconNames = Object.keys(toolIconNodes) as ToolIconName[];
