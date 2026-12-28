import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { SyncProgressEvent } from "../types";

interface Props {
  syncing: boolean;
  fallbackMessage?: string | null;
}

export function ProgressBanner({ syncing, fallbackMessage }: Props) {
  const [progress, setProgress] = useState<SyncProgressEvent | null>(null);

  useEffect(() => {
    let active = true;
    let hideTimer: number | null = null;
    const unlistenPromise = listen<SyncProgressEvent>(
      "sync-progress",
      (event) => {
        if (!active) return;
        if (hideTimer !== null) {
          window.clearTimeout(hideTimer);
          hideTimer = null;
        }
        setProgress(event.payload);
        if (event.payload.phase === "done") {
          hideTimer = window.setTimeout(() => {
            if (active) setProgress(null);
          }, 1800);
        }
      }
    );

    return () => {
      active = false;
      if (hideTimer !== null) window.clearTimeout(hideTimer);
      unlistenPromise.then((unlisten) => unlisten());
    };
  }, []);

  useEffect(() => {
    if (!syncing && progress && progress.phase !== "done") {
      const timer = window.setTimeout(() => setProgress(null), 1500);
      return () => window.clearTimeout(timer);
    }
  }, [syncing, progress]);

  const effective: SyncProgressEvent | null =
    progress ??
    (syncing && fallbackMessage
      ? {
          phase: "starting",
          current: 0,
          total: 1,
          currentTitle: null,
          message: fallbackMessage,
        }
      : null);

  if (!effective) return null;

  const progressPct =
    effective.total > 0
      ? Math.min(100, Math.round((effective.current / effective.total) * 100))
      : 0;

  return (
    <div className="progress-banner">
      <div className="progress-track">
        <div
          className="progress-fill"
          style={{ width: `${Math.max(progressPct, 4)}%` }}
        />
      </div>
      <div className="progress-label">
        {effective.message}
        {effective.currentTitle ? ` — ${effective.currentTitle}` : ""}
      </div>
    </div>
  );
}
