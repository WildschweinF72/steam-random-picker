use crate::cache::Cache;
use crate::error::{AppError, AppResult};
use crate::models::ComparisonResult;
use crate::session;
use crate::steam::api::SteamApi;
use crate::steam::store::StoreClient;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};

struct ComparisonSnapshots {
    generation: u64,
    entries: HashMap<String, Arc<ComparisonResult>>,
}

impl ComparisonSnapshots {
    fn cache(&mut self, group_key: &str, result: ComparisonResult, generation: u64) -> bool {
        if self.generation != generation {
            return false;
        }
        self.entries.insert(group_key.to_string(), Arc::new(result));
        true
    }

    fn clear(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.entries.clear();
    }
}

pub struct AppState {
    pub dir: PathBuf,
    pub cache: Cache,
    pub http: reqwest::Client,
    api_key: RwLock<Option<String>>,
    session: RwLock<Option<String>>,
    pub login_cancel: Arc<AtomicBool>,
    pub login_active: AtomicBool,
    pub family_import_active: AtomicBool,
    pub family_startup_refresh_started: AtomicBool,
    comparisons: RwLock<ComparisonSnapshots>,
    pub last_pick: RwLock<HashMap<String, u32>>,
}

impl AppState {
    pub fn new(dir: PathBuf) -> AppResult<Self> {
        std::fs::create_dir_all(&dir)?;
        let http = reqwest::Client::builder()
            .user_agent("SteamRandomPicker/1.0 (+https://store.steampowered.com)")
            .timeout(std::time::Duration::from_secs(30))
            .connect_timeout(std::time::Duration::from_secs(15))
            .build()
            .map_err(AppError::internal)?;

        Ok(Self {
            cache: Cache::new(dir.clone())?,
            dir: dir.clone(),
            http,
            api_key: RwLock::new(session::load_api_key()),
            session: RwLock::new(session::load_session(&dir)),
            login_cancel: Arc::new(AtomicBool::new(false)),
            login_active: AtomicBool::new(false),
            family_import_active: AtomicBool::new(false),
            family_startup_refresh_started: AtomicBool::new(false),
            comparisons: RwLock::new(ComparisonSnapshots {
                generation: 0,
                entries: HashMap::new(),
            }),
            last_pick: RwLock::new(HashMap::new()),
        })
    }

    pub fn api_key(&self) -> Option<String> {
        self.read(&self.api_key)
    }

    pub fn steamid(&self) -> Option<String> {
        self.read(&self.session)
    }

    fn read(&self, lock: &RwLock<Option<String>>) -> Option<String> {
        match lock.read() {
            Ok(guard) => guard.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }

    fn write(&self, lock: &RwLock<Option<String>>, value: Option<String>) {
        match lock.write() {
            Ok(mut guard) => *guard = value,
            Err(poisoned) => *poisoned.into_inner() = value,
        }
    }

    pub fn set_api_key(&self, value: Option<String>) {
        self.write(&self.api_key, value);
    }

    pub fn set_session(&self, value: Option<String>) {
        self.write(&self.session, value);
    }

    pub fn api(&self) -> AppResult<SteamApi> {
        let key = self.api_key().ok_or_else(AppError::no_api_key)?;
        Ok(SteamApi {
            client: self.http.clone(),
            key,
        })
    }

    pub fn store(&self) -> StoreClient {
        StoreClient::new(self.http.clone())
    }

    pub fn require_steamid(&self) -> AppResult<String> {
        self.steamid().ok_or_else(AppError::no_session)
    }

    pub fn comparison_generation(&self) -> u64 {
        self.comparisons
            .read()
            .map(|guard| guard.generation)
            .unwrap_or(0)
    }

    pub fn cache_comparison(
        &self,
        group_key: &str,
        result: ComparisonResult,
        generation: u64,
    ) -> bool {
        let Ok(mut guard) = self.comparisons.write() else {
            return false;
        };
        guard.cache(group_key, result, generation)
    }

    pub fn comparison(&self, group_key: &str) -> Option<Arc<ComparisonResult>> {
        self.comparisons
            .read()
            .ok()?
            .entries
            .get(group_key)
            .cloned()
    }

    pub fn clear_comparisons(&self) {
        if let Ok(mut guard) = self.comparisons.write() {
            guard.clear();
        }
    }

    pub fn set_last_pick(&self, group_key: &str, appid: u32) {
        if let Ok(mut guard) = self.last_pick.write() {
            guard.insert(group_key.to_string(), appid);
        }
    }

    pub fn last_pick(&self, group_key: &str) -> Option<u32> {
        self.last_pick.read().ok()?.get(group_key).copied()
    }

    pub fn cancel_login(&self) {
        self.login_cancel.store(true, Ordering::SeqCst);
    }

    pub fn reset_login_cancel(&self) {
        self.login_cancel.store(false, Ordering::SeqCst);
    }
}

#[cfg(test)]
impl AppState {
    pub fn for_test(dir: PathBuf) -> Self {
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .expect("test HTTP client");
        Self {
            cache: Cache::new(dir.clone()).expect("test cache"),
            dir,
            http,
            api_key: RwLock::new(None),
            session: RwLock::new(None),
            login_cancel: Arc::new(AtomicBool::new(false)),
            login_active: AtomicBool::new(false),
            family_import_active: AtomicBool::new(false),
            family_startup_refresh_started: AtomicBool::new(false),
            comparisons: RwLock::new(ComparisonSnapshots {
                generation: 0,
                entries: HashMap::new(),
            }),
            last_pick: RwLock::new(HashMap::new()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result() -> ComparisonResult {
        ComparisonResult {
            friends: Vec::new(),
            games: Vec::new(),
            stats: Default::default(),
            warnings: Vec::new(),
            built_at: 0,
        }
    }

    #[test]
    fn a_refresh_generation_rejects_an_in_flight_comparison() {
        let mut snapshots = ComparisonSnapshots {
            generation: 0,
            entries: HashMap::new(),
        };
        assert!(snapshots.cache("group", result(), 0));

        snapshots.clear();
        assert_eq!(snapshots.generation, 1);
        assert!(!snapshots.cache("group", result(), 0));
        assert!(snapshots.entries.is_empty());
        assert!(snapshots.cache("group", result(), 1));
    }
}
