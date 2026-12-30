//! OS keyring-backed secret storage for GOG OAuth sessions and Steam Web API keys.
//!
//! Uses Secret Service (Linux), Credential Manager (Windows), and Keychain (macOS).
//! Under `cfg(test)`, uses a process-local in-memory store so unit tests never touch
//! the host user's real keyring and run cleanly in headless CI.

pub const KEY_GOG_OAUTH: &str = "gog_oauth_session";
pub const KEY_STEAM_API_KEY: &str = "steam_api_key";

#[cfg(not(test))]
const SERVICE_NAME: &str = "com.miguel.keepfree";

pub fn load_secret(account: &str) -> Result<Option<String>, String> {
    store::load(account)
}

pub fn save_secret(account: &str, secret: &str) -> Result<(), String> {
    store::save(account, secret)
}

pub fn delete_secret(account: &str) -> Result<(), String> {
    store::delete(account)
}

#[cfg(not(test))]
mod store {
    use super::SERVICE_NAME;

    pub fn load(account: &str) -> Result<Option<String>, String> {
        let entry = keyring::Entry::new(SERVICE_NAME, account).map_err(|e| e.to_string())?;
        match entry.get_password() {
            Ok(val) => Ok(Some(val)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    pub fn save(account: &str, secret: &str) -> Result<(), String> {
        let entry = keyring::Entry::new(SERVICE_NAME, account).map_err(|e| e.to_string())?;
        entry.set_password(secret).map_err(|e| e.to_string())
    }

    pub fn delete(account: &str) -> Result<(), String> {
        let entry = keyring::Entry::new(SERVICE_NAME, account).map_err(|e| e.to_string())?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }
}

#[cfg(test)]
mod store {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};

    fn map() -> &'static Mutex<HashMap<String, String>> {
        static MAP: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
        MAP.get_or_init(|| Mutex::new(HashMap::new()))
    }

    pub fn load(account: &str) -> Result<Option<String>, String> {
        let guard = map().lock().map_err(|e| e.to_string())?;
        Ok(guard.get(account).cloned())
    }

    pub fn save(account: &str, secret: &str) -> Result<(), String> {
        let mut guard = map().lock().map_err(|e| e.to_string())?;
        guard.insert(account.to_string(), secret.to_string());
        Ok(())
    }

    pub fn delete(account: &str) -> Result<(), String> {
        let mut guard = map().lock().map_err(|e| e.to_string())?;
        guard.remove(account);
        Ok(())
    }
}
