export interface CustomThemeColors {
  canvas: string;
  surface: string;
  accent: string;
  accentSecondary: string;
  autoText: boolean;
  customText: string;
}

export interface ThemePreset {
  id: string;
  name: string;
  description: string;
  category: "dark" | "light";
  colors: {
    canvas: string;
    surface: string;
    accent: string;
    accentSecondary: string;
    textPrimary?: string;
    textSecondary?: string;
    textMuted?: string;
    cardElevated?: string;
    cardHover?: string;
    borderTint?: string;
  };
}

export interface ThemeState {
  activeThemeId: string;
  showStrokes: boolean;
  custom: CustomThemeColors;
}

export const THEME_PRESETS: ThemePreset[] = [
  // ==================== DARK THEMES ====================
  {
    id: "midnight-neon",
    name: "Midnight Neon",
    description: "Signature deep navy with electric cyan & violet accents",
    category: "dark",
    colors: {
      canvas: "#060816",
      surface: "#192047",
      accent: "#00d8ff",
      accentSecondary: "#9d4edd",
      textPrimary: "#f3f6ff",
      textSecondary: "#adbce0",
      textMuted: "#8697c4",
      cardElevated: "#232c5c",
      cardHover: "#2b3670",
      borderTint: "#829eff",
    },
  },
  {
    id: "obsidian-slate",
    name: "Obsidian Slate",
    description: "Clean neutral dark charcoal with crisp sky-blue highlights",
    category: "dark",
    colors: {
      canvas: "#090b10",
      surface: "#141821",
      accent: "#38bdf8",
      accentSecondary: "#818cf8",
      borderTint: "#94a3b8",
    },
  },
  {
    id: "synthwave-dusk",
    name: "Synthwave Dusk",
    description: "Deep twilight plum with neon rose & amethyst accents",
    category: "dark",
    colors: {
      canvas: "#10091c",
      surface: "#1d1333",
      accent: "#f472b6",
      accentSecondary: "#a855f7",
      borderTint: "#c084fc",
    },
  },

  // ==================== LIGHT THEMES ====================
  {
    id: "daylight-frost",
    name: "Daylight Frost",
    description: "Crisp white cards on cool frost canvas with sapphire accents",
    category: "light",
    colors: {
      canvas: "#eef2f8",
      surface: "#ffffff",
      accent: "#0284c7",
      accentSecondary: "#7c3aed",
      borderTint: "#475569",
    },
  },
  {
    id: "warm-paper",
    name: "Warm Paper",
    description: "Soft alabaster surfaces with warm terracotta & plum accents",
    category: "light",
    colors: {
      canvas: "#f3eee5",
      surface: "#fffdf9",
      accent: "#c2410c",
      accentSecondary: "#7c3aed",
      borderTint: "#78716c",
    },
  },
  {
    id: "mint-breeze",
    name: "Mint Breeze",
    description: "Airy sage-tinted backdrop with high-contrast teal accents",
    category: "light",
    colors: {
      canvas: "#e9f3f0",
      surface: "#ffffff",
      accent: "#0d9488",
      accentSecondary: "#2563eb",
      borderTint: "#334155",
    },
  },
];

export const DEFAULT_CUSTOM_THEME: CustomThemeColors = {
  canvas: "#0e141b",
  surface: "#18222f",
  accent: "#22d3ee",
  accentSecondary: "#a78bfa",
  autoText: true,
  customText: "#f1f5f9",
};

export const DEFAULT_THEME_STATE: ThemeState = {
  activeThemeId: "midnight-neon",
  showStrokes: true,
  custom: DEFAULT_CUSTOM_THEME,
};
