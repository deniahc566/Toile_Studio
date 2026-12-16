import type { Component } from 'svelte';

/** A Lucide icon (@lucide/svelte) or a Toile tool icon. It must accept a `class` prop. */
// eslint-disable-next-line @typescript-eslint/no-explicit-any
export type IconComponent = Component<any>;

/** Props that a floating trigger (tooltip, menu) puts on the element that opens it. */
export type TriggerProps = Record<string, unknown>;
