/**
 * Reads a typed number as a decimal string, or null when it is unclear.
 *
 * Whole amounts, such as Rupiah, have no decimals, so "2.900" and "2,900" both
 * mean 2900. Elsewhere a comma groups thousands and a dot marks decimals.
 * "0,5" and "2900.50" for a whole amount are refused rather than misread.
 */
export function parseNumber(text: string, whole: boolean): string | null {
  const typed = text.trim();
  const pattern = whole
    ? /^([1-9]\d{0,2}([.,]\d{3})+|\d+)$/
    : /^([1-9]\d{0,2}(,\d{3})+|\d+)(\.\d+)?$/;
  if (!pattern.test(typed)) return null;
  return typed.replace(whole ? /[.,]/g : /,/g, "");
}

/** Like `parseNumber`, for amounts that must be above zero. */
export function parsePositive(text: string, whole: boolean): string | null {
  const value = parseNumber(text, whole);
  return value !== null && Number(value) > 0 ? value : null;
}
