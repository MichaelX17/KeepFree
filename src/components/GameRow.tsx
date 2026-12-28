import { memo } from "react";
import { Ban, Check, ExternalLink, Gamepad2, Link2, X } from "lucide-react";
import { GameRecord, MatchStatus } from "../types";
import { formatPrice } from "../utils/currency";

interface Props {
  game: GameRecord;
  onMatchOverride: (steamAppid: number, status: MatchStatus | null) => void;
  onToggleOwnedOnGog: (steamAppid: number, currentOwned: boolean) => void;
  onToggleSkipped: (steamAppid: number, currentSkipped: boolean) => void;
  onEdit: (game: GameRecord) => void;
  onOpenExternal: (url: string) => void;
}

export const GameRow = memo(function GameRow({
  game: g,
  onMatchOverride,
  onToggleOwnedOnGog,
  onToggleSkipped,
  onEdit,
  onOpenExternal,
}: Props) {
  return (
    <tr className={g.skipped ? "row-skipped" : undefined}>
      <td>
        <div className="game-title-cell">
          <div className="game-title-main">
            <span>{g.title}</span>
            {g.ownedOnGog && (
              <span className="badge badge-owned-gog">Owned on GOG</span>
            )}
            {g.onGogWishlist && (
              <span className="badge badge-coming">GOG Wishlist</span>
            )}
            {g.skipped && (
              <span className="badge badge-unavailable">Skipped</span>
            )}
          </div>
          <div className="game-sub-meta">
            <span>
              {g.steamSource === "gog_wishlist"
                ? "GOG.com Wishlist"
                : g.steamSource === "gog_owned"
                  ? "GOG Library"
                  : `AppID ${g.steamAppid}`}
            </span>
            {g.steamReleaseYear && <span>· {g.steamReleaseYear}</span>}
            {g.playtimeMinutes > 0 && (
              <span>· {(g.playtimeMinutes / 60).toFixed(1)} hrs</span>
            )}
          </div>
        </div>
      </td>

      <td>
        <div style={{ display: "flex", gap: 5, flexWrap: "wrap" }}>
          {g.ownedOnSteam && (
            <span className="badge badge-owned-steam">Steam Owned</span>
          )}
          {g.onWishlist && (
            <span className="badge badge-wishlist">Steam WL</span>
          )}
          {!g.ownedOnSteam && !g.onWishlist && (
            <span className="badge badge-coming">GOG Only</span>
          )}
        </div>
      </td>

      <td>
        <div className="game-title-cell">
          <div
            style={{
              display: "flex",
              alignItems: "center",
              gap: 6,
              flexWrap: "wrap",
            }}
          >
            {g.matchStatus === "Exact" && (
              <span className="badge badge-exact">Exact</span>
            )}
            {g.matchStatus === "EditionOrBundle" && (
              <span className="badge badge-edition">Edition / Bundle</span>
            )}
            {g.matchStatus === "NeedsReview" && (
              <span className="badge badge-review">Needs Review</span>
            )}
            {g.matchStatus === "Unavailable" && (
              <span className="badge badge-unavailable">Unavailable</span>
            )}
            {g.gogComingSoon && (
              <span className="badge badge-coming">Coming Soon</span>
            )}
            {g.gogTitle &&
              g.gogTitle.toLowerCase() !== g.title.toLowerCase() && (
                <span style={{ fontSize: 12, color: "var(--text-secondary)" }}>
                  {g.gogTitle}
                  {g.gogReleaseYear ? ` (${g.gogReleaseYear})` : ""}
                </span>
              )}
          </div>
          {g.matchReason && (
            <span className="game-sub-meta">{g.matchReason}</span>
          )}
        </div>
      </td>

      <td>
        {g.gogComingSoon ? (
          <span
            style={{
              color: "var(--violet-light)",
              fontSize: 12,
              fontWeight: 600,
            }}
          >
            TBA
          </span>
        ) : g.gogFinalPrice !== null ? (
          <div className="price-cell">
            <span className="price-final">
              {formatPrice(g.gogFinalPrice, g.gogCurrency)}
            </span>
            {g.gogBasePrice !== null && g.gogBasePrice > g.gogFinalPrice && (
              <span className="price-base">
                {formatPrice(g.gogBasePrice, g.gogCurrency)}
              </span>
            )}
            {g.gogDiscountPercent !== null && g.gogDiscountPercent > 0 && (
              <span className="discount-pill">-{g.gogDiscountPercent}%</span>
            )}
          </div>
        ) : (
          <span style={{ color: "var(--text-muted)" }}>—</span>
        )}
      </td>

      <td>
        <div className="row-actions">
          {g.matchStatus === "NeedsReview" && (
            <>
              <button
                className="btn-icon confirm"
                title="Confirm GOG match"
                onClick={() => onMatchOverride(g.steamAppid, "Exact")}
              >
                <Check size={14} />
                Confirm
              </button>
              <button
                className="btn-icon reject"
                title="Reject match (mark Unavailable)"
                onClick={() => onMatchOverride(g.steamAppid, "Unavailable")}
              >
                <X size={14} />
                Reject
              </button>
            </>
          )}

          <button
            className={`btn-icon ${g.ownedOnGog ? "owned-active" : ""}`}
            title={
              g.ownedOnGog ? "Unmark Owned on GOG" : "Mark as Owned on GOG"
            }
            onClick={() => onToggleOwnedOnGog(g.steamAppid, g.ownedOnGog)}
          >
            <Gamepad2 size={14} />
          </button>

          <button
            className={`btn-icon ${g.skipped ? "skip-active" : ""}`}
            title={
              g.skipped
                ? "Restore to migration list"
                : "Skip / Won't re-buy on GOG"
            }
            onClick={() => onToggleSkipped(g.steamAppid, g.skipped)}
          >
            <Ban size={13} />
          </button>

          <button
            className="btn-icon"
            title="Edit GOG match or link custom GOG URL"
            onClick={() => onEdit(g)}
          >
            <Link2 size={13} />
          </button>

          {g.steamSource !== "gog_wishlist" &&
            g.steamSource !== "gog_owned" && (
              <button
                className="btn-icon"
                title="Open Steam Store page"
                onClick={() =>
                  onOpenExternal(
                    `https://store.steampowered.com/app/${g.steamAppid}`
                  )
                }
              >
                Steam
                <ExternalLink size={12} />
              </button>
            )}

          {g.gogUrl && (
            <button
              className="btn-icon"
              title="Open GOG Store page"
              onClick={() => onOpenExternal(g.gogUrl!)}
            >
              GOG
              <ExternalLink size={12} />
            </button>
          )}
        </div>
      </td>
    </tr>
  );
});
