import type { SVGAttributes } from 'svelte/elements';
import { type ToolIconName } from './tool-icons.js';
type Props = Omit<SVGAttributes<SVGSVGElement>, 'name'> & {
    name: ToolIconName;
};
declare const ToolIcon: import("svelte").Component<Props, {}, "">;
type ToolIcon = ReturnType<typeof ToolIcon>;
export default ToolIcon;
