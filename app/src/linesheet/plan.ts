// What the line sheet shows (v2 ticket 12): each design in each of its colorways, with its names.
// Pure.
import type { ColorwaySnapshot, DesignSnapshot, FabricId } from '../generated/toile_web.js';

/** One cell of the line sheet: a design in one of its colorways. */
export interface SheetEntry {
  design: number;
  name: string;
  /** Null: the design has no colorways; it shows as it is. */
  colorway: ColorwaySnapshot | null;
  /** What the design is: "T-shirt · Size M". */
  detail: string;
  /** The fabrics of its pieces, "Cotton jersey, Denim". */
  fabric: string;
}

export interface SheetTexts {
  /** The name of a fabric of the project (null: the default fabric). */
  fabric: (id: FabricId | null) => string;
  /** What the design is (its template and size). */
  detail: (design: DesignSnapshot) => string;
}

export function sheetEntries(designs: readonly DesignSnapshot[], texts: SheetTexts): SheetEntry[] {
  return designs.flatMap((design) => {
    const own = new Set(design.pieces);
    const looks = design.colorways.length > 0 ? design.colorways : [null];
    return looks.map((colorway) => {
      const worn = (colorway?.pieces ?? design.look).filter((entry) => own.has(entry.piece));
      const fabric = [...new Set(worn.map((entry) => texts.fabric(entry.fabric ?? null)))].join(', ');
      return { design: design.id, name: design.name, colorway, detail: texts.detail(design), fabric };
    });
  });
}
