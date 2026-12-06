use crate::error::{AppError, AppResult};
use crate::models::StoreItem;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::RwLock;
use std::time::{SystemTime, UNIX_EPOCH};

const APP_INFO_TTL: i64 = 14 * 24 * 3600;
const APP_INFO_MISS_TTL: i64 = 24 * 3600;

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct AppInfoEntry {
    fetched_at: i64,
    item: Option<StoreItem>,
}

#[derive(Debug, Serialize, Deserialize)]
struct AppInfoFile {
    version: u32,
    entries: HashMap<u32, AppInfoEntry>,
}

pub struct Cache {
    dir: PathBuf,
    app_info: RwLock<HashMap<u32, AppInfoEntry>>,
    write_lock: std::sync::Mutex<()>,
}

impl Cache {
    pub fn new(dir: PathBuf) -> AppResult<Self> {
        fs::create_dir_all(&dir)?;
        let cache = Self {
            dir,
            app_info: RwLock::new(HashMap::new()),
            write_lock: std::sync::Mutex::new(()),
        };
        cache.load_app_info();
        Ok(cache)
    }

    fn load_app_info(&self) {
        let path = self.dir.join("appinfo.json");
        let Ok(raw) = fs::read_to_string(&path) else {
            return;
        };
        let Ok(file) = serde_json::from_str::<AppInfoFile>(&raw) else {
            return;
        };
        let mut guard = match self.app_info.write() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        *guard = file.entries;
    }

    fn persist_app_info(&self) {
        let entries = match self.app_info.read() {
            Ok(g) => g.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        };
        let file = AppInfoFile {
            version: 1,
            entries,
        };
        let _ = self.write_json("appinfo.json", &file);
    }

    pub fn get_item(&self, appid: u32) -> Option<StoreItem> {
        self.get_entry_state(appid)?;
        let guard = match self.app_info.read() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.get(&appid).and_then(|entry| entry.item.clone())
    }

    pub fn has_entry(&self, appid: u32) -> bool {
        self.get_entry_state(appid).is_some()
    }

    fn get_entry_state(&self, appid: u32) -> Option<()> {
        let guard = match self.app_info.read() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        let entry = guard.get(&appid)?;
        let ttl = if entry.item.is_some() {
            APP_INFO_TTL
        } else {
            APP_INFO_MISS_TTL
        };
        (now() - entry.fetched_at <= ttl).then_some(())
    }

    pub fn put_items(&self, items: Vec<(u32, Option<StoreItem>)>) {
        if items.is_empty() {
            return;
        }
        {
            let mut guard = match self.app_info.write() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            let stamp = now();
            for (appid, item) in items {
                guard.insert(
                    appid,
                    AppInfoEntry {
                        fetched_at: stamp,
                        item,
                    },
                );
            }
        }
        self.persist_app_info();
    }

    pub fn read_json<T: DeserializeOwned>(&self, name: &str) -> Option<T> {
        let raw = fs::read_to_string(self.dir.join(name)).ok()?;
        serde_json::from_str(&raw).ok()
    }

    pub fn write_json<T: Serialize>(&self, name: &str, value: &T) -> AppResult<()> {
        let _guard = self
            .write_lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let path = self.dir.join(name);
        let tmp = self.dir.join(format!("{name}.tmp"));
        let data = serde_json::to_string(value)?;
        fs::write(&tmp, data)?;
        fs::rename(&tmp, &path).map_err(AppError::internal)?;
        Ok(())
    }

    pub fn clear_network(&self) -> AppResult<()> {
        {
            let mut guard = match self.app_info.write() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            guard.clear();
        }
        if let Ok(entries) = fs::read_dir(&self.dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                let removable = name.starts_with("appinfo")
                    || name.starts_with("library_")
                    || name.starts_with("friends_")
                    || name.starts_with("profile_")
                    || name.starts_with("detail_");
                if removable {
                    let _ = fs::remove_file(entry.path());
                }
            }
        }
        Ok(())
    }
}
