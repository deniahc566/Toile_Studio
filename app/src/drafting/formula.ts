// The words of "How it is drafted" (v2 ticket 14): a step's name and value, and its formulas with
// the names a tailor reads ("Vòng ngực / 4 + cử động ngực", not "bust / 4 + chestEase"). The
// engine gives the steps (toile_engine::Drafting); the catalogs give the names. A point is its
// letters. A template or a detail that uses a name without a text fails a test
// (tests/Drafting.test.ts): its keys are in `textKeys` of the templates and details.
import type { DraftingFormula, DraftingStep } from '../generated/toile_web.js';
import { engineText, locale, plain, t, type MessageKey } from '../i18n/i18n.svelte.js';
import { NOTES_EN, NOTES_VI } from './notes.js';

/** The functions of the formula language (crates/engine/src/template/expr.rs), with their names. */
export const FUNCTIONS: Readonly<Record<string, MessageKey>> = {
  min: 'formula.fn.min',
  max: 'formula.fn.max',
  abs: 'formula.fn.abs',
  sqrt: 'formula.fn.sqrt',
  hypot: 'formula.fn.hypot',
  angle: 'formula.fn.angle',
  sin: 'formula.fn.sin',
  cos: 'formula.fn.cos',
  clamp: 'formula.fn.clamp',
};

/** A point's coordinate in a formula: "S across". */
const COORDINATES = { x: 'drafting.x', y: 'drafting.y' } as const;

/** Names, numbers and marks of a formula. */
const TOKEN = /([A-Za-z_]\w*(?:\.[A-Za-z_]\w*)*)|(\d+(?:\.\d+)?|\.\d+)|(\S)/g;

/** What the words need of the design: the kinds of its names and its body. */
export interface FormulaContext {
  /** The kind of step of each measurement, option and value name. */
  kinds: ReadonlyMap<string, DraftingStep['kind']>;
  /** A man's bust is his chest. */
  male: boolean;
}

export function formulaContext(steps: readonly DraftingStep[], male: boolean): FormulaContext {
  const named = steps.filter((s) => s.kind === 'measurement' || s.kind === 'option' || s.kind === 'value');
  return { kinds: new Map(named.map((s) => [s.name, s.kind])), male };
}

const text = (key: string) => engineText({ key });

/** A name in the middle of a sentence or a formula. */
const lowerFirst = (name: string) => name.charAt(0).toLocaleLowerCase(locale()) + name.slice(1);
const upperFirst = (name: string) => name.charAt(0).toLocaleUpperCase(locale()) + name.slice(1);

function measurementName(name: string, male: boolean): string {
  return male && name === 'bust' ? t('body.chest') : text(`measurement.${name}`);
}

/** The name of an edge of a piece: "Front armhole", "Vòng nách thân trước". */
export function edgeName(piece: string, edge: string): string {
  const values = { piece: lowerFirst(text(`designPiece.${piece}`)), edge: lowerFirst(text(`designEdge.${edge}`)) };
  return upperFirst(t('drafting.edgeName', values));
}

/** The name of a step. */
export function stepName(step: DraftingStep, context: FormulaContext): string {
  switch (step.kind) {
    case 'measurement':
      return measurementName(step.name, context.male);
    case 'option':
      return text(`designOption.${step.name}`);
    case 'value':
      return text(`designValue.${step.name}`);
    case 'point':
      return t('drafting.pointName', { point: step.name });
    case 'edge':
      return edgeName(step.piece!, step.name);
    case 'curve':
      return t('drafting.curveName', { from: step.name, to: step.to!, piece: lowerFirst(text(`designPiece.${step.piece}`)) });
  }
}

/** The label of a name of a formula, and whether it is words (which have no capital in the middle of a formula). */
function reference(name: string, context: FormulaContext): { label: string; words: boolean } {
  const [base, member] = name.split('.');
  if (member === 'x' || member === 'y') return { label: t(COORDINATES[member], { point: base }), words: false };
  if (member !== undefined) return { label: edgeName(base, member), words: true };
  const kind = context.kinds.get(name);
  if (kind === 'measurement') return { label: measurementName(name, context.male), words: true };
  if (kind === 'option') return { label: text(`designOption.${name}`), words: true };
  return { label: text(`designValue.${name}`), words: true };
}

/** A formula of a template with the names a tailor reads and the numbers of the language. */
export function formulaText(formula: string, context: FormulaContext): string {
  const tokens = [...formula.matchAll(TOKEN)];
  let out = '';
  let previous = '';
  tokens.forEach(([token, name, number, mark], index) => {
    if (name !== undefined && tokens[index + 1]?.[0] === '(' && Object.hasOwn(FUNCTIONS, name)) {
      const label = t(FUNCTIONS[name]);
      out += out ? label : upperFirst(label);
    } else if (name !== undefined) {
      const { label, words } = reference(name, context);
      // A capital stays at the start of the formula, also after a bracket.
      out += words && /[\p{L}\d]/u.test(out) ? lowerFirst(label) : label;
    } else if (number !== undefined) {
      out += plain(Number(number));
    } else if (mark === ',') {
      out += t('formula.argumentSeparator');
    } else if (mark === '(' || mark === ')') {
      out += mark;
    } else {
      const sign = mark === '-' ? '−' : mark === '*' ? '×' : mark;
      // A minus with nothing before it is the sign of the number after it.
      const unary = mark === '-' && ['', '(', ',', '+', '-', '*', '/'].includes(previous);
      out += unary ? sign : ` ${sign} `;
    }
    previous = token;
  });
  return out;
}

/** A number of the pattern, to 0.1 mm at most, in the language of the user. */
const short = (value: number) => plain(Math.round(value * 100) / 100 + 0);

type Unit = 'cm' | '%' | 'deg' | 'ratio';

/** The unit of a value: a direction (`angle(…)`), a ratio (its name ends in "Ratio") or a length. */
function unitOf(step: DraftingStep): Unit {
  if (step.unit) return step.unit;
  if (step.kind === 'value' && step.formulas[0]?.text.startsWith('angle(')) return 'deg';
  return step.kind === 'value' && step.name.endsWith('Ratio') ? 'ratio' : 'cm';
}

function amount(value: number, unit: Unit): string {
  if (unit === 'deg') return `${short(Math.round(value))}°`;
  if (unit === '%') return `${short(value)} %`;
  return unit === 'ratio' ? short(value) : `${short(value)} cm`;
}

/** The value of a step for the current body and options; "" for a curve (its formulas have values). */
export function stepValue(step: DraftingStep): string {
  const { value } = step;
  if (value === undefined || value === null) return '';
  if (typeof value === 'string') return text(`designChoice.${step.name}.${value}`);
  if (typeof value === 'number') return amount(value, unitOf(step));
  return t('drafting.pointValue', { x: amount(value.x, 'cm'), y: amount(value.y, 'cm') });
}

/** The value of one formula of a curve: degrees for a direction, cm for a handle's length. */
export function formulaValue(formula: DraftingFormula): string {
  return amount(formula.value, formula.part === 'start' || formula.part === 'end' ? 'deg' : 'cm');
}

/** A note of a template file in the language of the user (notes.ts), else as the file writes it. */
export function noteText(note: string): string {
  const notes = locale() === 'vi' ? NOTES_VI : NOTES_EN;
  return Object.hasOwn(notes, note) ? notes[note] : note;
}

/** True if the file says that its source was not read itself: it must not show as checked. */
export function unchecked(reached: string | undefined): boolean {
  return /search summary|not opened/i.test(reached ?? '');
}
