import { useEffect } from "react";
import {
  AlertTriangle,
  Check,
  Moon,
  Palette,
  RotateCcw,
  ShieldCheck,
  Sliders,
  Sun,
  X,
} from "lucide-react";
import {
  CustomThemeColors,
  DEFAULT_CUSTOM_THEME,
  THEME_PRESETS,
  ThemePreset,
  ThemeState,
} from "../theme/presets";
import { ComputedTheme } from "../theme/themeEngine";
import { normalizeHex } from "../theme/colorMath";

interface Props {
  open: boolean;
  themeState: ThemeState;
  computed: ComputedTheme;
  onChange: (next: ThemeState) => void;
  onClose: () => void;
}

interface ColorFieldProps {
  id: string;
  label: string;
  value: string;
  fallback: string;
  onChange: (hex: string) => void;
}

function ColorField({ id, label, value, fallback, onChange }: ColorFieldProps) {
  const safeHex = normalizeHex(value, fallback);
  return (
    <div className="color-field">
      <label className="color-field-label" htmlFor={id}>
        {label}
      </label>
      <div className="color-input-row">
        <input
          type="color"
          className="color-swatch-input"
          aria-label={label}
          value={safeHex}
          onChange={(e) => onChange(e.target.value)}
        />
        <input
          id={id}
          type="text"
          className="color-hex-input"
          value={value}
          maxLength={7}
          spellCheck={false}
          onChange={(e) => onChange(e.target.value)}
          onBlur={() => onChange(normalizeHex(value, fallback))}
        />
      </div>
    </div>
  );
}

export function ThemeModal({
  open,
  themeState,
  computed,
  onChange,
  onClose,
}: Props) {
  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    document.addEventListener("keydown", onKeyDown);
    return () => document.removeEventListener("keydown", onKeyDown);
  }, [open, onClose]);

  if (!open) return null;

  const darkPresets = THEME_PRESETS.filter((p) => p.category === "dark");
  const lightPresets = THEME_PRESETS.filter((p) => p.category === "light");
  const isCustom = themeState.activeThemeId === "custom";

  const selectPreset = (presetId: string) => {
    onChange({ ...themeState, activeThemeId: presetId });
  };

  const updateCustom = (patch: Partial<CustomThemeColors>) => {
      onChange({
        ...themeState,
        activeThemeId: "custom",
        custom: {
          ...themeState.custom,
          ...patch,
        },
      });
  };

  const seedCustomFromPreset = (preset: ThemePreset) => {
    onChange({
      ...themeState,
      activeThemeId: "custom",
      custom: {
        canvas: preset.colors.canvas,
        surface: preset.colors.surface,
        accent: preset.colors.accent,
        accentSecondary: preset.colors.accentSecondary,
        autoText: true,
        customText:
          preset.colors.textPrimary ??
          (preset.category === "light" ? "#0f172a" : "#f3f6ff"),
      },
    });
  };

  const renderPresetCard = (preset: ThemePreset) => {
    const active = themeState.activeThemeId === preset.id;
    return (
      <button
        key={preset.id}
        type="button"
        className={`theme-card ${active ? "active" : ""}`}
        onClick={() => selectPreset(preset.id)}
      >
        <div className="theme-card-top">
          <span className="theme-card-name">{preset.name}</span>
          {active && (
            <span className="theme-check-pill" aria-label="Selected">
              <Check size={12} />
            </span>
          )}
        </div>
        <div className="theme-swatches" aria-hidden="true">
          <span
            className="theme-swatch"
            style={{ background: preset.colors.canvas }}
            title="Canvas"
          />
          <span
            className="theme-swatch"
            style={{ background: preset.colors.surface }}
            title="Card Surface"
          />
          <span
            className="theme-swatch"
            style={{ background: preset.colors.accent }}
            title="Primary Accent"
          />
          <span
            className="theme-swatch"
            style={{ background: preset.colors.accentSecondary }}
            title="Secondary Accent"
          />
        </div>
        <span className="theme-card-desc">{preset.description}</span>
      </button>
    );
  };

  const { contrast } = computed;
  const primaryPass = contrast.primaryOnCard >= 4.5;
  const accentPass = contrast.accentTextOnCard >= 4.5;
  const buttonPass = contrast.textOnAccent >= 4.5;

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        className="modal modal-wide"
        onClick={(e) => e.stopPropagation()}
        role="dialog"
        aria-modal="true"
        aria-label="Appearance and Themes"
      >
        <div className="modal-header">
          <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
            <Palette size={17} color="var(--cyan-text)" />
            <h2>Appearance &amp; Themes</h2>
          </div>
          <button className="btn-icon" onClick={onClose} aria-label="Close">
            <X size={16} />
          </button>
        </div>

        <div className="modal-body">
          {/* Card & Button Strokes Toggle */}
          <div className="theme-toggle-row">
            <div>
              <div className="theme-toggle-title">Card &amp; Button Strokes</div>
              <div className="field-hint">
                Show or hide 1px outline borders on cards, panels, pills, and
                buttons
              </div>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={themeState.showStrokes}
              className={`toggle-switch ${
                themeState.showStrokes ? "on" : ""
              }`}
              onClick={() =>
                onChange({
                  ...themeState,
                  showStrokes: !themeState.showStrokes,
                })
              }
            >
              <span className="toggle-knob" />
            </button>
          </div>

          {/* Dark Presets */}
          <div className="theme-section">
            <div className="theme-section-header">
              <span className="theme-section-title">
                <Moon size={13} />
                Dark Themes
              </span>
            </div>
            <div className="theme-preset-grid">
              {darkPresets.map(renderPresetCard)}
            </div>
          </div>

          {/* Light Presets */}
          <div className="theme-section">
            <div className="theme-section-header">
              <span className="theme-section-title">
                <Sun size={13} />
                Light Themes
              </span>
            </div>
            <div className="theme-preset-grid">
              {lightPresets.map(renderPresetCard)}
            </div>
          </div>

          {/* Custom Theme Builder */}
          <div className="theme-section">
            <div className="theme-section-header">
              <span className="theme-section-title">
                <Sliders size={13} />
                Custom Theme
              </span>
              <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
                <button
                  type="button"
                  className="mini-pill"
                  onClick={() => seedCustomFromPreset(darkPresets[0])}
                >
                  Start from Dark
                </button>
                <button
                  type="button"
                  className="mini-pill"
                  onClick={() => seedCustomFromPreset(lightPresets[0])}
                >
                  Start from Light
                </button>
                <button
                  type="button"
                  className="mini-pill"
                  onClick={() =>
                    onChange({
                      ...themeState,
                      activeThemeId: "custom",
                      custom: DEFAULT_CUSTOM_THEME,
                    })
                  }
                >
                  <RotateCcw size={11} />
                  Reset
                </button>
              </div>
            </div>

            <div className={`custom-theme-panel ${isCustom ? "active" : ""}`}>
              <div className="color-picker-grid">
                <ColorField
                  id="custom-canvas"
                  label="Canvas Background"
                  value={themeState.custom.canvas}
                  fallback={DEFAULT_CUSTOM_THEME.canvas}
                  onChange={(canvas) => updateCustom({ canvas })}
                />
                <ColorField
                  id="custom-surface"
                  label="Card / Panel Surface"
                  value={themeState.custom.surface}
                  fallback={DEFAULT_CUSTOM_THEME.surface}
                  onChange={(surface) => updateCustom({ surface })}
                />
                <ColorField
                  id="custom-accent"
                  label="Primary Accent"
                  value={themeState.custom.accent}
                  fallback={DEFAULT_CUSTOM_THEME.accent}
                  onChange={(accent) => updateCustom({ accent })}
                />
                <ColorField
                  id="custom-accent-2"
                  label="Secondary Accent"
                  value={themeState.custom.accentSecondary}
                  fallback={DEFAULT_CUSTOM_THEME.accentSecondary}
                  onChange={(accentSecondary) =>
                    updateCustom({ accentSecondary })
                  }
                />
              </div>

              <label
                style={{
                  display: "flex",
                  alignItems: "center",
                  gap: 8,
                  fontSize: 12,
                  color: "var(--text-secondary)",
                  cursor: "pointer",
                  paddingTop: 6,
                  borderTop: "1px solid var(--border-subtle)",
                }}
              >
                <input
                  type="checkbox"
                  checked={themeState.custom.autoText}
                  onChange={(e) => updateCustom({ autoText: e.target.checked })}
                />
                <span>
                  <strong>Auto-Contrast Guard</strong> — automatically picks
                  readable text, borders, inputs &amp; badges for your surface
                </span>
              </label>

              {!themeState.custom.autoText && (
                <div style={{ maxWidth: 260 }}>
                  <ColorField
                    id="custom-text"
                    label="Custom Primary Text"
                    value={themeState.custom.customText}
                    fallback={DEFAULT_CUSTOM_THEME.customText}
                    onChange={(customText) => updateCustom({ customText })}
                  />
                </div>
              )}

              {/* Live Contrast Health Check */}
              <div
                className={`contrast-banner ${contrast.warning ? "warn" : ""}`}
              >
                <div style={{ display: "flex", alignItems: "center", gap: 7 }}>
                  {contrast.warning ? (
                    <AlertTriangle size={14} />
                  ) : (
                    <ShieldCheck size={14} color="var(--emerald-text)" />
                  )}
                  <span>
                    {contrast.warning ??
                      `Contrast verified (${
                        contrast.mode === "light" ? "Light" : "Dark"
                      } surface detected)`}
                  </span>
                </div>

                <div className="contrast-metrics">
                  <span
                    className={`contrast-chip ${primaryPass ? "" : "low"}`}
                    title="Primary text contrast against card surface"
                  >
                    Text {contrast.primaryOnCard.toFixed(1)}:1
                  </span>
                  <span
                    className={`contrast-chip ${accentPass ? "" : "low"}`}
                    title="Accent text contrast against card surface"
                  >
                    Accent {contrast.accentTextOnCard.toFixed(1)}:1
                  </span>
                  <span
                    className={`contrast-chip ${buttonPass ? "" : "low"}`}
                    title="Button label contrast against accent fill"
                  >
                    Btn {contrast.textOnAccent.toFixed(1)}:1
                  </span>
                  {contrast.warning && (
                    <button
                      type="button"
                      className="btn"
                      style={{ padding: "4px 10px", fontSize: 11 }}
                      onClick={() => updateCustom({ autoText: true })}
                    >
                      Auto-Fix
                    </button>
                  )}
                </div>
              </div>

              {/* Live Component Preview */}
              <div className="theme-live-preview">
                <div className="theme-preview-card">
                  <div className="game-title-cell">
                    <div className="game-title-main">
                      <span>Hollow Knight</span>
                      <span className="badge badge-exact">Exact</span>
                      <span className="badge badge-owned-gog">Owned on GOG</span>
                      <span className="discount-pill">-50%</span>
                    </div>
                    <div className="game-sub-meta">
                      <span>AppID 367520</span>
                      <span>· 2017</span>
                      <span>· 48.5 hrs</span>
                    </div>
                  </div>
                  <button
                    type="button"
                    className="btn btn-primary"
                    style={{ padding: "6px 12px", fontSize: 11.5 }}
                    onClick={() =>
                      !isCustom &&
                      onChange({ ...themeState, activeThemeId: "custom" })
                    }
                  >
                    {isCustom ? "Custom Active" : "Use Custom"}
                  </button>
                </div>
              </div>
            </div>
          </div>
        </div>

        <div className="modal-footer">
          <button type="button" className="btn btn-primary" onClick={onClose}>
            Done
          </button>
        </div>
      </div>
    </div>
  );
}
