import type { Snippet } from 'svelte';
interface Props {
    tone?: 'neutral' | 'danger' | 'warning' | 'success';
    children: Snippet;
    class?: string;
}
/**
 * A short state on a row or a piece: "Draft", "S2 Δ 3.4 mm", "Tight at bust", "Settled". Status tones
 * always show their icon, so the state does not depend on color.
 */
declare const Badge: import("svelte").Component<Props, {}, "">;
type Badge = ReturnType<typeof Badge>;
export default Badge;
