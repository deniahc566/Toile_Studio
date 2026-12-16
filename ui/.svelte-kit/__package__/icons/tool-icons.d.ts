/**
 * Garment tool icons, drawn for Toile on the Lucide grid: 24 × 24, stroke 1.5, round caps and joins.
 * Generic icons (check, chevron, undo) come from Lucide (@lucide/svelte).
 */
export type IconNode = [tag: 'path' | 'rect' | 'circle', attrs: Record<string, string | number>][];
export declare const toolIconNodes: {
    select: ["path", {
        d: string;
    }][];
    draw: (["path", {
        d: string;
    }] | ["path", {
        d: string;
        'stroke-width': number;
    }])[];
    internal: (["rect", {
        x: number;
        y: number;
        width: number;
        height: number;
        rx: number;
    }] | ["path", {
        d: string;
    }])[];
    dart: ["path", {
        d: string;
    }][];
    pleat: ["path", {
        d: string;
    }][];
    notch: ["path", {
        d: string;
    }][];
    sew: (["path", {
        d: string;
    }] | ["path", {
        d: string;
        'stroke-dasharray': string;
    }])[];
    fold: (["path", {
        d: string;
        'stroke-dasharray': string;
    }] | ["path", {
        d: string;
    }])[];
    grainline: ["path", {
        d: string;
    }][];
    allowance: (["path", {
        d: string;
    }] | ["path", {
        d: string;
        'stroke-dasharray': string;
    }])[];
    drape: ["path", {
        d: string;
    }][];
    measure: ["path", {
        d: string;
    }][];
    piece: ["path", {
        d: string;
    }][];
};
export type ToolIconName = keyof typeof toolIconNodes;
export declare const toolIconNames: ToolIconName[];
