use crate::gog::GogProduct;
use crate::models::MatchStatus;
use regex::Regex;
use std::sync::OnceLock;

#[derive(Debug, Clone)]
pub struct MatchDecision {
    pub status: MatchStatus,
    pub product: Option<GogProduct>,
    pub reason: String,
}

/// Normalize a game title for comparison: strips trademark symbols, punctuation,
/// colons/dashes, smart quotes, collapses whitespace, and lowercases.
pub fn normalize_title(title: &str) -> String {
    static RE_TM: OnceLock<Regex> = OnceLock::new();
    static RE_NON_ALNUM: OnceLock<Regex> = OnceLock::new();
    static RE_SPACES: OnceLock<Regex> = OnceLock::new();

    let re_tm = RE_TM.get_or_init(|| Regex::new(r"[™®©]").unwrap());
    let re_non_alnum = RE_NON_ALNUM.get_or_init(|| Regex::new(r"[^a-z0-9\s]").unwrap());
    let re_spaces = RE_SPACES.get_or_init(|| Regex::new(r"\s+").unwrap());

    let s = re_tm.replace_all(title, "");
    let s = s
        .replace(['’', '‘', '`', '´'], "'")
        .replace(['–', '—', '−'], "-")
        .replace('&', " and ")
        .to_lowercase();

    // Remove apostrophes before stripping punctuation so "Director's" -> "directors", "Assassin's" -> "assassins"
    let s = s.replace('\'', "");
    let s = re_non_alnum.replace_all(&s, " ");
    let s = re_spaces.replace_all(&s, " ");
    s.trim().to_string()
}

/// Strip common edition/bundle/remaster suffixes from a title to recover the base title.
pub fn strip_edition_suffix(title: &str) -> String {
    static RE_EDITION: OnceLock<Regex> = OnceLock::new();
    static RE_PARENS: OnceLock<Regex> = OnceLock::new();

    let re_parens = RE_PARENS.get_or_init(|| {
        Regex::new(r"(?i)\s*[\(\[]\s*(?:remastered|goty|definitive|complete|enhanced|classic|\d{4}|hd|directors?\s+cut|game\s+of\s+the\s+year|edition|pack|bundle)\s*[\)\]]").unwrap()
    });

    let re_edition = RE_EDITION.get_or_init(|| {
        Regex::new(
            r"(?i)(?:\s*[-–—:]\s*|\s+)(?:definitive\s+edition|game\s+of\s+the\s+year\s+edition|game\s+of\s+the\s+year|goty\s+edition|goty|director'?s\s+cut|remastered\s+edition|remastered|enhanced\s+edition|complete\s+edition|ultimate\s+edition|gold\s+edition|deluxe\s+edition|special\s+edition|anniversary\s+edition|legendary\s+edition|royal\s+edition|imperial\s+edition|collector'?s\s+edition|premium\s+edition|standard\s+edition|platinum\s+edition|platinum|complete\s+pack|collection|bundle|hd\s+edition|hd|classic\s+edition|pc\s+edition)$"
        )
        .unwrap()
    });

    let mut current = title.trim().to_string();
    current = re_parens.replace_all(&current, "").trim().to_string();

    // Iteratively strip trailing suffixes (e.g. "Game: GOTY - Enhanced Edition")
    for _ in 0..3 {
        let next = re_edition.replace(&current, "").trim().to_string();
        let next = next.trim_end_matches([':', '-', '–', '—']).trim().to_string();
        if next == current || next.is_empty() {
            break;
        }
        current = next;
    }

    current
}

/// Clean a title for catalog search queries (strips trademarks and noisy brackets).
pub fn clean_search_title(title: &str) -> String {
    static RE_TM: OnceLock<Regex> = OnceLock::new();
    static RE_SPACES: OnceLock<Regex> = OnceLock::new();
    let re_tm = RE_TM.get_or_init(|| Regex::new(r"[™®©]").unwrap());
    let re_spaces = RE_SPACES.get_or_init(|| Regex::new(r"\s+").unwrap());

    let s = re_tm.replace_all(title, "");
    re_spaces.replace_all(s.trim(), " ").to_string()
}

/// Generate a GOG store slug candidate from a game title (e.g. "Hollow Knight" -> "hollow_knight").
pub fn to_gog_slug(title: &str) -> String {
    normalize_title(title).replace(' ', "_")
}

/// Check whether the candidate GOG title represents an edition/bundle/pack variant.
fn is_edition_or_bundle_title(raw_title: &str) -> bool {
    let norm = normalize_title(raw_title);
    let stripped = normalize_title(&strip_edition_suffix(raw_title));
    if norm != stripped {
        return true;
    }
    let lower = raw_title.to_lowercase();
    lower.contains("platinum")
        || lower.contains("goty")
        || lower.contains("game of the year")
        || lower.contains("definitive")
        || lower.contains("enhanced")
        || lower.contains("complete")
        || lower.contains("remastered")
        || lower.contains("director's cut")
        || lower.contains("directors cut")
        || lower.contains("bundle")
        || lower.contains("pack")
        || lower.contains("collection")
        || lower.contains("trilogy")
}

/// Check if release years indicate a remake-vs-classic mismatch (e.g., RE2 2019 vs 1998,
/// RE3 2020 vs 1999, Dead Space 2023 vs 2008).
/// Returns `Some(reason)` when the candidate should be rejected due to a year mismatch.
pub fn check_release_year_mismatch(
    steam_year: Option<i32>,
    gog_year: Option<i32>,
    is_edition_or_pack: bool,
) -> Option<String> {
    let (sy, gy) = match (steam_year, gog_year) {
        (Some(s), Some(g)) if s > 1970 && g > 1970 => (s, g),
        _ => return None,
    };

    let diff = sy - gy; // positive means Steam is newer (e.g., 2019 - 1998 = +21)
    let abs_diff = diff.abs();

    // If GOG release is 5+ years OLDER than Steam release, it's almost certainly
    // a classic original vs a modern remake (RE2 2019 vs 1998, Dead Space 2023 vs 2008).
    if diff >= 5 {
        return Some(format!(
            "Release year mismatch: Steam {} vs GOG {} (likely remake vs classic)",
            sy, gy
        ));
    }

    // If GOG release is 8+ years NEWER than Steam release and not a remaster/bundle,
    // also flag as a mismatch (e.g., Steam classic vs GOG remake).
    if abs_diff >= 8 && !is_edition_or_pack {
        return Some(format!(
            "Release year mismatch: Steam {} vs GOG {} ({} year gap)",
            sy, gy, abs_diff
        ));
    }

    // Even for packs/remasters, a 12+ year newer gap is suspicious unless exact title matches
    if abs_diff >= 12 {
        return Some(format!(
            "Large release year gap: Steam {} vs GOG {}",
            sy, gy
        ));
    }

    None
}

/// Token Jaccard similarity between two normalized strings.
fn token_similarity(a: &str, b: &str) -> f64 {
    let ta: std::collections::HashSet<&str> = a.split_whitespace().collect();
    let tb: std::collections::HashSet<&str> = b.split_whitespace().collect();
    if ta.is_empty() || tb.is_empty() {
        return 0.0;
    }
    let inter = ta.intersection(&tb).count() as f64;
    let union = ta.union(&tb).count() as f64;
    inter / union
}

/// Evaluate GOG catalog candidates against a Steam game title and release year.
pub fn match_steam_to_gog(
    steam_title: &str,
    steam_release_year: Option<i32>,
    candidates: &[GogProduct],
) -> MatchDecision {
    if candidates.is_empty() {
        return MatchDecision {
            status: MatchStatus::Unavailable,
            product: None,
            reason: "No GOG catalog candidates found".to_string(),
        };
    }

    let steam_norm = normalize_title(steam_title);
    let steam_base = normalize_title(&strip_edition_suffix(steam_title));

    let mut best_exact: Option<(i32, &GogProduct, String)> = None;
    let mut best_edition: Option<(i32, &GogProduct, String)> = None;
    let mut best_review: Option<(f64, &GogProduct, String)> = None;
    let mut rejected_year_reason: Option<String> = None;

    for cand in candidates {
        let gog_norm = normalize_title(&cand.title);
        let gog_base = normalize_title(&strip_edition_suffix(&cand.title));
        let gog_is_edition =
            is_edition_or_bundle_title(&cand.title) || cand.product_type.as_deref() == Some("pack");

        // Release-year mismatch guard
        if let Some(year_reason) =
            check_release_year_mismatch(steam_release_year, cand.release_year, gog_is_edition)
        {
            if steam_norm == gog_norm || steam_base == gog_base {
                rejected_year_reason = Some(year_reason);
            }
            continue;
        }

        let year_delta = match (steam_release_year, cand.release_year) {
            (Some(s), Some(g)) => (s - g).abs(),
            _ => 2,
        };

        // 1. Exact normalized title match
        if steam_norm == gog_norm {
            let score = 100 - year_delta;
            if best_exact.as_ref().map_or(true, |(s, _, _)| score > *s) {
                best_exact = Some((score, cand, "Exact normalized title match".to_string()));
            }
            continue;
        }

        // 2. Base-title match (Edition / Bundle / Remaster / Pack equivalent)
        if !steam_base.is_empty() && steam_base == gog_base {
            let score = 90 - year_delta + if gog_is_edition { 5 } else { 0 };
            if best_edition.as_ref().map_or(true, |(s, _, _)| score > *s) {
                best_edition = Some((
                    score,
                    cand,
                    format!("Base title match ({} <-> {})", steam_title, cand.title),
                ));
            }
            continue;
        }

        // 3. Containment check for packs/bundles (e.g., "F.E.A.R." inside "F.E.A.R. Platinum")
        if !steam_base.is_empty()
            && gog_norm.starts_with(&format!("{} ", steam_base))
            && gog_is_edition
        {
            let score = 80 - year_delta;
            if best_edition.as_ref().map_or(true, |(s, _, _)| score > *s) {
                best_edition = Some((
                    score,
                    cand,
                    format!("Edition/pack match: {}", cand.title),
                ));
            }
            continue;
        }

        // 4. Fuzzy token overlap -> NeedsReview
        let sim = token_similarity(&steam_base, &gog_base);
        if sim >= 0.65 {
            if best_review.as_ref().map_or(true, |(s, _, _)| sim > *s) {
                best_review = Some((
                    sim,
                    cand,
                    format!("Partial title match ({:.0}% token overlap)", sim * 100.0),
                ));
            }
        }
    }

    if let Some((_, prod, reason)) = best_exact {
        return MatchDecision {
            status: MatchStatus::Exact,
            product: Some(prod.clone()),
            reason,
        };
    }

    if let Some((_, prod, reason)) = best_edition {
        return MatchDecision {
            status: MatchStatus::EditionOrBundle,
            product: Some(prod.clone()),
            reason,
        };
    }

    if let Some((_, prod, reason)) = best_review {
        return MatchDecision {
            status: MatchStatus::NeedsReview,
            product: Some(prod.clone()),
            reason,
        };
    }

    MatchDecision {
        status: MatchStatus::Unavailable,
        product: None,
        reason: rejected_year_reason.unwrap_or_else(|| "No matching GOG product".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mock_gog(title: &str, year: Option<i32>, product_type: &str) -> GogProduct {
        GogProduct {
            id: "123".to_string(),
            title: title.to_string(),
            slug: to_gog_slug(title),
            url: format!("https://www.gog.com/en/game/{}", to_gog_slug(title)),
            release_year: year,
            coming_soon: false,
            base_price: Some(19.99),
            final_price: Some(9.99),
            discount_percent: Some(50),
            currency: Some("USD".to_string()),
            product_type: Some(product_type.to_string()),
        }
    }

    #[test]
    fn test_normalize_title_trademarks_and_punctuation() {
        assert_eq!(normalize_title("DOOM™ Eternal®"), "doom eternal");
        assert_eq!(
            normalize_title("Assassin’s Creed®: Director's Cut"),
            "assassins creed directors cut"
        );
        assert_eq!(normalize_title("F.E.A.R. Platinum"), "f e a r platinum");
    }

    #[test]
    fn test_strip_edition_suffix() {
        assert_eq!(strip_edition_suffix("Tomb Raider GOTY"), "Tomb Raider");
        assert_eq!(
            strip_edition_suffix("Metro Exodus Enhanced Edition"),
            "Metro Exodus"
        );
        assert_eq!(
            strip_edition_suffix("Divinity: Original Sin 2 - Definitive Edition"),
            "Divinity: Original Sin 2"
        );
        assert_eq!(
            strip_edition_suffix("Death Stranding Director's Cut"),
            "Death Stranding"
        );
        assert_eq!(strip_edition_suffix("F.E.A.R. Platinum"), "F.E.A.R.");
    }

    #[test]
    fn test_remake_vs_classic_year_guard_re2() {
        let gog_classic = mock_gog("Resident Evil 2", Some(1998), "game");
        let decision = match_steam_to_gog("Resident Evil 2", Some(2019), &[gog_classic]);
        assert_eq!(decision.status, MatchStatus::Unavailable);
        assert!(decision.reason.contains("Release year mismatch"));
    }

    #[test]
    fn test_remake_vs_classic_year_guard_re3_and_dead_space() {
        let re3_classic = mock_gog("Resident Evil 3", Some(1999), "game");
        let d1 = match_steam_to_gog("Resident Evil 3", Some(2020), &[re3_classic]);
        assert_eq!(d1.status, MatchStatus::Unavailable);

        let ds_classic = mock_gog("Dead Space", Some(2008), "game");
        let d2 = match_steam_to_gog("Dead Space", Some(2023), &[ds_classic]);
        assert_eq!(d2.status, MatchStatus::Unavailable);
    }

    #[test]
    fn test_edition_and_bundle_matching() {
        let fear_plat = mock_gog("F.E.A.R. Platinum", Some(2006), "pack");
        let d1 = match_steam_to_gog("F.E.A.R.", Some(2005), &[fear_plat]);
        assert_eq!(d1.status, MatchStatus::EditionOrBundle);

        let tr_goty = mock_gog("Tomb Raider GOTY", Some(2014), "pack");
        let d2 = match_steam_to_gog("Tomb Raider", Some(2013), &[tr_goty]);
        assert_eq!(d2.status, MatchStatus::EditionOrBundle);

        let metro_ee = mock_gog("Metro Exodus Enhanced Edition", Some(2021), "game");
        let d3 = match_steam_to_gog("Metro Exodus", Some(2019), &[metro_ee]);
        assert_eq!(d3.status, MatchStatus::EditionOrBundle);
    }

    #[test]
    fn test_exact_match() {
        let hk = mock_gog("Hollow Knight", Some(2017), "game");
        let d = match_steam_to_gog("Hollow Knight™", Some(2017), &[hk]);
        assert_eq!(d.status, MatchStatus::Exact);
    }
}
