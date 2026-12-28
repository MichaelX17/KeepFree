import { useEffect, useState } from "react";
import { GameRecord, MatchStatus } from "../types";
import { Link2, RotateCcw, X } from "lucide-react";

interface Props {
  game: GameRecord | null;
  onClose: () => void;
  onSave: (
    steamAppid: number,
    status: MatchStatus | null,
    gogUrl: string | null
  ) => Promise<void>;
}

export function EditMatchModal({ game, onClose, onSave }: Props) {
  const [status, setStatus] = useState<string>("auto");
  const [gogUrl, setGogUrl] = useState("");
  const [saving, setSaving] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  useEffect(() => {
    if (!game) return;
    setStatus(game.manualMatchOverride ?? "auto");
    setGogUrl(game.manualGogUrl ?? game.gogUrl ?? "");
    setErrorMsg(null);
  }, [game]);

  useEffect(() => {
    if (!game) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    document.addEventListener("keydown", onKeyDown);
    return () => document.removeEventListener("keydown", onKeyDown);
  }, [game, onClose]);

  if (!game) return null;

  const handleSave = async () => {
    setSaving(true);
    setErrorMsg(null);
    try {
      const nextStatus =
        status === "auto" ? null : (status as MatchStatus);
      const trimmedUrl = gogUrl.trim();
      const nextUrl = trimmedUrl.length > 0 ? trimmedUrl : null;
      await onSave(game.steamAppid, nextStatus, nextUrl);
      onClose();
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setSaving(false);
    }
  };

  const handleReset = async () => {
    setSaving(true);
    setErrorMsg(null);
    try {
      await onSave(game.steamAppid, null, null);
      onClose();
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal" onClick={(e) => e.stopPropagation()}>
        <div className="modal-header">
          <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
            <Link2 size={16} color="var(--cyan-text)" />
            <h2>Edit GOG Match — {game.title}</h2>
          </div>
          <button className="btn-icon" onClick={onClose} aria-label="Close">
            <X size={16} />
          </button>
        </div>

        <div className="modal-body">
          <div className="field">
            <label htmlFor="match-status-select">GOG Availability Status</label>
            <select
              id="match-status-select"
              className="select-input"
              value={status}
              onChange={(e) => setStatus(e.target.value)}
            >
              <option value="auto">
                Auto-detected ({game.rawMatchStatus})
              </option>
              <option value="Exact">Manual: Exact Match (Available on GOG)</option>
              <option value="EditionOrBundle">
                Manual: Edition / Bundle (Available on GOG)
              </option>
              <option value="NeedsReview">Manual: Needs Review</option>
              <option value="Unavailable">
                Manual: Unavailable (Not on GOG / Wrong Match)
              </option>
            </select>
            <span className="field-hint">
              Overrides persist across future library syncs.
            </span>
          </div>

          <div className="field">
            <label htmlFor="manual-gog-url">GOG Store URL (Optional)</label>
            <input
              id="manual-gog-url"
              className="text-input"
              placeholder="https://www.gog.com/en/game/..."
              value={gogUrl}
              onChange={(e) => setGogUrl(e.target.value)}
            />
            <span className="field-hint">
              Paste a direct GOG store link if the automatic search missed an
              alternate title or regional edition.
            </span>
            {errorMsg && (
              <span className="field-hint" style={{ color: "var(--danger-text)" }}>
                {errorMsg}
              </span>
            )}
          </div>
        </div>

        <div className="modal-footer" style={{ justifyContent: "space-between" }}>
          <button className="btn" onClick={handleReset} disabled={saving}>
            <RotateCcw size={13} />
            Reset to Auto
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
              {saving ? "Saving..." : "Save Override"}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
