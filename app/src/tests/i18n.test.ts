// The catalogs and the language (ticket 39): both languages have every key, every key is used, the
// engine's keys have a text, numbers follow the language, and the Vietnamese text follows the
// simple Vietnamese rules that a test can check (no "Hãy", no "bạn", QĐ 1989 tone marks, NFC,
// sentences of 35 syllables or fewer).
/// <reference types="node" />
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterEach, describe, expect, it } from 'vitest';
import { messageKeys } from '../generated/toile_web.js';
import { en } from '../i18n/en.js';
import { vi } from '../i18n/vi.js';
import {
  LOCALE_KEY,
  catalogs,
  engineText,
  errorText,
  locale,
  count,
  num,
  placementPointName,
  plain,
  setLocale,
  startLocale,
  t,
} from '../i18n/i18n.svelte.js';
import { formatArea, formatLength } from '../format.js';
import { formatZoom } from '../pattern/zoom.js';
import { evaluate } from '@toile/ui';
import { openNodeEngine } from './wasm-node.js';

const src = join(dirname(fileURLToPath(import.meta.url)), '..');

/** The text of every source file of the app (not the tests, the catalogs or the generated glue). */
function sources(dir = src): string {
  let text = '';
  for (const name of readdirSync(dir)) {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) {
      if (!['tests', 'generated'].includes(name)) text += sources(path);
    } else if (/\.(ts|svelte)$/.test(name) && !name.endsWith('.test.ts') && !['en.ts', 'vi.ts'].includes(name)) {
      text += readFileSync(path, 'utf8');
    }
  }
  return text;
}

/** The names of the values in a text (`{name}`; with `plurals`, also `{count|…|…}`). */
function placeholders(text: string, plurals = true): string[] {
  const pattern = plurals ? /\{(\w+)(?:\|[^{}]*)?\}/g : /\{(\w+)\}/g;
  return [...new Set([...text.matchAll(pattern)].map((m) => m[1]))].sort();
}

/** Texts that are the same in both languages: names of products, formats and languages, numbers and units. */
const SAME = new Set([
  'language.en',
  'language.vi',
  'preset.denim.name',
  'project.fileFailed',
  'seam.side',
  'fabric.grams',
]);

afterEach(() => setLocale('en', null));

describe('the catalogs (ticket 39)', () => {
  it('have the same keys and the same values in both languages, in NFC, and no empty text', () => {
    expect(Object.keys(vi).sort()).toEqual(Object.keys(en).sort());
    for (const key of Object.keys(en) as (keyof typeof en)[]) {
      for (const text of [en[key], vi[key]]) {
        expect(text.trim(), key).not.toBe('');
        expect(text, key).toBe(text.normalize('NFC'));
      }
      // The same values; a value that English needs only for a plural ("{count|piece|pieces}") can be missing in Vietnamese.
      const own = placeholders(vi[key]);
      expect(own.filter((name) => !placeholders(en[key]).includes(name)), key).toEqual([]);
      expect(placeholders(en[key], false).filter((name) => !own.includes(name)), key).toEqual([]);
      // A text that is only values (a preset's shared source, `{alam}`, ticket 45) is the same too.
      const onlyValues = en[key].replace(/\{[^{}]*\}/g, '').trim() === '';
      if (!SAME.has(key) && !onlyValues) expect(vi[key], `${key} is not translated`).not.toBe(en[key]);
    }
  });

  it('have a text for every key that the engine gives', () => {
    openNodeEngine();
    const keys = messageKeys();
    expect(keys.length).toBeGreaterThan(100);
    const missing = keys.filter((key) => !(key in en) || !(key in vi));
    expect(missing).toEqual([]);
  });

  it('have no key that nothing uses', () => {
    openNodeEngine();
    const engine = new Set(messageKeys());
    const text = sources();
    const unused = Object.keys(en).filter((key) => !engine.has(key) && !text.includes(`'${key}'`));
    expect(unused).toEqual([]);
  });

  it('the English text follows the STE rules that a test can check (ticket 62)', () => {
    // Technical names may end in -ing (STE: technical names); "string" and the like are not -ing forms.
    const technical = new Set(['bending', 'shirting', 'suiting', 'string', 'nothing', 'thing']);
    // Verbs that start an instruction (a procedural sentence: 20 words or fewer).
    const instruction = /^(Add|Change|Click|Cut|Delete|Do|Draw|Drag|Export|Glue|Hang|Hold|Make|Mark|Measure|Move|Open|Press|Print|Put|Reload|Select|Show|Slowly|Start|Stop|Tap|Then|Try|Type|Update|Use|Weigh)\b/;
    const problems: string[] = [];
    for (const [key, text] of Object.entries(en)) {
      // The sources of the library fabrics (`preset.*` and their shared `source.*` texts) are
      // references (names of papers and tests, how a value was found), not instructions.
      if (key.startsWith('preset.') || key.startsWith('source.')) continue;
      if (/n't\b|'(re|ve|ll|m|d)\b|\b(it|that|there|what|let)'s\b/i.test(text)) problems.push(`${key}: a contraction: ${text}`);
      if (/\b(please|simply|just)\b/i.test(text)) problems.push(`${key}: a word to avoid: ${text}`);
      for (const word of text.match(/\b[A-Za-z]+ing\b/g) ?? []) {
        if (!technical.has(word.toLowerCase())) problems.push(`${key}: an -ing form ("${word}"): ${text}`);
      }
      for (const sentence of text.split(/(?<=[.!?:])\s+/)) {
        const words = sentence.split(/\s+/).filter((word) => /[A-Za-z0-9{]/.test(word)).length;
        const limit = instruction.test(sentence) ? 20 : 25;
        if (words > limit) problems.push(`${key}: ${words} words (${limit} or fewer): ${sentence}`);
      }
    }
    expect(problems).toEqual([]);
  });

  it('the Vietnamese text follows the rules that a test can check', () => {
    const problems: string[] = [];
    for (const [key, full] of Object.entries(vi)) {
      // Words that only look like a rule's word: "thiết bị" (device), "chuẩn bị" (prepare); a
      // version ("bản 17.5") keeps its point.
      const text = full.replace(/thiết bị|chuẩn bị/giu, '…').replace(/bản \d+(\.\d+)+/gu, '…');
      // An instruction starts with the verb: no "Hãy", "Vui lòng", "Bạn có thể", "chỉ cần"; no "bạn".
      if (/(^|[^\p{L}])(hãy|vui lòng|bạn|chỉ cần)([^\p{L}]|$)/iu.test(text)) problems.push(`${key}: a word of the rules: ${text}`);
      // A common word before a rare Sino-Vietnamese one.
      if (/sử dụng|yêu cầu/iu.test(text)) problems.push(`${key}: "dùng", "cần": ${text}`);
      // Active voice: no "được" or "bị" for the passive.
      if (/(^|[^\p{L}])(được|bị)([^\p{L}]|$)/iu.test(text)) problems.push(`${key}: "được" or "bị": ${text}`);
      // QĐ 1989: the tone mark on the main vowel ("hoà", "xoá", "thuỷ", "khoẻ"), not "hòa", "xóa", "thủy".
      if (/[óòỏõọ][ae]|[úùủũụ]y/iu.test(text.normalize('NFC'))) problems.push(`${key}: the tone mark of QĐ 1989: ${text}`);
      // A decimal comma: no "3.4" in Vietnamese (codes such as #1f2a44 and names such as "11:21" are not numbers).
      if (/(^|[^\w#.])\d+\.\d+(?![\w.])/u.test(text)) problems.push(`${key}: a decimal point: ${text}`);
      // 35 syllables or fewer in a sentence.
      for (const sentence of text.split(/(?<=[.!?:])\s+/)) {
        const syllables = sentence.split(/\s+/).filter((word) => /\p{L}/u.test(word)).length;
        if (syllables > 35) problems.push(`${key}: ${syllables} syllables: ${sentence}`);
      }
    }
    expect(problems).toEqual([]);
  });
});

describe('the language', () => {
  it('starts in the saved language, else in the browser language, and keeps the choice', () => {
    const memory = new Map<string, string>();
    const store = { getItem: (key: string) => memory.get(key) ?? null, setItem: (key: string, value: string) => void memory.set(key, value) };
    expect(startLocale(store, ['vi-VN', 'en'])).toBe('vi');
    expect(startLocale(store, ['de'])).toBe('en');
    setLocale('vi', store);
    expect(memory.get(LOCALE_KEY)).toBe('vi');
    expect(startLocale(store, ['en-US'])).toBe('vi');
    memory.set(LOCALE_KEY, 'fr');
    expect(startLocale(store, ['en-US'])).toBe('en');
    // No localStorage: the browser's language, and a choice stays for the session.
    const broken = {
      getItem: () => {
        throw new Error('blocked');
      },
      setItem: () => {
        throw new Error('blocked');
      },
    };
    expect(startLocale(broken, ['vi'])).toBe('vi');
    setLocale('en', broken);
    expect(locale()).toBe('en');
  });

  it('writes numbers with a decimal comma in Vietnamese, and fields take a comma and a point', () => {
    expect([formatLength(412.5), formatArea(74000), formatZoom(0.085), num(3.4, 1), plain(0.15)]).toEqual([
      '412.5 mm',
      '740.0 cm²',
      '8.5 %',
      '3.4',
      '0.15',
    ]);
    setLocale('vi', null);
    expect([formatLength(412.5), formatArea(74000), formatZoom(0.085), num(3.4, 1), plain(0.15)]).toEqual([
      '412,5 mm',
      '740,0 cm²',
      '8,5 %',
      '3,4',
      '0,15',
    ]);
    expect(evaluate('3,4')).toBe(3.4);
    expect(evaluate('3.4')).toBe(3.4);
  });

  it('writes a count with a narrow space between groups of three digits in both languages (ticket 62)', () => {
    expect([count(7), count(795.9), count(1509), count(1234567), count(-2500)]).toEqual(['7', '796', '1\u202f509', '1\u202f234\u202f567', '−2\u202f500']);
    setLocale('vi', null);
    expect(count(1509)).toBe('1\u202f509');
  });

  it('shows the engine messages in the language: keys, values and the names of values', () => {
    const message = {
      key: 'error.fabricValueNotValid',
      values: { value: { key: 'fabricValue.thickness' }, min: 0.01, max: 20, unit: ' mm' },
    };
    expect(engineText(message)).toBe('The thickness is not valid. Type a value from 0.01 to 20 mm.');
    expect(t('undo.addPiece')).toBe('Add piece');
    setLocale('vi', null);
    expect(engineText(message)).toBe('Giá trị độ dày không hợp lệ. Gõ một giá trị từ 0,01 đến 20 mm.');
    expect(engineText({ key: 'undo.addPiece' })).toBe('Thêm chi tiết');
    expect(placementPointName('torso-front')).toBe('Thân, phía trước');
    expect(t('seam.unequal', { tag: 'S2', difference: formatLength(3.4) })).toBe(
      'Hai cạnh của đường may S2 không dài bằng nhau. Chênh lệch: 3,4 mm.',
    );
  });

  it('a refused command shows its message in the language in use', () => {
    const engine = openNodeEngine();
    const refusal = () => {
      try {
        engine.dispatch({ type: 'renamePiece', piece: 42, name: 'Back' });
      } catch (error) {
        return errorText(error, 'engine.refused');
      }
      return null;
    };
    engine.dispatch({ type: 'newProject', name: 'Untitled' });
    expect(refusal()).toBe('Piece 42 is not in the project.');
    setLocale('vi', null);
    expect(refusal()).toBe('Dự án không có chi tiết 42.');
    // An error without an engine message shows the general text, not its English text.
    expect(errorText(new Error('Internal detail'), 'engine.refused')).toBe('Bộ máy không thể làm việc này.');
  });

  it('every catalog has a text for each key of the other (the type checks it too)', () => {
    expect(Object.keys(catalogs.vi).length).toBe(Object.keys(catalogs.en).length);
  });
});
