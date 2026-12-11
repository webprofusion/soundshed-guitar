/**
 * The order names are listed in, the same in both UIs (the native UI's is CompareNames in
 * core/src/uiclient/NameOrder.h; keep the two in step). Leading and trailing spaces do not
 * count, ASCII letters compare without case, and a run of digits compares as a number, so
 * "Amp 2" comes before "Amp 10". Everything else compares by character code, which puts
 * punctuation and digits before letters.
 */

const ZERO = 48;
const NINE = 57;

function isDigit(code: number): boolean {
  return code >= ZERO && code <= NINE;
}

function lower(code: number): number {
  return code >= 65 && code <= 90 ? code + 32 : code;
}

/** Negative when `a` lists before `b`, positive when after, zero when they list as one. */
export function compareNames(left: string, right: string): number {
  const a = left.replace(/^[ \t-\r]+|[ \t-\r]+$/g, "");
  const b = right.replace(/^[ \t-\r]+|[ \t-\r]+$/g, "");
  let i = 0;
  let j = 0;
  while (i < a.length && j < b.length) {
    const ca = a.charCodeAt(i);
    const cb = b.charCodeAt(j);
    if (isDigit(ca) && isDigit(cb)) {
      while (i < a.length && a.charCodeAt(i) === ZERO) i += 1;
      while (j < b.length && b.charCodeAt(j) === ZERO) j += 1;
      const startA = i;
      const startB = j;
      while (i < a.length && isDigit(a.charCodeAt(i))) i += 1;
      while (j < b.length && isDigit(b.charCodeAt(j))) j += 1;
      const digitsA = a.slice(startA, i);
      const digitsB = b.slice(startB, j);
      if (digitsA.length !== digitsB.length) return digitsA.length < digitsB.length ? -1 : 1;
      if (digitsA !== digitsB) return digitsA < digitsB ? -1 : 1;
      continue;
    }
    const la = lower(ca);
    const lb = lower(cb);
    if (la !== lb) return la < lb ? -1 : 1;
    i += 1;
    j += 1;
  }
  const leftA = a.length - i;
  const leftB = b.length - j;
  return leftA === leftB ? 0 : leftA < leftB ? -1 : 1;
}
