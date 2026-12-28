import { useCallback, useDeferredValue, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { save } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  ArrowDownUp,
  Check,
  ChevronDown,
  ClipboardPaste,
  Download,
  FileJson,
  FileSpreadsheet,
  FileText,
  Flame,
  HeartOff,
  Library,
  Palette,
  RefreshCw,
  Search,
  Settings,
  Zap,
} from "lucide-react";
import {
  AppSettings,
  ExportFormat,
  FilterTab,
  GameRecord,
  MatchStatus,
  PasteImportResult,
  SortDirection,
  SortField,
  SteamLoginCompletePayload,
  SyncSummary,
} from "./types";
import { Sidebar } from "./components/Sidebar";
import { AnalyticsBento } from "./components/AnalyticsBento";
import { ProgressBanner } from "./components/ProgressBanner";
import { GameRow } from "./components/GameRow";
import { PasteImportModal } from "./components/PasteImportModal";
import { SettingsModal } from "./components/SettingsModal";
import { EditMatchModal } from "./components/EditMatchModal";
import { ThemeModal } from "./components/ThemeModal";
import { ThemeState } from "./theme/presets";
import {
  applyThemeToDocument,
  computeTheme,
  loadThemeState,
  saveThemeState,
} from "./theme/themeEngine";

const DEFAULT_SETTINGS: AppSettings = {
  steamIdInput: "",
  resolvedSteamId: null,
  steamApiKey: "",
  steamPath: "",
  heroicLibraryPath: "",
  gogUsername: "",
  useLocalFallbacks: false,
  lastSyncAt: null,
};

const TAB_TITLES: Record<FilterTab, string> = {
  to_buy: "To Buy on GOG",
  all: "All Indexed Games",
  gog_owned: "GOG Available — Owned on Steam",
  gog_wishlist: "GOG Available — Steam Wishlist",
  gog_user_wishlist: "GOG.com Wishlist",
  non_gog_owned: "Steam-Only — Owned on Steam",
  non_gog_wishlist: "Steam-Only — Wishlist",
  needs_review: "Matches Needing Review",
  owned_on_gog: "Already Owned on GOG",
  skipped: "Skipped Games",
};

const isGogAvail = (status: MatchStatus) =>
  status === "Exact" || status === "EditionOrBundle";

const SORT_OPTIONS: { value: SortField; label: string }[] = [
  { value: "title", label: "Sort: Name" },
  { value: "playtime", label: "Sort: Playtime" },
  { value: "price", label: "Sort: GOG Price" },
  { value: "discount", label: "Sort: Discount %" },
  { value: "releaseYear", label: "Sort: Release Year" },
];

const ESTIMATED_ROW_HEIGHT = 68;
const VIRTUAL_OVERSCAN = 8;

export default function App() {
  const [games, setGames] = useState<GameRecord[]>([]);
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [activeTab, setActiveTab] = useState<FilterTab>("to_buy");
  const [onlyOnSale, setOnlyOnSale] = useState(false);
  const [onlyNotOnGogWishlist, setOnlyNotOnGogWishlist] = useState(false);
  const [hideOwnedOnGog, setHideOwnedOnGog] = useState(false);
  const [searchQuery, setSearchQuery] = useState("");
  const [sortField, setSortField] = useState<SortField>("title");
  const [sortDir, setSortDir] = useState<SortDirection>("asc");

  const [syncing, setSyncing] = useState(false);
  const [syncFallbackMsg, setSyncFallbackMsg] = useState<string | null>(null);
  const [scrollTop, setScrollTop] = useState(0);
  const [viewportHeight, setViewportHeight] = useState(600);
  const [pasteOpen, setPasteOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [themeOpen, setThemeOpen] = useState(false);
  const [themeState, setThemeState] = useState<ThemeState>(() =>
    loadThemeState()
  );
  const computedTheme = useMemo(() => computeTheme(themeState), [themeState]);
  const [editingGame, setEditingGame] = useState<GameRecord | null>(null);
  const [exportMenuOpen, setExportMenuOpen] = useState(false);
  const [sortMenuOpen, setSortMenuOpen] = useState(false);
  const [toast, setToast] = useState<{
    message: string;
    kind: "success" | "error";
  } | null>(null);

  const deferredSearchQuery = useDeferredValue(searchQuery);
  const exportRef = useRef<HTMLDivElement | null>(null);
  const sortRef = useRef<HTMLDivElement | null>(null);
  const tableScrollRef = useRef<HTMLDivElement | null>(null);
  const scrollRafRef = useRef<number | null>(null);
  const toastTimerRef = useRef<number | null>(null);
  const syncingRef = useRef(false);
  syncingRef.current = syncing;

  const showToast = useCallback(
    (message: string, kind: "success" | "error" = "success") => {
      if (toastTimerRef.current !== null) {
        window.clearTimeout(toastTimerRef.current);
      }
      setToast({ message, kind });
      toastTimerRef.current = window.setTimeout(() => {
        setToast(null);
        toastTimerRef.current = null;
      }, 4500);
    },
    []
  );

  const loadData = useCallback(async () => {
    try {
      const [loadedGames, loadedSettings] = await Promise.all([
        invoke<GameRecord[]>("get_games"),
        invoke<AppSettings>("get_settings"),
      ]);
      setGames(loadedGames);
      setSettings(loadedSettings);
    } catch (err) {
      showToast(`Failed to load local cache: ${String(err)}`, "error");
    }
  }, [showToast]);

  useEffect(() => {
    applyThemeToDocument(themeState, computedTheme);
    saveThemeState(themeState);
  }, [themeState, computedTheme]);

  const handleSync = useCallback(async () => {
    if (syncingRef.current) return;
    setSyncing(true);
    setSyncFallbackMsg("Starting library sync...");
    try {
      const summary = await invoke<SyncSummary>("sync_library");
      await loadData();
      const warnSuffix =
        summary.warnings.length > 0
          ? ` (${summary.warnings.length} notice${
              summary.warnings.length > 1 ? "s" : ""
            })`
          : "";
      showToast(
        `Synced ${summary.totalGames} games — ${summary.gogAvailableCount} on GOG, ${summary.needsReviewCount} need review${warnSuffix}`
      );
    } catch (err) {
      showToast(String(err), "error");
    } finally {
      setSyncing(false);
      setSyncFallbackMsg(null);
    }
  }, [loadData, showToast]);

  useEffect(() => {
    loadData();

    const unlistenSteamLogin = listen<SteamLoginCompletePayload>(
      "steam-login-complete",
      (event) => {
        setSettingsOpen(false);
        showToast(
          `Steam sign-in captured ${event.payload.ownedCount} owned apps — syncing library...`
        );
        handleSync();
      }
    );

    const handleClickOutside = (e: MouseEvent) => {
      if (exportRef.current && !exportRef.current.contains(e.target as Node)) {
        setExportMenuOpen(false);
      }
      if (sortRef.current && !sortRef.current.contains(e.target as Node)) {
        setSortMenuOpen(false);
      }
    };
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setExportMenuOpen(false);
        setSortMenuOpen(false);
      }
    };
    document.addEventListener("mousedown", handleClickOutside);
    document.addEventListener("keydown", handleKeyDown);

    return () => {
      if (toastTimerRef.current !== null) {
        window.clearTimeout(toastTimerRef.current);
      }
      unlistenSteamLogin.then((unlisten) => unlisten());
      document.removeEventListener("mousedown", handleClickOutside);
      document.removeEventListener("keydown", handleKeyDown);
    };
  }, [loadData, handleSync, showToast]);

  const handleRefreshDeals = async () => {
    if (syncingRef.current) return;
    setSyncing(true);
    setSyncFallbackMsg("Refreshing live GOG prices & deals...");
    try {
      const summary = await invoke<SyncSummary>("refresh_deals");
      await loadData();
      showToast(
        `Refreshed live GOG deals — ${summary.gogAvailableCount} GOG-available games tracked`
      );
    } catch (err) {
      showToast(String(err), "error");
    } finally {
      setSyncing(false);
      setSyncFallbackMsg(null);
    }
  };

  const handlePasteImport = async (rawText: string, runGogCheck: boolean) => {
    if (syncingRef.current) return;
    setSyncing(true);
    setSyncFallbackMsg("Importing pasted Steam games...");
    try {
      const res = await invoke<PasteImportResult>("import_pasted_games", {
        rawText,
        runGogCheck,
      });
      await loadData();
      showToast(`Imported ${res.savedCount} Steam games from paste.`);
    } catch (err) {
      showToast(String(err), "error");
    } finally {
      setSyncing(false);
      setSyncFallbackMsg(null);
    }
  };

  const handleOpenSteamLogin = async () => {
    try {
      await invoke("open_steam_login");
    } catch (err) {
      showToast(`Failed to open Steam login: ${String(err)}`, "error");
    }
  };

  const handleSaveSettings = async (next: AppSettings) => {
    const saved = await invoke<AppSettings>("save_settings", {
      settings: next,
    });
    setSettings(saved);
    showToast("Settings saved.");
  };

  const handleClearLibrary = async () => {
    await invoke("clear_library");
    await loadData();
    showToast("Cleared cached games (manual overrides preserved).");
  };

  const handleMatchOverride = useCallback(
    async (steamAppid: number, status: MatchStatus | null) => {
      try {
        await invoke("set_match_override", { steamAppid, status });
        setGames((prev) =>
          prev.map((g) =>
            g.steamAppid === steamAppid
              ? {
                  ...g,
                  manualMatchOverride: status,
                  matchStatus: status ?? g.rawMatchStatus,
                }
              : g
          )
        );
      } catch (err) {
        showToast(String(err), "error");
      }
    },
    [showToast]
  );

  const handleToggleOwnedOnGog = useCallback(
    async (steamAppid: number, currentOwned: boolean) => {
      const nextOwned = !currentOwned;
      try {
        await invoke("toggle_owned_on_gog", {
          steamAppid,
          owned: nextOwned,
        });
        setGames((prev) =>
          prev.map((g) =>
            g.steamAppid === steamAppid
              ? {
                  ...g,
                  manualOwnedOnGog: nextOwned,
                  ownedOnGog: nextOwned,
                }
              : g
          )
        );
      } catch (err) {
        showToast(String(err), "error");
      }
    },
    [showToast]
  );

  const handleToggleSkipped = useCallback(
    async (steamAppid: number, currentSkipped: boolean) => {
      const nextSkipped = !currentSkipped;
      try {
        await invoke("toggle_skipped", {
          steamAppid,
          skipped: nextSkipped,
        });
        setGames((prev) =>
          prev.map((g) =>
            g.steamAppid === steamAppid ? { ...g, skipped: nextSkipped } : g
          )
        );
      } catch (err) {
        showToast(String(err), "error");
      }
    },
    [showToast]
  );

  const handleSaveManualOverride = async (
    steamAppid: number,
    status: MatchStatus | null,
    gogUrl: string | null
  ) => {
    try {
      await invoke("set_manual_gog_override", {
        steamAppid,
        status,
        gogUrl,
      });
      await loadData();
      showToast("Saved GOG match override.");
    } catch (err) {
      showToast(String(err), "error");
      throw err;
    }
  };

  const handleExportDialog = async (format: ExportFormat) => {
    setExportMenuOpen(false);
    try {
      const filePath = await save({
        defaultPath: `keepfree_report.${format}`,
        filters: [{ name: format.toUpperCase(), extensions: [format] }],
      });
      if (!filePath) return;
      const written = await invoke<string>("export_report", {
        path: filePath,
        format,
      });
      showToast(`Exported report to ${written}`);
    } catch (err) {
      showToast(`Export failed: ${String(err)}`, "error");
    }
  };

  const handleExportDesktop = async (format: ExportFormat) => {
    setExportMenuOpen(false);
    try {
      const written = await invoke<string>("export_report_to_desktop", {
        format,
      });
      showToast(`Saved to Desktop: ${written}`);
    } catch (err) {
      showToast(`Export failed: ${String(err)}`, "error");
    }
  };

  const openExternal = useCallback(
    async (url: string) => {
      try {
        const parsed = new URL(url);
        const host = parsed.hostname.toLowerCase();
        const allowedHost =
          host === "store.steampowered.com" ||
          host === "steamcommunity.com" ||
          host === "gog.com" ||
          host.endsWith(".gog.com");
        if (parsed.protocol !== "https:" || !allowedHost) {
          showToast("Blocked external link outside Steam/GOG.", "error");
          return;
        }
        await openUrl(parsed.toString());
      } catch (err) {
        showToast(`Could not open URL: ${String(err)}`, "error");
      }
    },
    [showToast]
  );

  const tabCounts = useMemo(() => {
    const counts: Record<FilterTab, number> = {
      all: games.length,
      to_buy: 0,
      gog_owned: 0,
      gog_wishlist: 0,
      gog_user_wishlist: 0,
      non_gog_owned: 0,
      non_gog_wishlist: 0,
      needs_review: 0,
      owned_on_gog: 0,
      skipped: 0,
    };
    for (const g of games) {
      const avail = isGogAvail(g.matchStatus);
      const isSteamGame = g.ownedOnSteam || g.onWishlist;
      if (isSteamGame && avail && !g.ownedOnGog && !g.skipped) counts.to_buy++;
      if (g.ownedOnSteam && avail) counts.gog_owned++;
      if (!g.ownedOnSteam && g.onWishlist && avail) counts.gog_wishlist++;
      if (g.onGogWishlist) counts.gog_user_wishlist++;
      if (g.ownedOnSteam && !avail) counts.non_gog_owned++;
      if (!g.ownedOnSteam && g.onWishlist && !avail) counts.non_gog_wishlist++;
      if (g.matchStatus === "NeedsReview" && !g.skipped) counts.needs_review++;
      if (g.ownedOnGog) counts.owned_on_gog++;
      if (g.skipped) counts.skipped++;
    }
    return counts;
  }, [games]);

  const filteredGames = useMemo(() => {
    const q = deferredSearchQuery.trim().toLowerCase();
    const filtered = games.filter((g) => {
      const avail = isGogAvail(g.matchStatus);
      switch (activeTab) {
        case "to_buy":
          if (
            !(
              (g.ownedOnSteam || g.onWishlist) &&
              avail &&
              !g.ownedOnGog &&
              !g.skipped
            )
          )
            return false;
          break;
        case "gog_owned":
          if (!(g.ownedOnSteam && avail)) return false;
          break;
        case "gog_wishlist":
          if (!(!g.ownedOnSteam && g.onWishlist && avail)) return false;
          break;
        case "gog_user_wishlist":
          if (!g.onGogWishlist) return false;
          break;
        case "non_gog_owned":
          if (!(g.ownedOnSteam && !avail)) return false;
          break;
        case "non_gog_wishlist":
          if (!(!g.ownedOnSteam && g.onWishlist && !avail)) return false;
          break;
        case "needs_review":
          if (!(g.matchStatus === "NeedsReview" && !g.skipped)) return false;
          break;
        case "owned_on_gog":
          if (!g.ownedOnGog) return false;
          break;
        case "skipped":
          if (!g.skipped) return false;
          break;
        case "all":
        default:
          break;
      }

      if (onlyOnSale && !(!g.gogComingSoon && (g.gogDiscountPercent ?? 0) > 0)) {
        return false;
      }
      if (onlyNotOnGogWishlist && g.onGogWishlist) {
        return false;
      }
      if (hideOwnedOnGog && g.ownedOnGog) {
        return false;
      }

      if (q) {
        const matchesTitle = g.title.toLowerCase().includes(q);
        const matchesGog = (g.gogTitle ?? "").toLowerCase().includes(q);
        const matchesAppid = String(g.steamAppid).includes(q);
        if (!matchesTitle && !matchesGog && !matchesAppid) return false;
      }
      return true;
    });

    const dir = sortDir === "asc" ? 1 : -1;
    return [...filtered].sort((a, b) => {
      switch (sortField) {
        case "playtime":
          return (a.playtimeMinutes - b.playtimeMinutes) * dir;
        case "price": {
          const pa = a.gogFinalPrice ?? Number.MAX_SAFE_INTEGER;
          const pb = b.gogFinalPrice ?? Number.MAX_SAFE_INTEGER;
          return (pa - pb) * dir;
        }
        case "discount": {
          const da = a.gogDiscountPercent ?? -1;
          const db = b.gogDiscountPercent ?? -1;
          return (da - db) * dir;
        }
        case "releaseYear": {
          const ya = a.steamReleaseYear ?? 0;
          const yb = b.steamReleaseYear ?? 0;
          return (ya - yb) * dir;
        }
        case "title":
        default:
          return a.title.localeCompare(b.title) * dir;
      }
    });
  }, [
    games,
    activeTab,
    onlyOnSale,
    onlyNotOnGogWishlist,
    hideOwnedOnGog,
    deferredSearchQuery,
    sortField,
    sortDir,
  ]);

  // Reset scroll to top when view/filter/sort changes
  useEffect(() => {
    if (tableScrollRef.current) {
      tableScrollRef.current.scrollTop = 0;
    }
    setScrollTop(0);
  }, [
    activeTab,
    onlyOnSale,
    onlyNotOnGogWishlist,
    hideOwnedOnGog,
    deferredSearchQuery,
    sortField,
    sortDir,
  ]);

  // Measure table scroll viewport height for fixed-budget DOM virtualization
  useEffect(() => {
    const el = tableScrollRef.current;
    if (!el) return;
    setViewportHeight(el.clientHeight || 600);
    const ro = new ResizeObserver(() => {
      setViewportHeight(el.clientHeight || 600);
    });
    ro.observe(el);
    return () => {
      ro.disconnect();
      if (scrollRafRef.current !== null) {
        window.cancelAnimationFrame(scrollRafRef.current);
      }
    };
  }, []);

  const handleTableScroll = useCallback((e: React.UIEvent<HTMLDivElement>) => {
    const nextTop = e.currentTarget.scrollTop;
    if (scrollRafRef.current !== null) return;
    scrollRafRef.current = window.requestAnimationFrame(() => {
      scrollRafRef.current = null;
      setScrollTop(nextTop);
    });
  }, []);

  const { visibleGames, topSpacerHeight, bottomSpacerHeight } = useMemo(() => {
    const total = filteredGames.length;
    if (total === 0) {
      return { visibleGames: [], topSpacerHeight: 0, bottomSpacerHeight: 0 };
    }
    const startIdx = Math.max(
      0,
      Math.floor(scrollTop / ESTIMATED_ROW_HEIGHT) - VIRTUAL_OVERSCAN
    );
    const windowSize =
      Math.ceil(viewportHeight / ESTIMATED_ROW_HEIGHT) + VIRTUAL_OVERSCAN * 2;
    const endIdx = Math.min(total, startIdx + windowSize);
    return {
      visibleGames: filteredGames.slice(startIdx, endIdx),
      topSpacerHeight: startIdx * ESTIMATED_ROW_HEIGHT,
      bottomSpacerHeight: Math.max(0, (total - endIdx) * ESTIMATED_ROW_HEIGHT),
    };
  }, [filteredGames, scrollTop, viewportHeight]);

  const handleSelectOnSale = useCallback(() => {
    setActiveTab("to_buy");
    setOnlyOnSale(true);
    setOnlyNotOnGogWishlist(false);
    setSortField("discount");
    setSortDir("desc");
  }, []);

  const handleSelectNotOnGogWishlist = useCallback(() => {
    setActiveTab("to_buy");
    setOnlyOnSale(false);
    setOnlyNotOnGogWishlist(true);
  }, []);

  return (
    <div className="app-layout">
      {/* Left Frosted Sidebar */}
      <Sidebar
        activeTab={activeTab}
        tabCounts={tabCounts}
        games={games}
        onSelectTab={setActiveTab}
      />

      {/* Right Main Column */}
      <div className="main-column">
        {/* Floating Glass Top Bar */}
        <header className="floating-topbar">
          <div className="topbar-search">
            <Search size={15} />
            <input
              className="topbar-search-input"
              placeholder="Search games, GOG titles, or Steam AppID..."
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
            />
          </div>

          <div className="topbar-actions">
            <button
              className="btn btn-primary"
              onClick={handleSync}
              disabled={syncing}
            >
              <RefreshCw size={14} className={syncing ? "spin" : ""} />
              {syncing ? "Syncing..." : "Sync Library"}
            </button>

            <button
              className="btn"
              onClick={handleRefreshDeals}
              disabled={syncing || games.length === 0}
              title="Fast price & discount refresh for unowned To-Buy games"
            >
              <Zap size={14} color="var(--emerald-text)" />
              Refresh Deals
            </button>

            <button
              className="btn"
              onClick={() => setPasteOpen(true)}
              disabled={syncing}
            >
              <ClipboardPaste size={14} />
              Paste
            </button>

            <div className="dropdown" ref={exportRef}>
              <button
                className="btn"
                onClick={() => setExportMenuOpen((v) => !v)}
                disabled={games.length === 0}
              >
                <Download size={14} />
                Export
                <ChevronDown size={13} />
              </button>
              {exportMenuOpen && (
                <div className="dropdown-menu">
                  <div className="dropdown-section">Save As Dialog</div>
                  <button
                    className="dropdown-item"
                    onClick={() => handleExportDialog("txt")}
                  >
                    <FileText size={14} />
                    Export Report (.txt)
                  </button>
                  <button
                    className="dropdown-item"
                    onClick={() => handleExportDialog("csv")}
                  >
                    <FileSpreadsheet size={14} />
                    Export Table (.csv)
                  </button>
                  <button
                    className="dropdown-item"
                    onClick={() => handleExportDialog("json")}
                  >
                    <FileJson size={14} />
                    Export Data (.json)
                  </button>
                  <div className="dropdown-section">One-Click to Desktop</div>
                  <button
                    className="dropdown-item"
                    onClick={() => handleExportDesktop("txt")}
                  >
                    <FileText size={14} />
                    Quick Desktop .txt
                  </button>
                  <button
                    className="dropdown-item"
                    onClick={() => handleExportDesktop("csv")}
                  >
                    <FileSpreadsheet size={14} />
                    Quick Desktop .csv
                  </button>
                  <button
                    className="dropdown-item"
                    onClick={() => handleExportDesktop("json")}
                  >
                    <FileJson size={14} />
                    Quick Desktop .json
                  </button>
                </div>
              )}
            </div>

            <button
              className="btn btn-circle"
              onClick={() => setThemeOpen(true)}
              title="Appearance & Themes (Dark / Light / Custom)"
              aria-label="Themes"
            >
              <Palette size={15} />
            </button>

            <button
              className="btn btn-circle"
              onClick={() => setSettingsOpen(true)}
              title="Settings & Data Sources"
              aria-label="Settings"
            >
              <Settings size={15} />
            </button>
          </div>
        </header>

        {/* Live Sync Progress Banner (isolated from table re-renders) */}
        <ProgressBanner syncing={syncing} fallbackMessage={syncFallbackMsg} />

        {/* Analytics Bento Row (SVG Radial Rings + Budget/Deals) */}
        <AnalyticsBento
          games={games}
          onSelectOnSale={handleSelectOnSale}
          onSelectNotOnGogWishlist={handleSelectNotOnGogWishlist}
        />

        {/* Elevated Table Card */}
        <section className="table-card">
          <div className="table-toolbar">
            <div className="toolbar-left">
              <h2 className="view-title">{TAB_TITLES[activeTab]}</h2>
              <span className="view-count">{filteredGames.length}</span>
            </div>

            <div className="toolbar-right">
              <div className="toolbar-group">
                <button
                  className={`filter-pill ${onlyOnSale ? "active" : ""}`}
                  onClick={() => setOnlyOnSale((v) => !v)}
                  title="Show only games currently discounted on GOG"
                >
                  <Flame size={13} />
                  On Sale
                </button>

                <button
                  className={`filter-pill ${
                    onlyNotOnGogWishlist ? "active-purple" : ""
                  }`}
                  onClick={() => setOnlyNotOnGogWishlist((v) => !v)}
                  title="Show only games not yet on your GOG.com Wishlist"
                >
                  <HeartOff size={13} />
                  Not on GOG WL
                </button>

                {activeTab !== "to_buy" && activeTab !== "owned_on_gog" && (
                  <button
                    className={`filter-pill ${
                      hideOwnedOnGog ? "active-purple" : ""
                    }`}
                    onClick={() => setHideOwnedOnGog((v) => !v)}
                  >
                    Hide Owned on GOG
                  </button>
                )}
              </div>

              <span className="toolbar-divider" aria-hidden="true" />

              <div className="toolbar-group">
                <div className="dropdown sort-select-wrap" ref={sortRef}>
                  <button
                    type="button"
                    className={`sort-select-trigger ${sortMenuOpen ? "open" : ""}`}
                    onClick={() => setSortMenuOpen((v) => !v)}
                    aria-haspopup="listbox"
                    aria-expanded={sortMenuOpen}
                  >
                    <span>
                      {SORT_OPTIONS.find((o) => o.value === sortField)?.label ??
                        "Sort: Name"}
                    </span>
                    <ChevronDown
                      size={13}
                      className={`sort-select-chevron ${sortMenuOpen ? "open" : ""}`}
                    />
                  </button>
                  {sortMenuOpen && (
                    <div
                      className="dropdown-menu sort-dropdown-menu"
                      role="listbox"
                    >
                      {SORT_OPTIONS.map((opt) => {
                        const active = opt.value === sortField;
                        return (
                          <button
                            key={opt.value}
                            type="button"
                            role="option"
                            aria-selected={active}
                            className={`dropdown-item sort-dropdown-item ${
                              active ? "active" : ""
                            }`}
                            onClick={() => {
                              setSortField(opt.value);
                              setSortMenuOpen(false);
                            }}
                          >
                            <span>{opt.label}</span>
                            {active && <Check size={13} />}
                          </button>
                        );
                      })}
                    </div>
                  )}
                </div>

                <button
                  className="sort-dir-btn"
                  onClick={() =>
                    setSortDir((d) => (d === "asc" ? "desc" : "asc"))
                  }
                  title={`Toggle sort direction (${sortDir.toUpperCase()})`}
                >
                  <ArrowDownUp size={13} />
                  {sortDir.toUpperCase()}
                </button>
              </div>
            </div>
          </div>

          <div
            className="table-scroll"
            ref={tableScrollRef}
            onScroll={handleTableScroll}
          >
            {filteredGames.length === 0 ? (
              <div className="empty-state">
                <Library size={36} color="var(--text-muted)" />
                <h3>
                  {games.length === 0
                    ? "Ready to start your DRM-free migration"
                    : "No games match your current view"}
                </h3>
                <p>
                  {games.length === 0
                    ? "Open Settings to connect your Steam profile & Heronite GOG cache, then click Sync Library to map your collection."
                    : "Try selecting another category in the sidebar or clearing your search / deal filters."}
                </p>
              </div>
            ) : (
              <table>
                <thead>
                  <tr>
                    <th>Game</th>
                    <th>Source</th>
                    <th>GOG Match</th>
                    <th>GOG Price</th>
                    <th style={{ textAlign: "right" }}>Actions</th>
                  </tr>
                </thead>
                <tbody>
                  {topSpacerHeight > 0 && (
                    <tr aria-hidden="true">
                      <td
                        colSpan={5}
                        style={{
                          height: topSpacerHeight,
                          padding: 0,
                          border: "none",
                        }}
                      />
                    </tr>
                  )}
                  {visibleGames.map((g) => (
                    <GameRow
                      key={g.steamAppid}
                      game={g}
                      onMatchOverride={handleMatchOverride}
                      onToggleOwnedOnGog={handleToggleOwnedOnGog}
                      onToggleSkipped={handleToggleSkipped}
                      onEdit={setEditingGame}
                      onOpenExternal={openExternal}
                    />
                  ))}
                  {bottomSpacerHeight > 0 && (
                    <tr aria-hidden="true">
                      <td
                        colSpan={5}
                        style={{
                          height: bottomSpacerHeight,
                          padding: 0,
                          border: "none",
                        }}
                      />
                    </tr>
                  )}
                </tbody>
              </table>
            )}
          </div>
        </section>
      </div>

      {/* Modals */}
      <PasteImportModal
        open={pasteOpen}
        importing={syncing}
        onClose={() => setPasteOpen(false)}
        onImport={handlePasteImport}
      />

      <SettingsModal
        open={settingsOpen}
        settings={settings}
        onClose={() => setSettingsOpen(false)}
        onSave={handleSaveSettings}
        onClearLibrary={handleClearLibrary}
        onOpenSteamLogin={handleOpenSteamLogin}
        onOpenThemes={() => {
          setSettingsOpen(false);
          setThemeOpen(true);
        }}
      />

      <ThemeModal
        open={themeOpen}
        themeState={themeState}
        computed={computedTheme}
        onChange={setThemeState}
        onClose={() => setThemeOpen(false)}
      />

      <EditMatchModal
        game={editingGame}
        onClose={() => setEditingGame(null)}
        onSave={handleSaveManualOverride}
      />

      {/* Toast Notification */}
      {toast && (
        <div className={`toast ${toast.kind}`}>
          <span>{toast.message}</span>
        </div>
      )}
    </div>
  );
}
