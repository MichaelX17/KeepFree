use crate::models::LocalSteamAccount;
use crate::steam::SteamGame;
use byteorder::{LittleEndian, ReadBytesExt};
use chrono::{DateTime, Datelike};
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufReader, Cursor, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::OnceLock;

const MAX_VDF_RECURSION_DEPTH: usize = 32;
const MAX_VDF_CSTRING_LEN: usize = 65_536;
const MAX_VDF_STRING_TABLE_ENTRIES: usize = 200_000;

/// Parse `~/.local/share/Steam/config/loginusers.vdf` (text VDF) to discover local Steam accounts.
pub fn parse_loginusers_vdf(content: &str) -> Vec<LocalSteamAccount> {
    static RE_BLOCK: OnceLock<Regex> = OnceLock::new();
    static RE_KV: OnceLock<Regex> = OnceLock::new();
    let re_block = RE_BLOCK.get_or_init(|| Regex::new(r#""(\d{17})"\s*\{([^}]*)\}"#).unwrap());
    let re_kv = RE_KV.get_or_init(|| Regex::new(r#""([^"]+)"\s+"([^"]*)""#).unwrap());

    let mut accounts = Vec::new();
    for cap in re_block.captures_iter(content) {
        let steam_id = cap[1].to_string();
        let body = &cap[2];
        let mut account_name = String::new();
        let mut persona_name = String::new();
        let mut most_recent = false;

        for kv in re_kv.captures_iter(body) {
            match kv[1].to_lowercase().as_str() {
                "accountname" => account_name = kv[2].to_string(),
                "personaname" => persona_name = kv[2].to_string(),
                "mostrecent" => most_recent = kv[2].trim() == "1",
                _ => {}
            }
        }

        if persona_name.is_empty() {
            persona_name = account_name.clone();
        }

        accounts.push(LocalSteamAccount {
            steam_id,
            account_name,
            persona_name,
            most_recent,
        });
    }

    accounts.sort_by(|a, b| b.most_recent.cmp(&a.most_recent));
    accounts
}

pub fn load_local_steam_accounts(steam_path: &Path) -> Result<Vec<LocalSteamAccount>, String> {
    let path = steam_path.join("config/loginusers.vdf");
    if !path.exists() {
        return Err(format!("loginusers.vdf not found at {}", path.display()));
    }
    let content = std::fs::read_to_string(&path)
        .map_err(|e| format!("Failed to read {}: {}", path.display(), e))?;
    Ok(parse_loginusers_vdf(&content))
}

#[derive(Debug, Clone)]
enum BinKvValue {
    Map(HashMap<String, BinKvValue>),
    String(String),
    Int32(i32),
    Other,
}

fn read_cstring<R: Read>(reader: &mut R) -> Result<String, String> {
    let mut bytes = Vec::new();
    loop {
        let b = reader.read_u8().map_err(|e| e.to_string())?;
        if b == 0 {
            break;
        }
        if bytes.len() >= MAX_VDF_CSTRING_LEN {
            return Err("Binary VDF string exceeded maximum length".to_string());
        }
        bytes.push(b);
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn read_bin_kv_map<R: Read>(
    reader: &mut R,
    string_table: Option<&[String]>,
    depth: usize,
) -> Result<HashMap<String, BinKvValue>, String> {
    if depth > MAX_VDF_RECURSION_DEPTH {
        return Err("Binary VDF exceeded maximum nesting depth".to_string());
    }
    let mut map = HashMap::new();
    loop {
        let type_byte = match reader.read_u8() {
            Ok(b) => b,
            Err(_) => break,
        };
        if type_byte == 0x08 {
            break;
        }

        let key = if let Some(table) = string_table {
            let idx = reader.read_u32::<LittleEndian>().map_err(|e| e.to_string())? as usize;
            table.get(idx).cloned().unwrap_or_default()
        } else {
            read_cstring(reader)?
        };

        let val = match type_byte {
            0x00 => BinKvValue::Map(read_bin_kv_map(reader, string_table, depth + 1)?),
            0x01 => BinKvValue::String(read_cstring(reader)?),
            0x02 => BinKvValue::Int32(reader.read_i32::<LittleEndian>().map_err(|e| e.to_string())?),
            0x03 => {
                let _ = reader.read_f32::<LittleEndian>().map_err(|e| e.to_string())?;
                BinKvValue::Other
            }
            0x04 => {
                // Pointer (u32)
                let _ = reader.read_u32::<LittleEndian>().map_err(|e| e.to_string())?;
                BinKvValue::Other
            }
            0x05 => {
                // WideString (UTF-16LE null-terminated)
                let mut chars = 0usize;
                loop {
                    let ch = reader.read_u16::<LittleEndian>().map_err(|e| e.to_string())?;
                    if ch == 0 {
                        break;
                    }
                    chars += 1;
                    if chars > MAX_VDF_CSTRING_LEN {
                        return Err("Binary VDF wide string exceeded maximum length".to_string());
                    }
                }
                BinKvValue::Other
            }
            0x06 => {
                // Color (4 bytes)
                let _ = reader.read_u32::<LittleEndian>().map_err(|e| e.to_string())?;
                BinKvValue::Other
            }
            0x07 => {
                let _ = reader.read_u64::<LittleEndian>().map_err(|e| e.to_string())?;
                BinKvValue::Other
            }
            _ => break,
        };

        map.insert(key.to_lowercase(), val);
    }
    Ok(map)
}

/// Stream-parse binary `appcache/packageinfo.vdf` to extract owned AppIDs without loading the entire file into RAM.
pub fn parse_packageinfo_vdf_reader<R: Read>(mut reader: R) -> Result<HashSet<u32>, String> {
    let magic = reader
        .read_u32::<LittleEndian>()
        .map_err(|e| format!("Invalid packageinfo.vdf header: {}", e))?;
    let _universe = reader
        .read_u32::<LittleEndian>()
        .map_err(|e| format!("Invalid packageinfo.vdf universe: {}", e))?;

    let has_pics_token = match magic {
        0x06565527 => false,
        0x06565528 => true,
        other => {
            return Err(format!(
                "Unsupported packageinfo.vdf magic: 0x{:08x}",
                other
            ))
        }
    };

    let mut appids = HashSet::new();

    loop {
        let Ok(pkg_id) = reader.read_u32::<LittleEndian>() else {
            break;
        };
        if pkg_id == 0xFFFF_FFFF {
            break;
        }

        let mut sha1 = [0u8; 20];
        if reader.read_exact(&mut sha1).is_err() {
            break;
        }
        let _change_num = match reader.read_u32::<LittleEndian>() {
            Ok(v) => v,
            Err(_) => break,
        };
        if has_pics_token && reader.read_u64::<LittleEndian>().is_err() {
            break;
        }

        let Ok(root) = read_bin_kv_map(&mut reader, None, 0) else {
            break;
        };

        // Package KV usually has a top-level map keyed by package_id string
        for val in root.values() {
            if let BinKvValue::Map(pkg_map) = val {
                if let Some(BinKvValue::Map(appids_map)) = pkg_map.get("appids") {
                    for app_val in appids_map.values() {
                        if let BinKvValue::Int32(id) = app_val {
                            if *id > 0 {
                                appids.insert(*id as u32);
                            }
                        }
                    }
                }
            }
        }
    }

    Ok(appids)
}

/// Parse binary `appcache/packageinfo.vdf` from an in-memory slice.
pub fn parse_packageinfo_vdf(data: &[u8]) -> Result<HashSet<u32>, String> {
    parse_packageinfo_vdf_reader(Cursor::new(data))
}

#[derive(Debug, Clone)]
pub struct LocalAppInfo {
    pub appid: u32,
    pub name: String,
    pub app_type: String,
    pub release_year: Option<i32>,
}

/// Stream-parse binary `appcache/appinfo.vdf` (v27/v28/v29) with seeking so huge 100MB+ files never load into RAM.
pub fn parse_appinfo_vdf_reader<R: Read + Seek>(
    mut reader: R,
    file_len: u64,
    filter_appids: Option<&HashSet<u32>>,
) -> Result<HashMap<u32, LocalAppInfo>, String> {
    let magic = reader
        .read_u32::<LittleEndian>()
        .map_err(|e| format!("Invalid appinfo.vdf header: {}", e))?;
    let _universe = reader
        .read_u32::<LittleEndian>()
        .map_err(|e| format!("Invalid appinfo.vdf universe: {}", e))?;

    let (has_bin_hash, string_table) = match magic {
        0x07564427 => (false, None),
        0x07564428 => (true, None),
        0x07564429 => {
            let table_offset = reader
                .read_i64::<LittleEndian>()
                .map_err(|e| format!("Invalid appinfo v29 string table offset: {}", e))?;
            let saved_pos = reader.stream_position().map_err(|e| e.to_string())?;
            let mut table = Vec::new();
            if table_offset > 0 && (table_offset as u64) < file_len {
                reader
                    .seek(SeekFrom::Start(table_offset as u64))
                    .map_err(|e| e.to_string())?;
                if let Ok(count) = reader.read_u32::<LittleEndian>() {
                    let capped_count = (count as usize).min(MAX_VDF_STRING_TABLE_ENTRIES);
                    table.reserve(capped_count);
                    for _ in 0..capped_count {
                        if let Ok(s) = read_cstring(&mut reader) {
                            table.push(s);
                        } else {
                            break;
                        }
                    }
                }
            }
            reader
                .seek(SeekFrom::Start(saved_pos))
                .map_err(|e| e.to_string())?;
            (true, Some(table))
        }
        other => {
            return Err(format!("Unsupported appinfo.vdf magic: 0x{:08x}", other));
        }
    };

    let mut apps = HashMap::new();
    let mut entry_buf: Vec<u8> = Vec::new();
    let meta_size: u64 = if has_bin_hash { 60 } else { 40 };

    loop {
        let Ok(appid) = reader.read_u32::<LittleEndian>() else {
            break;
        };
        if appid == 0 {
            break;
        }
        let Ok(size) = reader.read_u32::<LittleEndian>() else {
            break;
        };
        let entry_start = reader.stream_position().map_err(|e| e.to_string())?;
        let entry_end = entry_start.saturating_add(size as u64).min(file_len);

        // Skip entries we don't care about by seeking directly (0 bytes read!)
        if let Some(filter) = filter_appids {
            if !filter.contains(&appid) {
                if reader.seek(SeekFrom::Start(entry_end)).is_err() {
                    break;
                }
                continue;
            }
        }

        if entry_start + meta_size >= entry_end {
            if reader.seek(SeekFrom::Start(entry_end)).is_err() {
                break;
            }
            continue;
        }

        if reader.seek(SeekFrom::Start(entry_start + meta_size)).is_err() {
            break;
        }
        let kv_len = (entry_end - (entry_start + meta_size)) as usize;
        // Cap single entry buffer to 4 MB to avoid pathological allocations
        if kv_len > 4 * 1024 * 1024 {
            if reader.seek(SeekFrom::Start(entry_end)).is_err() {
                break;
            }
            continue;
        }
        entry_buf.resize(kv_len, 0);
        if reader.read_exact(&mut entry_buf).is_err() {
            break;
        }

        let mut kv_cursor = Cursor::new(entry_buf.as_slice());
        if let Ok(root) = read_bin_kv_map(&mut kv_cursor, string_table.as_deref(), 0) {
            let common = root
                .get("appinfo")
                .and_then(|v| match v {
                    BinKvValue::Map(m) => m.get("common"),
                    _ => None,
                })
                .and_then(|v| match v {
                    BinKvValue::Map(m) => Some(m),
                    _ => None,
                });

            if let Some(common_map) = common {
                let name = common_map.get("name").and_then(|v| match v {
                    BinKvValue::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
                    _ => None,
                });
                let app_type = common_map
                    .get("type")
                    .and_then(|v| match v {
                        BinKvValue::String(s) => Some(s.trim().to_lowercase()),
                        _ => None,
                    })
                    .unwrap_or_else(|| "game".to_string());

                let release_year = common_map
                    .get("original_release_date")
                    .or_else(|| common_map.get("steam_release_date"))
                    .and_then(|v| match v {
                        BinKvValue::Int32(ts) if *ts > 0 => {
                            DateTime::from_timestamp(*ts as i64, 0).map(|dt| dt.year())
                        }
                        BinKvValue::String(s) => s
                            .parse::<i64>()
                            .ok()
                            .and_then(|ts| DateTime::from_timestamp(ts, 0))
                            .map(|dt| dt.year()),
                        _ => None,
                    });

                if let Some(name) = name {
                    apps.insert(
                        appid,
                        LocalAppInfo {
                            appid,
                            name,
                            app_type,
                            release_year,
                        },
                    );
                }
            }
        }

        if reader.seek(SeekFrom::Start(entry_end)).is_err() {
            break;
        }
    }

    Ok(apps)
}

/// Parse binary `appcache/appinfo.vdf` from an in-memory slice.
pub fn parse_appinfo_vdf(
    data: &[u8],
    filter_appids: Option<&HashSet<u32>>,
) -> Result<HashMap<u32, LocalAppInfo>, String> {
    parse_appinfo_vdf_reader(Cursor::new(data), data.len() as u64, filter_appids)
}

/// Read owned AppIDs directly from local `appcache/packageinfo.vdf` via streaming BufReader.
pub fn load_owned_appids_from_packageinfo(steam_path: &Path) -> Result<Vec<u32>, String> {
    let pkg_path = steam_path.join("appcache/packageinfo.vdf");
    if !pkg_path.exists() {
        return Err(format!("packageinfo.vdf not found at {}", pkg_path.display()));
    }
    let file = File::open(&pkg_path)
        .map_err(|e| format!("Failed to open packageinfo.vdf: {}", e))?;
    let reader = BufReader::with_capacity(64 * 1024, file);
    let mut appids: Vec<u32> = parse_packageinfo_vdf_reader(reader)?.into_iter().collect();
    appids.sort_unstable();
    Ok(appids)
}

/// Read local Linux Steam `packageinfo.vdf` + `appinfo.vdf` via streaming BufReader (minimal RAM).
pub fn load_owned_games_from_local_vdf(steam_path: &Path) -> Result<Vec<SteamGame>, String> {
    let pkg_path = steam_path.join("appcache/packageinfo.vdf");
    let app_path = steam_path.join("appcache/appinfo.vdf");

    if !pkg_path.exists() {
        return Err(format!("packageinfo.vdf not found at {}", pkg_path.display()));
    }
    if !app_path.exists() {
        return Err(format!("appinfo.vdf not found at {}", app_path.display()));
    }

    let pkg_file = File::open(&pkg_path)
        .map_err(|e| format!("Failed to open packageinfo.vdf: {}", e))?;
    let owned_appids = parse_packageinfo_vdf_reader(BufReader::with_capacity(64 * 1024, pkg_file))?;

    let app_file = File::open(&app_path)
        .map_err(|e| format!("Failed to open appinfo.vdf: {}", e))?;
    let app_len = app_file
        .metadata()
        .map_err(|e| format!("Failed to stat appinfo.vdf: {}", e))?
        .len();
    let app_infos = parse_appinfo_vdf_reader(
        BufReader::with_capacity(64 * 1024, app_file),
        app_len,
        Some(&owned_appids),
    )?;

    let mut games: Vec<SteamGame> = app_infos
        .into_values()
        .filter(|info| info.app_type == "game")
        .map(|info| SteamGame {
            appid: info.appid,
            title: info.name,
            owned_on_steam: true,
            on_wishlist: false,
            playtime_minutes: 0,
            release_year: info.release_year,
            source: "local_vdf".to_string(),
        })
        .collect();

    games.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    Ok(games)
}

#[cfg(test)]
mod tests {
    use super::*;
    use byteorder::WriteBytesExt;

    #[test]
    fn test_parse_loginusers_vdf() {
        let sample = r#"
"users"
{
    "76561198012345678"
    {
        "AccountName"       "miguel_dev"
        "PersonaName"       "Miguel"
        "MostRecent"        "1"
    }
    "76561198099999999"
    {
        "AccountName"       "alt_acc"
        "PersonaName"       "AltPlayer"
        "MostRecent"        "0"
    }
}
"#;
        let accounts = parse_loginusers_vdf(sample);
        assert_eq!(accounts.len(), 2);
        assert_eq!(accounts[0].steam_id, "76561198012345678");
        assert_eq!(accounts[0].persona_name, "Miguel");
        assert!(accounts[0].most_recent);
    }

    fn write_cstr(buf: &mut Vec<u8>, s: &str) {
        buf.extend_from_slice(s.as_bytes());
        buf.push(0);
    }

    #[test]
    fn test_parse_binary_packageinfo_and_appinfo_v28() {
        // Build synthetic packageinfo.vdf (v28) with package 100 containing appid 367520 (Hollow Knight)
        let mut pkg = Vec::new();
        pkg.write_u32::<LittleEndian>(0x06565528).unwrap();
        pkg.write_u32::<LittleEndian>(1).unwrap();
        pkg.write_u32::<LittleEndian>(100).unwrap(); // pkg_id
        pkg.extend_from_slice(&[0u8; 20]); // sha1
        pkg.write_u32::<LittleEndian>(1).unwrap(); // change_number
        pkg.write_u64::<LittleEndian>(0).unwrap(); // pics_token
        // Binary KV: { "100": { "appids": { "0": 367520 } } }
        pkg.push(0x00);
        write_cstr(&mut pkg, "100");
        pkg.push(0x00);
        write_cstr(&mut pkg, "appids");
        pkg.push(0x02);
        write_cstr(&mut pkg, "0");
        pkg.write_i32::<LittleEndian>(367520).unwrap();
        pkg.push(0x08); // end appids
        pkg.push(0x08); // end 100
        pkg.push(0x08); // end root
        pkg.write_u32::<LittleEndian>(0xFFFF_FFFF).unwrap(); // EOF sentinel

        let appids = parse_packageinfo_vdf(&pkg).unwrap();
        assert!(appids.contains(&367520));

        // Build synthetic appinfo.vdf (v28) for appid 367520
        let mut kv = Vec::new();
        kv.push(0x00);
        write_cstr(&mut kv, "appinfo");
        kv.push(0x00);
        write_cstr(&mut kv, "common");
        kv.push(0x01);
        write_cstr(&mut kv, "name");
        write_cstr(&mut kv, "Hollow Knight");
        kv.push(0x01);
        write_cstr(&mut kv, "type");
        write_cstr(&mut kv, "Game");
        kv.push(0x02);
        write_cstr(&mut kv, "steam_release_date");
        kv.write_i32::<LittleEndian>(1487952000).unwrap(); // 2017-02-24
        kv.push(0x08); // end common
        kv.push(0x08); // end appinfo
        kv.push(0x08); // end root

        let mut app = Vec::new();
        app.write_u32::<LittleEndian>(0x07564428).unwrap();
        app.write_u32::<LittleEndian>(1).unwrap();
        app.write_u32::<LittleEndian>(367520).unwrap(); // appid
        app.write_u32::<LittleEndian>((60 + kv.len()) as u32).unwrap(); // size
        app.extend_from_slice(&[0u8; 60]); // entry metadata + bin hash
        app.extend_from_slice(&kv);
        app.write_u32::<LittleEndian>(0).unwrap(); // EOF sentinel

        let infos = parse_appinfo_vdf(&app, Some(&appids)).unwrap();
        let hk = infos.get(&367520).unwrap();
        assert_eq!(hk.name, "Hollow Knight");
        assert_eq!(hk.app_type, "game");
        assert_eq!(hk.release_year, Some(2017));
    }
}
