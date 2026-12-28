import { memo, useMemo } from "react";
import { GameRecord } from "../types";
import { Flame, HeartOff } from "lucide-react";
import { formatPrice } from "../utils/currency";

interface Props {
  games: GameRecord[];
  onSelectOnSale: () => void;
  onSelectNotOnGogWishlist: () => void;
}

const isGogAvail = (g: GameRecord) =>
  g.matchStatus === "Exact" || g.matchStatus === "EditionOrBundle";

function RadialRing({
  pct,
  strokeId,
  fromColor,
  toColor,
  subLabel,
}: {
  pct: number;
  strokeId: string;
  fromColor: string;
  toColor: string;
  subLabel: string;
}) {
  const radius = 29;
  const circumference = 2 * Math.PI * radius;
  const clamped = Math.max(0, Math.min(100, pct));
  const offset = circumference - (clamped / 100) * circumference;

  return (
    <div className="ring-wrap">
      <svg width="72" height="72" viewBox="0 0 72 72">
        <defs>
          <linearGradient id={strokeId} x1="0%" y1="0%" x2="100%" y2="100%">
            <stop offset="0%" stopColor={fromColor} />
            <stop offset="100%" stopColor={toColor} />
          </linearGradient>
        </defs>
        <circle
          cx="36"
          cy="36"
          r={radius}
          fill="none"
          stroke="var(--ring-track)"
          strokeWidth="6.5"
        />
        <circle
          cx="36"
          cy="36"
          r={radius}
          fill="none"
          stroke={`url(#${strokeId})`}
          strokeWidth="6.5"
          strokeLinecap="round"
          strokeDasharray={circumference}
          strokeDashoffset={offset}
          style={{ transition: "stroke-dashoffset 0.45s ease" }}
        />
      </svg>
      <div className="ring-center">
        <span className="ring-pct">{clamped}%</span>
        <span className="ring-sub">{subLabel}</span>
      </div>
    </div>
  );
}

export const AnalyticsBento = memo(function AnalyticsBento({
  games,
  onSelectOnSale,
  onSelectNotOnGogWishlist,
}: Props) {
  const stats = useMemo(() => {
    let activeGogPoolLen = 0;
    let migrated = 0;
    let leftToBuyLen = 0;
    let totalNonSkipped = 0;
    let ownedSteamCount = 0;
    let wishlistOnlyCount = 0;
    let ownedOnGogTotal = 0;
    let finalCost = 0;
    let baseCost = 0;
    let onSaleCount = 0;
    let notOnGogWlCount = 0;
    const currencies = new Set<string>();

    for (const g of games) {
      if (g.ownedOnSteam) ownedSteamCount++;
      else if (g.onWishlist) wishlistOnlyCount++;
      if (g.ownedOnGog) ownedOnGogTotal++;

      const isSteamGame = g.ownedOnSteam || g.onWishlist;
      if (isSteamGame && !g.skipped) {
        totalNonSkipped++;
        if (isGogAvail(g)) {
          activeGogPoolLen++;
          if (g.ownedOnGog) {
            migrated++;
          } else {
            leftToBuyLen++;
            if (!g.gogComingSoon && g.gogFinalPrice !== null) {
              finalCost += g.gogFinalPrice;
              baseCost += g.gogBasePrice ?? g.gogFinalPrice;
              currencies.add((g.gogCurrency ?? "USD").toUpperCase());
            }
            if (!g.gogComingSoon && (g.gogDiscountPercent ?? 0) > 0) {
              onSaleCount++;
            }
            if (!g.onGogWishlist) {
              notOnGogWlCount++;
            }
          }
        }
      }
    }

    const migrationPct =
      activeGogPoolLen > 0 ? Math.round((migrated / activeGogPoolLen) * 100) : 0;
    const gogCoveragePct =
      totalNonSkipped > 0
        ? Math.round((activeGogPoolLen / totalNonSkipped) * 100)
        : 0;
    const nonGogCount = totalNonSkipped - activeGogPoolLen;
    const savings = Math.max(0, baseCost - finalCost);
    const primaryCurrency =
      currencies.size === 1 ? Array.from(currencies)[0] : "USD";
    const mixedCurrencies = currencies.size > 1;

    return {
      activeGogPoolLen,
      migrated,
      leftToBuyLen,
      migrationPct,
      gogCoveragePct,
      nonGogCount,
      ownedSteamCount,
      wishlistOnlyCount,
      ownedOnGogTotal,
      finalCost,
      savings,
      onSaleCount,
      notOnGogWlCount,
      primaryCurrency,
      mixedCurrencies,
    };
  }, [games]);

  const {
    activeGogPoolLen,
    migrated,
    leftToBuyLen,
    migrationPct,
    gogCoveragePct,
    nonGogCount,
    ownedSteamCount,
    wishlistOnlyCount,
    ownedOnGogTotal,
    finalCost,
    savings,
    onSaleCount,
    notOnGogWlCount,
    primaryCurrency,
    mixedCurrencies,
  } = stats;

  return (
    <div className="bento-grid">
      {/* Card 1: Migration Radial Ring (Images 2 & 3) */}
      <div className="bento-card">
        <RadialRing
          pct={migrationPct}
          strokeId="grad-migration"
          fromColor="var(--cyan)"
          toColor="var(--violet)"
          subLabel="Owned"
        />
        <div className="bento-info">
          <div className="bento-label">Migration Progress</div>
          <div className="legend-list">
            <div className="legend-row">
              <span>
                <span
                  className="legend-dot"
                  style={{ background: "var(--cyan)" }}
                />
                Owned on GOG
              </span>
              <strong>{migrated}</strong>
            </div>
            <div className="legend-row">
              <span>
                <span
                  className="legend-dot"
                  style={{ background: "var(--magenta)" }}
                />
                Left to Buy
              </span>
              <strong>{leftToBuyLen}</strong>
            </div>
          </div>
        </div>
      </div>

      {/* Card 2: GOG Store Coverage Ring */}
      <div className="bento-card">
        <RadialRing
          pct={gogCoveragePct}
          strokeId="grad-coverage"
          fromColor="var(--magenta)"
          toColor="var(--cyan)"
          subLabel="On GOG"
        />
        <div className="bento-info">
          <div className="bento-label">GOG Coverage</div>
          <div className="legend-list">
            <div className="legend-row">
              <span>
                <span
                  className="legend-dot"
                  style={{ background: "var(--emerald)" }}
                />
                GOG Available
              </span>
              <strong>{activeGogPoolLen}</strong>
            </div>
            <div className="legend-row">
              <span>
                <span
                  className="legend-dot"
                  style={{ background: "var(--text-muted)" }}
                />
                Steam-Only
              </span>
              <strong>{nonGogCount}</strong>
            </div>
          </div>
        </div>
      </div>

      {/* Card 3: Est. GOG Purchase Budget + Active Deals */}
      <div className="bento-card bento-card-col">
        <div>
          <div className="bento-label">Est. GOG Purchase Cost</div>
          <div className="bento-big">
            {mixedCurrencies ? "~" : ""}
            {formatPrice(finalCost, primaryCurrency)}
          </div>
          <div className="bento-meta">
            {savings > 0.01
              ? `Save ${formatPrice(savings, primaryCurrency)} with active sales`
              : `${leftToBuyLen} games remaining`}
          </div>
        </div>
        <div className="bento-action-row">
          {onSaleCount > 0 && (
            <button className="mini-pill sale" onClick={onSelectOnSale}>
              <Flame size={11} />
              {onSaleCount} on sale
            </button>
          )}
          {notOnGogWlCount > 0 && (
            <button className="mini-pill" onClick={onSelectNotOnGogWishlist}>
              <HeartOff size={11} />
              {notOnGogWlCount} not on WL
            </button>
          )}
        </div>
      </div>

      {/* Card 4: Library Totals */}
      <div className="bento-card bento-card-col">
        <div>
          <div className="bento-label">Total Indexed</div>
          <div className="bento-big">{games.length}</div>
        </div>
        <div className="legend-list">
          <div className="legend-row">
            <span>Steam Owned / WL</span>
            <strong>
              {ownedSteamCount} / {wishlistOnlyCount}
            </strong>
          </div>
          <div className="legend-row">
            <span>GOG Owned Total</span>
            <strong style={{ color: "var(--violet-text)" }}>{ownedOnGogTotal}</strong>
          </div>
        </div>
      </div>
    </div>
  );
});
