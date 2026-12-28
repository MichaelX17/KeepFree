import { memo, useMemo } from "react";
import { FilterTab, GameRecord } from "../types";
import {
  AlertTriangle,
  Ban,
  CheckCircle2,
  Gamepad2,
  Heart,
  Layers,
  ShieldOff,
  ShoppingBag,
  Sparkles,
} from "lucide-react";

interface Props {
  activeTab: FilterTab;
  tabCounts: Record<FilterTab, number>;
  games: GameRecord[];
  onSelectTab: (tab: FilterTab) => void;
}

const isGogAvail = (g: GameRecord) =>
  g.matchStatus === "Exact" || g.matchStatus === "EditionOrBundle";

export const Sidebar = memo(function Sidebar({
  activeTab,
  tabCounts,
  games,
  onSelectTab,
}: Props) {
  const { activeGogPoolLen, migrated, pct } = useMemo(() => {
    let pool = 0;
    let mig = 0;
    for (const g of games) {
      if ((g.ownedOnSteam || g.onWishlist) && isGogAvail(g) && !g.skipped) {
        pool++;
        if (g.ownedOnGog) mig++;
      }
    }
    return {
      activeGogPoolLen: pool,
      migrated: mig,
      pct: pool > 0 ? Math.round((mig / pool) * 100) : 0,
    };
  }, [games]);

  return (
    <aside className="sidebar">
      <div className="sidebar-brand">
        <div className="brand-orb">
          <img src="/app-logo.png" alt="KeepFree logo" className="brand-logo" />
        </div>
        <div className="brand-text">
          <h1>KeepFree</h1>
          <span>Steam → GOG DRM-Free</span>
        </div>
      </div>

      <nav className="sidebar-nav">
        <div className="nav-group">
          <div className="nav-group-label">Migration</div>
          <button
            className={`nav-item ${activeTab === "to_buy" ? "active" : ""}`}
            onClick={() => onSelectTab("to_buy")}
          >
            <span className="nav-item-left">
              <ShoppingBag size={15} />
              <span>To Buy on GOG</span>
            </span>
            <span className="nav-badge">{tabCounts.to_buy}</span>
          </button>

          <button
            className={`nav-item ${activeTab === "needs_review" ? "active" : ""}`}
            onClick={() => onSelectTab("needs_review")}
          >
            <span className="nav-item-left">
              <AlertTriangle size={15} />
              <span>Needs Review</span>
            </span>
            <span
              className={`nav-badge ${
                tabCounts.needs_review > 0 ? "accent-amber" : ""
              }`}
            >
              {tabCounts.needs_review}
            </span>
          </button>

          <button
            className={`nav-item ${activeTab === "skipped" ? "active" : ""}`}
            onClick={() => onSelectTab("skipped")}
          >
            <span className="nav-item-left">
              <Ban size={15} />
              <span>Skipped</span>
            </span>
            <span className="nav-badge">{tabCounts.skipped}</span>
          </button>
        </div>

        <div className="nav-group">
          <div className="nav-group-label">Steam Library</div>
          <button
            className={`nav-item ${activeTab === "all" ? "active" : ""}`}
            onClick={() => onSelectTab("all")}
          >
            <span className="nav-item-left">
              <Layers size={15} />
              <span>All Games</span>
            </span>
            <span className="nav-badge">{tabCounts.all}</span>
          </button>

          <button
            className={`nav-item ${activeTab === "gog_owned" ? "active" : ""}`}
            onClick={() => onSelectTab("gog_owned")}
          >
            <span className="nav-item-left">
              <CheckCircle2 size={15} />
              <span>GOG — Owned</span>
            </span>
            <span className="nav-badge">{tabCounts.gog_owned}</span>
          </button>

          <button
            className={`nav-item ${activeTab === "gog_wishlist" ? "active" : ""}`}
            onClick={() => onSelectTab("gog_wishlist")}
          >
            <span className="nav-item-left">
              <Heart size={15} />
              <span>GOG — Wishlist</span>
            </span>
            <span className="nav-badge">{tabCounts.gog_wishlist}</span>
          </button>

          <button
            className={`nav-item ${activeTab === "non_gog_owned" ? "active" : ""}`}
            onClick={() => onSelectTab("non_gog_owned")}
          >
            <span className="nav-item-left">
              <ShieldOff size={15} />
              <span>Steam-Only — Owned</span>
            </span>
            <span className="nav-badge">{tabCounts.non_gog_owned}</span>
          </button>

          <button
            className={`nav-item ${activeTab === "non_gog_wishlist" ? "active" : ""}`}
            onClick={() => onSelectTab("non_gog_wishlist")}
          >
            <span className="nav-item-left">
              <ShieldOff size={15} />
              <span>Steam-Only — WL</span>
            </span>
            <span className="nav-badge">{tabCounts.non_gog_wishlist}</span>
          </button>
        </div>

        <div className="nav-group">
          <div className="nav-group-label">GOG Account</div>
          <button
            className={`nav-item ${activeTab === "owned_on_gog" ? "active" : ""}`}
            onClick={() => onSelectTab("owned_on_gog")}
          >
            <span className="nav-item-left">
              <Gamepad2 size={15} />
              <span>Owned on GOG</span>
            </span>
            <span className="nav-badge accent-purple">
              {tabCounts.owned_on_gog}
            </span>
          </button>

          <button
            className={`nav-item ${activeTab === "gog_user_wishlist" ? "active" : ""}`}
            onClick={() => onSelectTab("gog_user_wishlist")}
          >
            <span className="nav-item-left">
              <Sparkles size={15} />
              <span>GOG.com Wishlist</span>
            </span>
            <span className="nav-badge accent-purple">
              {tabCounts.gog_user_wishlist}
            </span>
          </button>
        </div>
      </nav>

      {/* Bottom Migration Progress Widget (Reference Image 4) */}
      <div className="sidebar-footer">
        <div className="sidebar-footer-top">
          <strong>DRM-Free Goal</strong>
          <span>{pct}%</span>
        </div>
        <div className="sidebar-progress-track">
          <div
            className="sidebar-progress-fill"
            style={{ width: `${Math.max(pct, migrated > 0 ? 3 : 0)}%` }}
          />
        </div>
        <div className="sidebar-footer-sub">
          {migrated} of {activeGogPoolLen} GOG games owned
        </div>
      </div>
    </aside>
  );
});
