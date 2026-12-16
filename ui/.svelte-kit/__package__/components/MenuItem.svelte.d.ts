import type { IconComponent } from '../types.js';
interface Props {
    label: string;
    icon?: IconComponent;
    /** Shown at the right: "⌘D". The app binds the key; this is a hint. */
    shortcut?: string;
    danger?: boolean;
    disabled?: boolean;
    onSelect?: (event: Event) => void;
}
/** A command in a Menu or a ContextMenu. Verb + noun, sentence case. `danger` for commands that delete. */
declare const MenuItem: import("svelte").Component<Props, {}, "">;
type MenuItem = ReturnType<typeof MenuItem>;
export default MenuItem;
