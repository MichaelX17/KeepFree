import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  AppSettings,
  DetectedGogLibrary,
  LocalSteamAccount,
} from "../types";
import {
  Gamepad2,
  LogIn,
  Palette,
  RefreshCw,
  Settings,
  Trash2,
  UserCheck,
  X,
} from "lucide-react";

interface Props {
  open: boolean;
  settings: AppSettings;
  onClose: () => void;
  onSave: (next: AppSettings) => Promise<void>;
  onClearLibrary: () => Promise<void>;
  onOpenSteamLogin: () => Promise<void>;
  onOpenThemes: () => void;
}

export function SettingsModal({
  open,
  settings,
  onClose,
  onSave,
  onClearLibrary,
  onOpenSteamLogin,
  onOpenThemes,
}: Props) {
  const [draft, setDraft] = useState<AppSettings>(settings);
  const [localAccounts, setLocalAccounts] = useState<LocalSteamAccount[]>([]);
  const [detectMsg, setDetectMsg] = useState<string | null>(null);
  const [gogDetectMsg, setGogDetectMsg] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  // Only reset draft when the modal opens (don't wipe user edits on background sync)
  useEffect(() => {
    if (open) {
      setDraft(settings);
      setDetectMsg(null);
      setGogDetectMsg(null);
      setErrorMsg(null);
    } else {
      setLocalAccounts([]);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    document.addEventListener("keydown", onKeyDown);
    return () => document.removeEventListener("keydown", onKeyDown);
  }, [open, onClose]);

  if (!open) return null;

  const handleDetectLocal = async () => {
    setDetectMsg(null);
    try {
      const accounts = await invoke<LocalSteamAccount[]>(
        "detect_local_steam_accounts",
        { steamPath: draft.steamPath }
      );
      setLocalAccounts(accounts);
      if (accounts.length > 0) {
        setDraft((prev) => ({ ...prev, steamIdInput: accounts[0].steamId }));
        setDetectMsg(
          `Detected ${accounts.length} local account(s) from loginusers.vdf`
        );
      } else {
        setDetectMsg("loginusers.vdf found, but no Steam accounts listed.");
      }
    } catch (err) {
      setDetectMsg(String(err));
    }
  };

  const handleDetectGogLocal = async () => {
    setGogDetectMsg(null);
    try {
      const detected = await invoke<DetectedGogLibrary>(
        "detect_local_gog_library"
      );
      setDraft((prev) => ({ ...prev, heroicLibraryPath: detected.path }));
      setGogDetectMsg(
        `Detected ${detected.count} owned GOG games from ${detected.source}`
      );
    } catch (err) {
      setGogDetectMsg(String(err));
    }
  };

  const handleSave = async () => {
    setSaving(true);
    setErrorMsg(null);
    try {
      await onSave(draft);
      onClose();
    } catch (err) {
      setErrorMsg(`Failed to save settings: ${String(err)}`);
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal" onClick={(e) => e.stopPropagation()}>
        <div className="modal-header">
          <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
            <Settings size={17} color="var(--cyan-text)" />
            <h2>Settings &amp; Data Sources</h2>
          </div>
          <button className="btn-icon" onClick={onClose} aria-label="Close">
            <X size={16} />
          </button>
        </div>

        <div className="modal-body">
          <div
            style={{
              display: "flex",
              alignItems: "center",
              justifyContent: "space-between",
              gap: 10,
              padding: "10px 12px",
              borderRadius: 12,
              background: "var(--bg-inset)",
              border: "1px solid var(--border)",
            }}
          >
            <div>
              <div
                style={{
                  fontSize: 12.5,
                  fontWeight: 700,
                  color: "var(--text-primary)",
                }}
              >
                Appearance &amp; Themes
              </div>
              <div className="field-hint">
                Switch between Dark, Light, or build a Custom theme
              </div>
            </div>
            <button type="button" className="btn" onClick={onOpenThemes}>
              <Palette size={14} />
              Customize Theme
            </button>
          </div>

          <div className="field">
            <label htmlFor="steam-id-input">Steam Profile Link or SteamID64</label>
            <div className="field-row">
              <input
                id="steam-id-input"
                className="text-input"
                placeholder="https://steamcommunity.com/id/yourname or 76561198..."
                value={draft.steamIdInput}
                onChange={(e) =>
                  setDraft({ ...draft, steamIdInput: e.target.value })
                }
              />
              {draft.useLocalFallbacks && (
                <button className="btn" type="button" onClick={handleDetectLocal}>
                  <UserCheck size={14} />
                  Detect
                </button>
              )}
            </div>
            {detectMsg && (
              <span className="field-hint" style={{ color: "var(--emerald-text)" }}>
                {detectMsg}
              </span>
            )}
            {localAccounts.length > 1 && (
              <div style={{ display: "flex", gap: 6, flexWrap: "wrap", marginTop: 4 }}>
                {localAccounts.map((acc) => (
                  <button
                    key={acc.steamId}
                    type="button"
                    className="btn"
                    style={{ padding: "4px 8px", fontSize: 11.5 }}
                    onClick={() =>
                      setDraft({ ...draft, steamIdInput: acc.steamId })
                    }
                  >
                    {acc.personaName} ({acc.steamId})
                  </button>
                ))}
              </div>
            )}
            <span className="field-hint">
              Syncs your public Steam Wishlist from your profile link. Owned
              Steam games are automatically read from your local Steam install
              or via Steam Login below — no API key required.
              {draft.resolvedSteamId
                ? ` Resolved ID: ${draft.resolvedSteamId}`
                : ""}
            </span>
          </div>

          <div className="field">
            <label>Steam Owned Games (No API Key Required)</label>
            <div className="field-row" style={{ alignItems: "center" }}>
              <button
                className="btn btn-primary"
                type="button"
                onClick={onOpenSteamLogin}
              >
                <LogIn size={14} />
                {(settings.steamWebOwnedCount ?? 0) > 0
                  ? "Refresh Steam Login"
                  : "Sign in to Steam"}
              </button>
              {(settings.steamWebOwnedCount ?? 0) > 0 && (
                <span className="field-hint" style={{ color: "var(--emerald-text)" }}>
                  Connected — {settings.steamWebOwnedCount} owned apps cached
                </span>
              )}
            </div>
            <span className="field-hint">
              Opens an official Steam sign-in window to read your owned games
              directly from your account session, then closes automatically and
              syncs. If you skip this, Sync Library automatically falls back to
              your local Steam install.
            </span>
          </div>

          <div className="field">
            <label htmlFor="steam-api-key">
              Steam Web API Key (Optional)
            </label>
            <div className="field-row">
              <input
                id="steam-api-key"
                type="password"
                className="text-input"
                placeholder={
                  draft.hasSteamApiKey
                    ? "Saved securely (leave blank to keep, or enter new key)"
                    : "Optional: steamcommunity.com/dev/apikey"
                }
                value={draft.steamApiKey}
                onChange={(e) =>
                  setDraft({ ...draft, steamApiKey: e.target.value })
                }
              />
              {draft.hasSteamApiKey && !draft.steamApiKey && (
                <button
                  type="button"
                  className="btn"
                  onClick={() =>
                    setDraft({ ...draft, steamApiKey: "", hasSteamApiKey: false })
                  }
                >
                  Clear
                </button>
              )}
            </div>
            <span className="field-hint">
              Only needed if you prefer Steam's Web API over local Steam
              detection and built-in Steam Login.
            </span>
          </div>

          <div className="field">
            <label htmlFor="gog-username">GOG Public Profile Link or Username</label>
            <input
              id="gog-username"
              className="text-input"
              placeholder="https://www.gog.com/u/YourName"
              value={draft.gogUsername}
              onChange={(e) =>
                setDraft({ ...draft, gogUsername: e.target.value })
              }
            />
            <span className="field-hint">
              Syncs both your live <strong>Owned GOG Library</strong> and your{" "}
              <strong>GOG.com Wishlist</strong> directly from your public GOG
              profile (set Games &amp; Wishlist to Public in GOG Privacy
              Settings).
            </span>
          </div>

          <label
            style={{
              display: "flex",
              alignItems: "center",
              gap: 8,
              fontSize: 12.5,
              color: "var(--text-secondary)",
              cursor: "pointer",
              paddingTop: 6,
              borderTop: "1px solid var(--border)",
            }}
          >
            <input
              type="checkbox"
              checked={draft.useLocalFallbacks}
              onChange={(e) =>
                setDraft({ ...draft, useLocalFallbacks: e.target.checked })
              }
            />
            Enable offline local launcher fallbacks (Steam VDF / Heronite cache)
          </label>

          {draft.useLocalFallbacks && (
            <>
              <div className="field">
                <label htmlFor="steam-path">Local Linux Steam Directory</label>
                <input
                  id="steam-path"
                  className="text-input"
                  value={draft.steamPath}
                  onChange={(e) =>
                    setDraft({ ...draft, steamPath: e.target.value })
                  }
                />
                <span className="field-hint">
                  Fallback: reads <code>config/loginusers.vdf</code> and{" "}
                  <code>appcache/packageinfo.vdf</code> if Steam Web API is
                  unavailable.
                </span>
              </div>

              <div className="field">
                <label htmlFor="heroic-path">
                  Heronite / Heroic Local GOG Cache
                </label>
                <div className="field-row">
                  <input
                    id="heroic-path"
                    className="text-input"
                    value={draft.heroicLibraryPath}
                    onChange={(e) =>
                      setDraft({ ...draft, heroicLibraryPath: e.target.value })
                    }
                  />
                  <button
                    className="btn"
                    type="button"
                    onClick={handleDetectGogLocal}
                  >
                    <Gamepad2 size={14} />
                    Detect
                  </button>
                </div>
                {gogDetectMsg && (
                  <span className="field-hint" style={{ color: "var(--emerald-text)" }}>
                    {gogDetectMsg}
                  </span>
                )}
              </div>
            </>
          )}
        </div>

        {errorMsg && (
          <div style={{ padding: "0 20px 8px", color: "var(--danger-text)", fontSize: 12.5 }}>
            {errorMsg}
          </div>
        )}

        <div className="modal-footer" style={{ justifyContent: "space-between" }}>
          <button
            className="btn"
            style={{ color: "var(--danger-text)" }}
            disabled={saving}
            onClick={async () => {
              setErrorMsg(null);
              try {
                await onClearLibrary();
                onClose();
              } catch (err) {
                setErrorMsg(`Failed to clear library: ${String(err)}`);
              }
            }}
          >
            <Trash2 size={14} />
            Clear Cached Games
          </button>

          <div style={{ display: "flex", gap: 8 }}>
            <button className="btn" onClick={onClose} disabled={saving}>
              Cancel
            </button>
            <button
              className="btn btn-primary"
              onClick={handleSave}
              disabled={saving}
            >
              {saving && <RefreshCw size={14} className="spin" />}
              Save Settings
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
