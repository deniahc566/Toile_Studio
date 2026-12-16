// Measurements as the inspector shows them. The engine gives mm and mm².

/** "412.5 mm": one decimal. */
export function formatLength(mm: number): string {
  return `${mm.toFixed(1)} mm`;
}

/** "740.0 cm²": pattern pieces are easier to read in cm² than in mm². */
export function formatArea(mm2: number): string {
  return `${(mm2 / 100).toFixed(1)} cm²`;
}

/** "Add piece" -> "add piece", for "Undo add piece". */
export function lowerFirst(text: string): string {
  return text.charAt(0).toLowerCase() + text.slice(1);
}
