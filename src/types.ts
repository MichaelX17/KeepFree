export type MatchStatus =
  | "Exact"
  | "EditionOrBundle"
  | "NeedsReview"
  | "Unavailable";

export interface GameRecord {
  steamAppid: number;
  title: string;
  ownedOnSteam: boolean;
  onWishlist: boolean;
  onGogWishlist: boolean;
  playtimeMinutes: number;
  steamReleaseYear: number | null;
  steamSource: string;

  gogId: string | null;
  gogTitle: string | null;
  gogSlug: string | null;
  gogUrl: string | null;
  gogReleaseYear: number | null;
  gogComingSoon: boolean;
  gogBasePrice: number | null;
  gogFinalPrice: number | null;
  gogDiscountPercent: number | null;
  gogCurrency: string | null;

  rawMatchStatus: MatchStatus;
  matchStatus: MatchStatus;
  matchReason: string | null;
  manualMatchOverride: MatchStatus | null;

  ownedOnGogAuto: boolean;
  manualOwnedOnGog: boolean | null;
  ownedOnGog: boolean;
  skipped: boolean;
  manualGogUrl: string | null;
  updatedAt: string;
}

export interface AppSettings {
  steamIdInput: string;
  resolvedSteamId: string | null;
  steamApiKey: string;
  steamPath: string;
  heroicLibraryPath: string;
  gogUsername: string;
  useLocalFallbacks: boolean;
  steamWebOwnedCount?: number;
  hasSteamApiKey?: boolean;
  lastSyncAt: string | null;
}

export interface SteamLoginCompletePayload {
  ownedCount: number;
  steamId: string | null;
}

export interface DetectedGogLibrary {
  source: string;
  path: string;
  count: number;
}

export interface LocalSteamAccount {
  steamId: string;
  accountName: string;
  personaName: string;
  mostRecent: boolean;
}

export interface SyncProgressEvent {
  phase: string;
  current: number;
  total: number;
  currentTitle: string | null;
  message: string;
}

export interface SyncSummary {
  totalGames: number;
  ownedCount: number;
  wishlistCount: number;
  gogAvailableCount: number;
  needsReviewCount: number;
  heroicOwnedMatched: number;
  warnings: string[];
}

export interface PasteImportResult {
  parsedCount: number;
  savedCount: number;
}

export type ExportFormat = "txt" | "csv" | "json";

export type FilterTab =
  | "all"
  | "to_buy"
  | "gog_owned"
  | "gog_wishlist"
  | "gog_user_wishlist"
  | "non_gog_owned"
  | "non_gog_wishlist"
  | "needs_review"
  | "owned_on_gog"
  | "skipped";

export type SortField =
  | "title"
  | "playtime"
  | "price"
  | "discount"
  | "releaseYear";

export type SortDirection = "asc" | "desc";
