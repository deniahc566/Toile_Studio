/**
 * Number entry for Toile fields.
 *
 * People type values the way a pattern maker writes them: `412`, `412.5`, `412,5`, `400+12`,
 * `2*206`, `16in`, `41.2cm`. `evaluate` reads such text and gives the value in the field's unit,
 * or `null` if the text is not a value. It uses no `eval`.
 */
/** Length units in millimeters. */
const LENGTH_MM = { mm: 1, cm: 10, m: 1000, in: 25.4, '"': 25.4 };
function tokenize(text, unit) {
    const tokens = [];
    let i = 0;
    while (i < text.length) {
        const ch = text[i];
        if (ch === ' ') {
            i++;
            continue;
        }
        if ('+-*/()'.includes(ch)) {
            tokens.push({ kind: 'op', value: ch });
            i++;
            continue;
        }
        if (ch === '×') {
            tokens.push({ kind: 'op', value: '*' });
            i++;
            continue;
        }
        const num = /^(\d+(?:[.,]\d*)?|[.,]\d+)/.exec(text.slice(i));
        if (!num)
            return null;
        let value = Number(num[1].replace(',', '.'));
        i += num[1].length;
        while (text[i] === ' ')
            i++;
        const suffix = /^(mm|cm|in|m|"|%|°|deg)/.exec(text.slice(i));
        if (suffix) {
            const s = suffix[1];
            i += s.length;
            if (s in LENGTH_MM) {
                if (!unit || !(unit in LENGTH_MM)) {
                    if (s !== unit)
                        return null;
                }
                else {
                    value = (value * LENGTH_MM[s]) / LENGTH_MM[unit];
                }
            }
            else if (s !== unit && !(s === 'deg' && unit === '°')) {
                return null;
            }
        }
        tokens.push({ kind: 'num', value });
    }
    return tokens;
}
/** Reads an arithmetic value. `unit` is the field's unit; other length units are converted to it. */
export function evaluate(text, unit) {
    const list = tokenize(text.trim().toLowerCase(), unit);
    if (!list || list.length === 0)
        return null;
    const tokens = list;
    let pos = 0;
    const peek = () => tokens[pos];
    function primary() {
        const t = tokens[pos++];
        if (!t)
            return null;
        if (t.kind === 'num')
            return t.value;
        if (t.value === '-') {
            const v = primary();
            return v === null ? null : -v;
        }
        if (t.value === '+')
            return primary();
        if (t.value === '(') {
            const v = sum();
            const close = tokens[pos++];
            if (v === null || !close || close.kind !== 'op' || close.value !== ')')
                return null;
            return v;
        }
        return null;
    }
    function product() {
        let left = primary();
        while (left !== null) {
            const t = peek();
            if (!t || t.kind !== 'op' || (t.value !== '*' && t.value !== '/'))
                break;
            pos++;
            const right = primary();
            if (right === null)
                return null;
            left = t.value === '*' ? left * right : left / right;
        }
        return left;
    }
    function sum() {
        let left = product();
        while (left !== null) {
            const t = peek();
            if (!t || t.kind !== 'op' || (t.value !== '+' && t.value !== '-'))
                break;
            pos++;
            const right = product();
            if (right === null)
                return null;
            left = t.value === '+' ? left + right : left - right;
        }
        return left;
    }
    const value = sum();
    if (value === null || pos !== tokens.length || !Number.isFinite(value))
        return null;
    return value;
}
/** Number of decimals that a step needs: 1 → 0, 0.5 → 1, 0.25 → 2. */
export function decimalsOf(step) {
    if (!Number.isFinite(step) || Number.isInteger(step))
        return 0;
    const text = String(step);
    const exp = /e-(\d+)$/.exec(text);
    if (exp)
        return Number(exp[1]);
    return text.split('.')[1]?.length ?? 0;
}
/** Rounds in decimal, so 1.005 → 1.01 (a plain `Math.round(v * 100) / 100` gives 1). */
export function roundTo(value, decimals) {
    if (!Number.isFinite(value))
        return value;
    const shift = (n, by) => {
        const [mantissa, exp = '0'] = String(n).split('e');
        return Number(`${mantissa}e${Number(exp) + by}`);
    };
    return shift(Math.round(shift(value, decimals)), -decimals);
}
export function clamp(value, min = -Infinity, max = Infinity) {
    return Math.min(max, Math.max(min, value));
}
/** Fixed decimals, never "-0". */
export function format(value, decimals) {
    const text = roundTo(value, decimals).toFixed(decimals);
    return /^-0(\.0+)?$/.test(text) ? text.slice(1) : text;
}
