// The top toolbar of the design editor (v2, ticket 03) shows the options of the selected thing, and
// only those: nothing selected, the design's options; a part tapped in the 3D view, that part's
// options. It does not know what a design or a part is: it shows a subject (a title and a list of
// options) that options.ts makes. Ticket 01's design store gives the design's options (size, fit,
// lengths); later tickets give the options of a detail (ticket 05) or of a part on the 3D garment
// (ticket 08) in the same shape.
import type { IconComponent } from '@toile/ui';

interface Base {
  /** Stable for the subject: the toolbar keys its controls by it. */
  id: string;
  /** The option's name: a noun ("Fabric", "Size"), the label in front of its control. */
  label: string;
  disabled?: boolean;
  /**
   * The option goes to the More menu, not into the row (v2 ticket 05): the options of a detail (the
   * neck depth, the sleeve length) come after the design's main ones (size, fit, length, fabric),
   * and a row of eight does not fit at 1366 px with the library open.
   */
  more?: boolean;
  /** A sentence over the control: what to know before it is used (v2 ticket 27: a lining makes the simulation slower). */
  note?: string;
}

/** A choice from a list (a fabric, a size): a Select. */
export interface SelectOption extends Base {
  kind: 'select';
  value: string;
  items: { value: string; label: string; group?: string }[];
  /** Shown when the value is none of the items ("Different fabrics"). */
  placeholder?: string;
  onchange: (value: string) => void;
}

/** A choice from two to five values that are always visible (fitted / regular / loose): a SegmentedControl. */
export interface ChoiceOption extends Base {
  kind: 'choice';
  value: string;
  items: { value: string; label: string }[];
  onchange: (value: string) => void;
}

/** A measurement (a body length): a NumberField. */
export interface NumberOption extends Base {
  kind: 'number';
  value: number;
  unit?: string;
  min?: number;
  max?: number;
  step?: number;
  precision?: number;
  onchange: (value: number) => void;
  /**
   * A slider next to the field (v2 ticket 04): `input` with each move, `commit` when the value is
   * set (the pointer lifts, or a key). Needs `min` and `max`.
   */
  slide?: { input: (value: number) => void; commit: (value: number) => void };
}

/** A command or an on/off setting of the subject: a Button. */
export interface ButtonOption extends Base {
  kind: 'button';
  icon?: IconComponent;
  pressed?: boolean;
  onclick: () => void;
}

/** A color (v2 ticket 17): swatches, and `auto` for the default color (null). */
export interface ColorOption extends Base {
  kind: 'color';
  value: string | null;
  auto: string;
  swatches: { color: string; name: string }[];
  onchange: (value: string | null) => void;
}

/** A part of a group's panel: a title (with a switch if it can be on or off) and its options. */
export interface ToolbarSection {
  id: string;
  title: string;
  toggle?: { checked: boolean; onchange: (checked: boolean) => void };
  options: ToolbarOption[];
}

/** A button that opens a panel of more options, in parts (v2 ticket 17: the trims). */
export interface GroupOption extends Base {
  kind: 'group';
  sections: ToolbarSection[];
}

export type ToolbarOption = SelectOption | ChoiceOption | NumberOption | ButtonOption | ColorOption | GroupOption;

export interface ToolbarSubject {
  /** What the options are of: "Design", or the name of the selected part. */
  title: string;
  /** `design`: nothing is selected. `part`: a part is selected; the toolbar can clear the selection. */
  kind: 'design' | 'part';
  options: ToolbarOption[];
}
