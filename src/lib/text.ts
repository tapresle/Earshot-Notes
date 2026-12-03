const EDGE_WHITE_SPACE = /^\p{White_Space}+|\p{White_Space}+$/gu;

export function trimWhiteSpace(text: string): string {
  return text.replace(EDGE_WHITE_SPACE, "");
}
