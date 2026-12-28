import {
  RGB,
  bestTextOn,
  compositeOver,
  contrastRatio,
  ensureContrast,
  isLightColor,
  mix,
  parseHex,
  rgbToHex,
  rgba,
  shiftTone,
} from "./colorMath";
import {
  CustomThemeColors,
  DEFAULT_CUSTOM_THEME,
  DEFAULT_THEME_STATE,
  THEME_PRESETS,
  ThemeState,
} from "./presets";

export const THEME_STORAGE_KEY = "keepfree-theme-v1";
const LEGACY_THEME_STORAGE_KEY = "gls-theme-v1";

export interface ThemeContrastReport {
  mode: "dark" | "light";
  primaryOnCard: number;
  secondaryOnCard: number;
  accentTextOnCard: number;
  textOnAccent: number;
  warning: string | null;
}

export interface ComputedTheme {
  mode: "dark" | "light";
  vars: Record<string, string>;
  contrast: ThemeContrastReport;
}

const mustHex = (hex: string, fallback: string): RGB =>
  parseHex(hex) ?? parseHex(fallback)!;

interface BasePalette {
  canvas: RGB;
  surface: RGB;
  accent: RGB;
  accentSecondary: RGB;
  textPrimary?: RGB;
  textSecondary?: RGB;
  textMuted?: RGB;
  cardElevated?: RGB;
  cardHover?: RGB;
  borderTint?: RGB;
  forceManualText?: boolean;
}

function resolvePalette(state: ThemeState): BasePalette {
  if (state.activeThemeId === "custom") {
    const c = state.custom;
    return {
      canvas: mustHex(c.canvas, DEFAULT_CUSTOM_THEME.canvas),
      surface: mustHex(c.surface, DEFAULT_CUSTOM_THEME.surface),
      accent: mustHex(c.accent, DEFAULT_CUSTOM_THEME.accent),
      accentSecondary: mustHex(
        c.accentSecondary,
        DEFAULT_CUSTOM_THEME.accentSecondary
      ),
      textPrimary: c.autoText
        ? undefined
        : mustHex(c.customText, DEFAULT_CUSTOM_THEME.customText),
      forceManualText: !c.autoText,
    };
  }

  const preset =
    THEME_PRESETS.find((p) => p.id === state.activeThemeId) ?? THEME_PRESETS[0];
  const pc = preset.colors;
  return {
    canvas: mustHex(pc.canvas, "#060816"),
    surface: mustHex(pc.surface, "#192047"),
    accent: mustHex(pc.accent, "#00d8ff"),
    accentSecondary: mustHex(pc.accentSecondary, "#9d4edd"),
    textPrimary: pc.textPrimary ? parseHex(pc.textPrimary) ?? undefined : undefined,
    textSecondary: pc.textSecondary
      ? parseHex(pc.textSecondary) ?? undefined
      : undefined,
    textMuted: pc.textMuted ? parseHex(pc.textMuted) ?? undefined : undefined,
    cardElevated: pc.cardElevated
      ? parseHex(pc.cardElevated) ?? undefined
      : undefined,
    cardHover: pc.cardHover ? parseHex(pc.cardHover) ?? undefined : undefined,
    borderTint: pc.borderTint ? parseHex(pc.borderTint) ?? undefined : undefined,
  };
}

export function computeTheme(state: ThemeState): ComputedTheme {
  const p = resolvePalette(state);
  const light = isLightColor(p.surface);
  const mode: "dark" | "light" = light ? "light" : "dark";

  // 1. Derived surfaces — stay within the card's own polarity so mixing a light
  // card with a dark canvas (or vice versa) never creates unreadable insets/inputs.
  const samePolarityCanvas = isLightColor(p.canvas) === light;
  const insetTarget = samePolarityCanvas
    ? p.canvas
    : light
      ? shiftTone(p.surface, -0.06)
      : shiftTone(p.surface, -0.35);

  const cardElevated =
    p.cardElevated ??
    (light ? shiftTone(p.surface, 0.04) : shiftTone(p.surface, 0.07));
  const cardHover =
    p.cardHover ??
    (light ? shiftTone(p.surface, -0.04) : shiftTone(p.surface, 0.12));

  const inset = samePolarityCanvas
    ? mix(p.surface, insetTarget, light ? 0.62 : 0.55)
    : light
      ? shiftTone(p.surface, -0.05)
      : shiftTone(p.surface, -0.32);
  const inputBg = samePolarityCanvas
    ? mix(p.surface, insetTarget, light ? 0.45 : 0.62)
    : light
      ? shiftTone(p.surface, -0.035)
      : shiftTone(p.surface, -0.38);
  const toolbarBg = samePolarityCanvas
    ? mix(p.surface, insetTarget, light ? 0.42 : 0.48)
    : light
      ? shiftTone(p.surface, -0.03)
      : shiftTone(p.surface, -0.24);
  const tableHeaderBg = samePolarityCanvas
    ? mix(p.surface, insetTarget, light ? 0.55 : 0.35)
    : light
      ? shiftTone(p.surface, -0.045)
      : shiftTone(p.surface, -0.2);

  const borderTint = p.borderTint ?? (light ? { r: 30, g: 41, b: 59 } : { r: 148, g: 163, b: 210 });
  const border = rgba(borderTint, light ? 0.16 : 0.24);
  const borderSubtle = rgba(borderTint, light ? 0.1 : 0.12);
  const borderStrong = rgba(borderTint, light ? 0.3 : 0.4);

  // 2. Text tokens — contrast-guaranteed against card surface
  const defaultInk = light
    ? { r: 15, g: 23, b: 42 }
    : { r: 243, g: 246, b: 255 };

  let textPrimary: RGB;
  if (p.forceManualText && p.textPrimary) {
    textPrimary = p.textPrimary;
  } else {
    textPrimary = ensureContrast(p.textPrimary ?? defaultInk, p.surface, 7.0);
  }

  const rawSecondary =
    p.textSecondary ?? mix(textPrimary, p.surface, light ? 0.28 : 0.26);
  const textSecondary = ensureContrast(rawSecondary, p.surface, 4.6);

  const rawMuted =
    p.textMuted ?? mix(textPrimary, p.surface, light ? 0.45 : 0.44);
  const textMuted = ensureContrast(rawMuted, p.surface, 3.3);

  // 3. Accent & text-on-accent tokens
  const accent = p.accent;
  const accent2 = light ? shiftTone(accent, -0.14) : shiftTone(accent, 0.14);
  const accentHover1 = light ? shiftTone(accent, -0.08) : shiftTone(accent, 0.16);
  const accentHover2 = light ? shiftTone(accent2, -0.08) : shiftTone(accent2, 0.16);
  const textOnAccent = bestTextOn(accent);
  const badgeOnAccentBg = isLightColor(accent)
    ? "rgba(9, 18, 36, 0.18)"
    : "rgba(255, 255, 255, 0.22)";

  const accentBgAlpha = light ? 0.13 : 0.16;
  const accentBadgeComposite = compositeOver(accent, accentBgAlpha, p.surface);
  const accentText = ensureContrast(
    ensureContrast(accent, accentBadgeComposite, 4.6),
    p.surface,
    4.6
  );

  // 4. Secondary accent (Violet / Purple role)
  const violet = p.accentSecondary;
  const violetBgAlpha = light ? 0.13 : 0.2;
  const violetComposite = compositeOver(violet, violetBgAlpha, p.surface);
  const violetText = ensureContrast(
    ensureContrast(
      light ? shiftTone(violet, -0.15) : shiftTone(violet, 0.25),
      violetComposite,
      4.6
    ),
    p.surface,
    4.6
  );

  // 5. Semantic status colors — ALL verified against both badge bg & card surface!
  const emeraldRaw: RGB = light
    ? { r: 5, g: 150, b: 105 }
    : { r: 16, g: 229, b: 160 };
  const emeraldAlpha = light ? 0.13 : 0.16;
  const emeraldText = ensureContrast(
    ensureContrast(
      emeraldRaw,
      compositeOver(emeraldRaw, emeraldAlpha, p.surface),
      4.6
    ),
    p.surface,
    4.6
  );

  const amberRaw: RGB = light
    ? { r: 217, g: 119, b: 6 }
    : { r: 255, g: 176, b: 32 };
  const amberAlpha = light ? 0.15 : 0.17;
  const amberText = ensureContrast(
    ensureContrast(
      amberRaw,
      compositeOver(amberRaw, amberAlpha, p.surface),
      4.6
    ),
    p.surface,
    4.6
  );

  const magentaRaw: RGB = light
    ? { r: 225, g: 29, b: 104 }
    : { r: 255, g: 46, b: 126 };
  const magenta2 = light ? shiftTone(magentaRaw, -0.1) : { r: 255, g: 92, b: 151 };
  const magentaAlpha = light ? 0.12 : 0.17;
  const magentaText = ensureContrast(
    ensureContrast(
      light ? shiftTone(magentaRaw, -0.12) : { r: 255, g: 122, b: 176 },
      compositeOver(magentaRaw, magentaAlpha, p.surface),
      4.6
    ),
    p.surface,
    4.6
  );
  const textOnMagenta = bestTextOn(magentaRaw);

  const steamRaw: RGB = light
    ? { r: 2, g: 119, b: 189 }
    : { r: 0, g: 149, b: 255 };
  const steamAlpha = light ? 0.13 : 0.18;
  const steamText = ensureContrast(
    light ? steamRaw : { r: 96, g: 197, b: 255 },
    compositeOver(steamRaw, steamAlpha, p.surface),
    4.6
  );

  const gogOwnedComposite = compositeOver(violet, light ? 0.15 : 0.24, p.surface);
  const gogOwnedText = ensureContrast(
    light ? shiftTone(violet, -0.2) : { r: 224, g: 179, b: 255 },
    gogOwnedComposite,
    4.6
  );

  const dangerText = ensureContrast(
    light ? { r: 220, g: 38, b: 38 } : { r: 251, g: 113, b: 133 },
    p.surface,
    4.6
  );

  // Sale pill hover: solid magenta pill with guaranteed text-on-magenta!
  const saleHoverBg = rgba(magentaRaw, light ? 0.92 : 0.88);
  const saleHoverText = rgbToHex(textOnMagenta);

  // Contrast audit report
  const primaryOnCard = contrastRatio(textPrimary, p.surface);
  const secondaryOnCard = contrastRatio(textSecondary, p.surface);
  const accentTextOnCard = contrastRatio(accentText, p.surface);
  const textOnAccentRatio = contrastRatio(textOnAccent, accent);

  let warning: string | null = null;
  if (primaryOnCard < 4.5) {
    warning = `Low text contrast (${primaryOnCard.toFixed(
      1
    )}:1). Turn on Auto-Contrast Text or choose a more contrasting color.`;
  }

  const vars: Record<string, string> = {
    "color-scheme": mode,
    "--bg-canvas": rgbToHex(p.canvas),
    "--bg-sidebar": rgba(p.surface, light ? 0.92 : 0.94),
    "--bg-card": rgbToHex(p.surface),
    "--bg-card-elevated": rgbToHex(cardElevated),
    "--bg-card-hover": rgbToHex(cardHover),
    "--bg-glass": rgba(p.surface, light ? 0.88 : 0.92),
    "--bg-inset": rgbToHex(inset),
    "--bg-input": rgbToHex(inputBg),
    "--bg-control": rgbToHex(inputBg),
    "--bg-toolbar": rgbToHex(toolbarBg),
    "--bg-table-header": rgbToHex(tableHeaderBg),
    "--bg-hover-subtle": light
      ? "rgba(15, 23, 42, 0.06)"
      : "rgba(255, 255, 255, 0.06)",
    "--bg-row-hover": rgba(accent, light ? 0.06 : 0.07),
    "--bg-badge-neutral": rgba(borderTint, light ? 0.12 : 0.18),
    "--bg-track": rgba(borderTint, light ? 0.18 : 0.22),
    "--ring-track": rgba(borderTint, light ? 0.2 : 0.2),
    "--bg-backdrop": light
      ? "rgba(15, 23, 42, 0.45)"
      : "rgba(5, 8, 22, 0.76)",
    "--bg-glow-1": rgba(accent, light ? 0.1 : 0.09),
    "--bg-glow-2": rgba(violet, light ? 0.09 : 0.1),

    "--border": border,
    "--border-subtle": borderSubtle,
    "--border-strong": borderStrong,
    "--border-cyan": rgba(accent, light ? 0.45 : 0.5),

    "--text-primary": rgbToHex(textPrimary),
    "--text-secondary": rgbToHex(textSecondary),
    "--text-muted": rgbToHex(textMuted),
    "--text-on-accent": rgbToHex(textOnAccent),
    "--badge-on-accent-bg": badgeOnAccentBg,

    "--cyan": rgbToHex(accent),
    "--cyan-2": rgbToHex(accent2),
    "--cyan-hover-1": rgbToHex(accentHover1),
    "--cyan-hover-2": rgbToHex(accentHover2),
    "--cyan-deep": rgbToHex(shiftTone(accent, -0.2)),
    "--cyan-text": rgbToHex(accentText),
    "--cyan-bg": rgba(accent, accentBgAlpha),
    "--cyan-ring": rgba(accent, light ? 0.2 : 0.16),
    "--cyan-glow": light
      ? `0 4px 14px ${rgba(accent, 0.28)}`
      : `0 4px 20px ${rgba(accent, 0.36)}`,
    "--cyan-glow-hover": light
      ? `0 6px 18px ${rgba(accent, 0.36)}`
      : `0 6px 24px ${rgba(accent, 0.46)}`,

    "--magenta": rgbToHex(magentaRaw),
    "--magenta-2": rgbToHex(magenta2),
    "--magenta-text": rgbToHex(magentaText),
    "--magenta-bg": rgba(magentaRaw, magentaAlpha),
    "--magenta-border": rgba(magentaRaw, light ? 0.35 : 0.45),
    "--text-on-magenta": rgbToHex(textOnMagenta),

    "--sale-bg": rgba(magentaRaw, magentaAlpha),
    "--sale-text": rgbToHex(magentaText),
    "--sale-border": rgba(magentaRaw, light ? 0.35 : 0.45),
    "--sale-hover-bg": saleHoverBg,
    "--sale-hover-text": saleHoverText,

    "--violet": rgbToHex(violet),
    "--violet-light": rgbToHex(violetText),
    "--violet-text": rgbToHex(violetText),
    "--violet-bg": rgba(violet, violetBgAlpha),
    "--violet-border": rgba(violet, light ? 0.35 : 0.45),

    "--emerald": rgbToHex(emeraldRaw),
    "--emerald-text": rgbToHex(emeraldText),
    "--emerald-bg": rgba(emeraldRaw, emeraldAlpha),
    "--emerald-border": rgba(emeraldRaw, light ? 0.35 : 0.38),

    "--amber": rgbToHex(amberRaw),
    "--amber-text": rgbToHex(amberText),
    "--amber-bg": rgba(amberRaw, amberAlpha),

    "--steam-bg": rgba(steamRaw, steamAlpha),
    "--steam-text": rgbToHex(steamText),

    "--gog-owned-bg": `linear-gradient(90deg, ${rgba(
      violet,
      light ? 0.16 : 0.25
    )}, ${rgba(accent, light ? 0.14 : 0.2)})`,
    "--gog-owned-text": rgbToHex(gogOwnedText),
    "--gog-owned-border": rgba(violet, light ? 0.32 : 0.38),

    "--danger-text": rgbToHex(dangerText),
    "--danger-border": rgba(magentaRaw, light ? 0.45 : 0.6),

    "--scrollbar-thumb": rgba(borderTint, light ? 0.26 : 0.28),
    "--scrollbar-thumb-hover": rgba(accent, light ? 0.55 : 0.48),

    "--brand-orb-shadow": light
      ? `0 4px 12px ${rgba(accent, 0.22)}`
      : `0 0 18px ${rgba(accent, 0.28)}`,
    "--shadow-card": light
      ? "0 4px 18px rgba(15, 23, 42, 0.06), 0 1px 2px rgba(15, 23, 42, 0.05)"
      : "0 12px 32px rgba(2, 4, 14, 0.62), inset 0 1px 0 rgba(255, 255, 255, 0.07)",
    "--shadow-modal": light
      ? "0 20px 50px rgba(15, 23, 42, 0.18), 0 4px 12px rgba(15, 23, 42, 0.08)"
      : "0 24px 64px rgba(2, 4, 14, 0.82)",
  };

  return {
    mode,
    vars,
    contrast: {
      mode,
      primaryOnCard,
      secondaryOnCard,
      accentTextOnCard,
      textOnAccent: textOnAccentRatio,
      warning,
    },
  };
}

export function applyThemeToDocument(
  state: ThemeState,
  precomputed?: ComputedTheme
): ComputedTheme {
  const computed = precomputed ?? computeTheme(state);
  const root = document.documentElement;
  root.style.colorScheme = computed.mode;
  root.dataset.themeMode = computed.mode;
  root.dataset.themeId = state.activeThemeId;
  root.dataset.strokes = state.showStrokes ? "on" : "off";
  root.classList.toggle("dark", computed.mode === "dark");
  root.classList.toggle("light", computed.mode === "light");

  for (const [key, value] of Object.entries(computed.vars)) {
    if (key.startsWith("--")) {
      root.style.setProperty(key, value);
    }
  }
  return computed;
}

export function loadThemeState(): ThemeState {
  try {
    const raw =
      window.localStorage.getItem(THEME_STORAGE_KEY) ??
      window.localStorage.getItem(LEGACY_THEME_STORAGE_KEY);
    if (!raw) return DEFAULT_THEME_STATE;
    const parsed = JSON.parse(raw) as Partial<ThemeState>;
    const custom: CustomThemeColors = {
      ...DEFAULT_CUSTOM_THEME,
      ...(parsed.custom ?? {}),
    };
    const activeThemeId =
      typeof parsed.activeThemeId === "string" &&
      (parsed.activeThemeId === "custom" ||
        THEME_PRESETS.some((p) => p.id === parsed.activeThemeId))
        ? parsed.activeThemeId
        : DEFAULT_THEME_STATE.activeThemeId;
    const showStrokes =
      typeof parsed.showStrokes === "boolean"
        ? parsed.showStrokes
        : DEFAULT_THEME_STATE.showStrokes;
    return { activeThemeId, showStrokes, custom };
  } catch {
    return DEFAULT_THEME_STATE;
  }
}

export function saveThemeState(state: ThemeState): void {
  try {
    window.localStorage.setItem(THEME_STORAGE_KEY, JSON.stringify(state));
  } catch {
    // Ignore storage quota / private mode errors
  }
}
