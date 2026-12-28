import { useEffect, useMemo, useState } from "react";
import { ClipboardPaste, X } from "lucide-react";

interface Props {
  open: boolean;
  importing: boolean;
  onClose: () => void;
  onImport: (rawText: string, runGogCheck: boolean) => Promise<void>;
}

const LINK_REGEX =
  /\[([^\]]+)\]\(https?:\/\/(?:store\.steampowered\.com|steamcommunity\.com)\/app\/(\d+)[^)]*\)/g;

export function PasteImportModal({ open, importing, onClose, onImport }: Props) {
  const [rawText, setRawText] = useState("");
  const [runGogCheck, setRunGogCheck] = useState(true);

  const detectedCount = useMemo(() => {
    const ids = new Set<string>();
    for (const match of rawText.matchAll(LINK_REGEX)) {
      if (match[2]) ids.add(match[2]);
    }
    return ids.size;
  }, [rawText]);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !importing) onClose();
    };
    document.addEventListener("keydown", onKeyDown);
    return () => document.removeEventListener("keydown", onKeyDown);
  }, [open, importing, onClose]);

  if (!open) return null;

  const handleSubmit = async () => {
    if (!rawText.trim()) return;
    await onImport(rawText, runGogCheck);
    setRawText("");
    onClose();
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal" onClick={(e) => e.stopPropagation()}>
        <div className="modal-header">
          <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
            <ClipboardPaste size={17} color="var(--cyan-text)" />
            <h2>Paste Import — Steam All Games</h2>
          </div>
          <button className="btn-icon" onClick={onClose} aria-label="Close">
            <X size={16} />
          </button>
        </div>

        <div className="modal-body">
          <p className="field-hint" style={{ fontSize: 12.5 }}>
            Ideal for private Steam profiles or offline use. Copy your games from
            Steam&apos;s <strong>All Games</strong> tab (Markdown links like{" "}
            <code>[Hollow Knight](https://store.steampowered.com/app/367520)</code>{" "}
            and optional playtime lines) and paste below.
          </p>

          <div className="field">
            <label htmlFor="paste-input">
              Pasted Steam Games ({detectedCount} unique AppIDs detected)
            </label>
            <textarea
              id="paste-input"
              className="textarea-input"
              rows={11}
              placeholder={
                "[Hollow Knight](https://store.steampowered.com/app/367520)\n48.5 hrs on record\n\n[Cyberpunk 2077](https://store.steampowered.com/app/1091500)\n112.0 hrs on record"
              }
              value={rawText}
              onChange={(e) => setRawText(e.target.value)}
            />
          </div>

          <label
            style={{
              display: "flex",
              alignItems: "center",
              gap: 8,
              fontSize: 12.5,
              color: "var(--text-secondary)",
              cursor: "pointer",
            }}
          >
            <input
              type="checkbox"
              checked={runGogCheck}
              onChange={(e) => setRunGogCheck(e.target.checked)}
            />
            Immediately check GOG catalog availability &amp; prices after import
          </label>
        </div>

        <div className="modal-footer">
          <button className="btn" onClick={onClose} disabled={importing}>
            Cancel
          </button>
          <button
            className="btn btn-primary"
            onClick={handleSubmit}
            disabled={importing || detectedCount === 0}
          >
            {importing
              ? "Importing..."
              : `Import ${detectedCount > 0 ? detectedCount : ""} Games`}
          </button>
        </div>
      </div>
    </div>
  );
}
