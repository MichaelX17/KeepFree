export interface RGB {
  r: number;
  g: number;
  b: number;
}

const clampByte = (n: number) => Math.max(0, Math.min(255, Math.round(n)));

export function parseHex(hex: string): RGB | null {
  const cleaned = hex.trim().replace(/^#/, "");
  if (/^[0-9a-fA-F]{3}$/.test(cleaned)) {
    return {
      r: parseInt(cleaned[0] + cleaned[0], 16),
      g: parseInt(cleaned[1] + cleaned[1], 16),
      b: parseInt(cleaned[2] + cleaned[2], 16),
    };
  }
  if (/^[0-9a-fA-F]{6}$/.test(cleaned)) {
    return {
      r: parseInt(cleaned.slice(0, 2), 16),
      g: parseInt(cleaned.slice(2, 4), 16),
      b: parseInt(cleaned.slice(4, 6), 16),
    };
  }
  return null;
}

export function normalizeHex(hex: string, fallback: string): string {
  const parsed = parseHex(hex);
  return parsed ? rgbToHex(parsed) : fallback;
}

export function rgbToHex({ r, g, b }: RGB): string {
  return (
    "#" +
    [r, g, b]
      .map((v) => clampByte(v).toString(16).padStart(2, "0"))
      .join("")
  );
}

export function rgba({ r, g, b }: RGB, alpha: number): string {
  const a = Math.max(0, Math.min(1, alpha));
  return `rgba(${clampByte(r)}, ${clampByte(g)}, ${clampByte(b)}, ${Number(
    a.toFixed(3)
  )})`;
}

export function mix(c1: RGB, c2: RGB, weight: number): RGB {
  const w = Math.max(0, Math.min(1, weight));
  return {
    r: clampByte(c1.r + (c2.r - c1.r) * w),
    g: clampByte(c1.g + (c2.g - c1.g) * w),
    b: clampByte(c1.b + (c2.b - c1.b) * w),
  };
}

/** Alpha-blend a foreground color with alpha over an opaque background. */
export function compositeOver(fg: RGB, alpha: number, bg: RGB): RGB {
  const a = Math.max(0, Math.min(1, alpha));
  return {
    r: clampByte(fg.r * a + bg.r * (1 - a)),
    g: clampByte(fg.g * a + bg.g * (1 - a)),
    b: clampByte(fg.b * a + bg.b * (1 - a)),
  };
}

/** WCAG 2.1 relative luminance (0 = black, 1 = white). */
export function relativeLuminance({ r, g, b }: RGB): number {
  const toLinear = (c: number) => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  };
  return 0.2126 * toLinear(r) + 0.7152 * toLinear(g) + 0.0722 * toLinear(b);
}

/** WCAG 2.1 contrast ratio between two opaque colors (1..21). */
export function contrastRatio(c1: RGB, c2: RGB): number {
  const l1 = relativeLuminance(c1);
  const l2 = relativeLuminance(c2);
  const lighter = Math.max(l1, l2);
  const darker = Math.min(l1, l2);
  return (lighter + 0.05) / (darker + 0.05);
}

export function isLightColor(rgb: RGB): boolean {
  return relativeLuminance(rgb) > 0.34;
}

const INK_DARK: RGB = { r: 9, g: 18, b: 36 };
const INK_LIGHT: RGB = { r: 248, g: 250, b: 255 };
const PURE_WHITE: RGB = { r: 255, g: 255, b: 255 };
const PURE_BLACK: RGB = { r: 5, g: 8, b: 18 };

/** Pick whichever of dark or light ink has higher contrast on `bg`. */
export function bestTextOn(
  bg: RGB,
  darkCandidate: RGB = INK_DARK,
  lightCandidate: RGB = PURE_WHITE
): RGB {
  return contrastRatio(darkCandidate, bg) >= contrastRatio(lightCandidate, bg)
    ? darkCandidate
    : lightCandidate;
}

/**
 * Adjust `fg` toward white or dark ink so it achieves at least `minRatio`
 * contrast against `bg`, preserving its hue as much as possible.
 */
export function ensureContrast(fg: RGB, bg: RGB, minRatio: number): RGB {
  if (contrastRatio(fg, bg) >= minRatio) {
    return fg;
  }

  const towardLight = contrastRatio(PURE_WHITE, bg) >= contrastRatio(PURE_BLACK, bg);
  const target = towardLight ? INK_LIGHT : INK_DARK;

  // Binary search minimal blend toward target
  let lo = 0;
  let hi = 1;
  let best = target;
  for (let i = 0; i < 14; i++) {
    const mid = (lo + hi) / 2;
    const candidate = mix(fg, target, mid);
    if (contrastRatio(candidate, bg) >= minRatio) {
      best = candidate;
      hi = mid;
    } else {
      lo = mid;
    }
  }

  if (contrastRatio(best, bg) >= minRatio) {
    return best;
  }

  // Fallback to pure white/black if near-neutral target wasn't enough
  const extreme = towardLight ? PURE_WHITE : PURE_BLACK;
  return contrastRatio(extreme, bg) > contrastRatio(best, bg) ? extreme : best;
}

/** Lighten (amount > 0) or darken (amount < 0) a color. */
export function shiftTone(rgb: RGB, amount: number): RGB {
  if (amount >= 0) {
    return mix(rgb, PURE_WHITE, amount);
  }
  return mix(rgb, PURE_BLACK, -amount);
}
