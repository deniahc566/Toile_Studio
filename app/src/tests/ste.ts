// The ASD-STE100 rules that a test can check in an English catalog (ticket 62; the writing guide:
// design-system/project/01-writing.md, the rules marked ✓): no contraction, no "please", "simply"
// or "just", no -ing form except the technical names, and sentences of 20 words or fewer for an
// instruction, 25 for a description. A problem is "key: what: text".

/** Technical names that end in -ing (STE: technical names), and words that only look like -ing forms. */
const TECHNICAL = new Set(['bending', 'shirting', 'suiting', 'cutting', 'stitching', 'facing', 'interfacing', 'lining', 'string', 'nothing', 'thing']);
/** The verbs that start an instruction (a procedural sentence). */
const INSTRUCTION =
  /^(Add|Change|Click|Cut|Delete|Do|Draw|Drag|Export|Glue|Hang|Hold|Make|Mark|Measure|Move|Open|Press|Print|Put|Reload|Select|Show|Slowly|Start|Stop|Tap|Then|Try|Type|Update|Use|Weigh)\b/;

export function steProblems(catalog: Readonly<Record<string, string>>, skip: (key: string) => boolean = () => false): string[] {
  const problems: string[] = [];
  for (const [key, text] of Object.entries(catalog)) {
    if (skip(key)) continue;
    if (/n't\b|'(re|ve|ll|m|d)\b|\b(it|that|there|what|let)'s\b/i.test(text)) problems.push(`${key}: a contraction: ${text}`);
    if (/\b(please|simply|just)\b/i.test(text)) problems.push(`${key}: a word to avoid: ${text}`);
    for (const word of text.match(/\b[A-Za-z]+ing\b/g) ?? []) {
      if (!TECHNICAL.has(word.toLowerCase())) problems.push(`${key}: an -ing form ("${word}"): ${text}`);
    }
    for (const sentence of text.split(/(?<=[.!?:])\s+/)) {
      const words = sentence.split(/\s+/).filter((word) => /[A-Za-z0-9{]/.test(word)).length;
      const limit = INSTRUCTION.test(sentence) ? 20 : 25;
      if (words > limit) problems.push(`${key}: ${words} words (${limit} or fewer): ${sentence}`);
    }
  }
  return problems;
}
