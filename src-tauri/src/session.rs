use crate::cache::now;
use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use std::path::Path;

const SERVICE: &str = "de.randomgamepicker.desktop";
const USER_API_KEY: &str = "steam-api-key";

const SESSION_FILE: &str = "session.json";

#[derive(Debug, Serialize, Deserialize)]
struct SessionFile {
    steamid64: String,
    saved_at: i64,
}

fn secret_error(err: impl std::fmt::Display) -> AppError {
    AppError::secret_store(err)
}

fn entry(user: &str) -> AppResult<keyring::Entry> {
    keyring::Entry::new(SERVICE, user).map_err(secret_error)
}

pub fn save_api_key(value: &str) -> AppResult<()> {
    entry(USER_API_KEY)?
        .set_password(value)
        .map_err(secret_error)
}

pub fn load_api_key() -> Option<String> {
    entry(USER_API_KEY)
        .ok()?
        .get_password()
        .ok()
        .filter(|s| !s.is_empty())
}

pub fn load_session(dir: &Path) -> Option<String> {
    let raw = std::fs::read_to_string(dir.join(SESSION_FILE)).ok()?;
    let parsed: SessionFile = serde_json::from_str(&raw).ok()?;
    if parsed.steamid64.len() == 17 && parsed.steamid64.starts_with("7656") {
        Some(parsed.steamid64)
    } else {
        None
    }
}

pub fn save_session(dir: &Path, steamid64: &str) -> AppResult<()> {
    let file = SessionFile {
        steamid64: steamid64.to_string(),
        saved_at: now(),
    };
    let raw = serde_json::to_string_pretty(&file)?;
    std::fs::write(dir.join(SESSION_FILE), raw)?;
    Ok(())
}

pub fn clear_session(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(SESSION_FILE));
}

pub fn validate_steamid(steamid: &str) -> AppResult<String> {
    let trimmed = steamid.trim();
    if trimmed.len() != 17 || !trimmed.chars().all(|c| c.is_ascii_digit()) {
        return Err(AppError::invalid_steamid());
    }
    let id: u64 = trimmed.parse().map_err(|_| AppError::invalid_steamid())?;
    if id < 76_561_197_960_265_728 {
        return Err(AppError::invalid_steamid());
    }
    Ok(trimmed.to_string())
}
