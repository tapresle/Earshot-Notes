import { trimWhiteSpace } from "../../lib/text";

export function instructionLength(text: string): number {
  return [...trimWhiteSpace(text)].length;
}
