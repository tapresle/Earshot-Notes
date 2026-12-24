export interface TextRange {
  start: number;
  end: number;
}

function wholeLineStart(text: string, passage: string): number {
  const at = `\n${text}\n`.indexOf(`\n${passage}\n`);
  return at === -1 ? text.indexOf(passage) : at;
}

export function findPassage(text: string, passage: string): TextRange {
  const start = wholeLineStart(text, passage);
  return start === -1 ? { start: 0, end: 0 } : { start, end: start + passage.length };
}
