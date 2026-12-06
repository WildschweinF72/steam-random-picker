use crate::error::{AppError, AppResult};
use crate::models::*;
use crate::service;
use crate::session;
use crate::state::AppState;
use crate::steam::openid;
use std::sync::atomic::Ordering;
use tauri::State;

#[tauri::command]
pub fn bootstrap(state: State<'_, AppState>) -> AppResult<Bootstrap> {
    Ok(service::bootstrap(&state))
}

#[tauri::command]
pub async fn save_api_key(state: State<'_, AppState>, key: String) -> AppResult<Bootstrap> {
    let key = key.trim().to_string();
    if key.len() < 20 || key.contains(char::is_whitespace) {
        return Err(
            AppError::invalid_key().hint("The key is 32 characters long and contains no spaces.")
        );
    }
    service::validate_api_key(&state, &key).await?;
    session::save_api_key(&key)?;
    state.set_api_key(Some(key));
    Ok(service::bootstrap(&state))
}

#[tauri::command]
pub async fn steam_login(state: State<'_, AppState>) -> AppResult<String> {
    if state
        .login_active
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err(
            AppError::new("loginRunning", "A Steam sign-in is already in progress.")
                .hint("Close the browser window or cancel the sign-in."),
        );
    }
    state.reset_login_cancel();
    let result = openid::login(state.login_cancel.clone()).await;
    state.login_active.store(false, Ordering::SeqCst);

    let steamid = result?;
    session::save_session(&state.dir, &steamid)?;
    state.set_session(Some(steamid.clone()));
    state.clear_comparisons();
    Ok(steamid)
}

#[tauri::command]
pub fn cancel_login(state: State<'_, AppState>) -> AppResult<()> {
    state.cancel_login();
    Ok(())
}

#[tauri::command]
pub async fn logout(state: State<'_, AppState>) -> AppResult<()> {
    service::logout(&state);
    Ok(())
}

#[tauri::command]
pub async fn me(state: State<'_, AppState>) -> AppResult<SteamProfile> {
    service::me(&state).await
}

#[tauri::command]
pub async fn my_library_count(state: State<'_, AppState>) -> AppResult<i64> {
    service::my_library_count(&state).await
}

#[tauri::command]
pub async fn friends(state: State<'_, AppState>) -> AppResult<Vec<Friend>> {
    service::friends(&state).await
}

#[tauri::command]
pub async fn compare(
    state: State<'_, AppState>,
    friend_steamids: Vec<String>,
    filters: PickFilters,
) -> AppResult<ComparisonResult> {
    let generation = state.comparison_generation();
    let mut result = service::comparison(&state, &friend_steamids).await?;
    let key = service::group_key(
        result
            .friends
            .iter()
            .map(|friend| friend.profile.steamid.as_str()),
    );
    if !state.cache_comparison(&key, result.clone(), generation) {
        return Err(AppError::new(
            "staleComparison",
            "The Steam Family data changed while the comparison was loading.",
        )
        .hint("Compare again; the refreshed family data will be used."));
    }
    result.games.retain(|game| game.matches(&filters));
    result.stats.shown_total = result.games.len() as i64;
    Ok(result)
}

#[tauri::command]
pub async fn random_pick(
    state: State<'_, AppState>,
    friend_steamids: Vec<String>,
    filters: PickFilters,
    excluded_appids: Vec<u32>,
) -> AppResult<PickedGame> {
    service::pick(&state, &friend_steamids, filters, &excluded_appids)
}

#[tauri::command]
pub async fn game_detail(state: State<'_, AppState>, appid: u32) -> AppResult<GameDetail> {
    service::detail(&state, appid).await
}

#[tauri::command]
pub async fn launch_game(appid: u32) -> AppResult<()> {
    opener::open(format!("steam://run/{appid}")).map_err(|err| {
        AppError::new("launchFailed", format!("Steam could not be opened: {err}"))
            .hint("Make sure the Steam client is installed and running.")
    })
}

#[tauri::command]
pub async fn open_shop(appid: u32) -> AppResult<()> {
    opener::open(format!("https://store.steampowered.com/app/{appid}/")).map_err(|err| {
        AppError::new(
            "openFailed",
            format!("The browser could not be opened: {err}"),
        )
    })
}

#[tauri::command]
pub async fn open_external(url: String) -> AppResult<()> {
    let parsed = reqwest::Url::parse(&url)?;
    let host = parsed.host_str().unwrap_or_default();
    let allowed = matches!(
        host,
        "steamcommunity.com" | "store.steampowered.com" | "help.steampowered.com"
    );
    if parsed.scheme() != "https" || !allowed {
        return Err(AppError::new(
            "blockedUrl",
            "This address is not allowed to be opened.",
        ));
    }
    opener::open(parsed.as_str()).map_err(|err| {
        AppError::new(
            "openFailed",
            format!("The browser could not be opened: {err}"),
        )
    })
}

#[tauri::command]
pub async fn import_family(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> AppResult<FamilyInfo> {
    if state
        .family_import_active
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err(AppError::new(
            "familyImportRunning",
            "A family refresh is already running.",
        )
        .hint(
            "Wait for the automatic startup refresh to finish, or finish the open Steam window.",
        ));
    }
    let result = service::import_family(&app, &state).await;
    state.family_import_active.store(false, Ordering::SeqCst);
    result
}

#[tauri::command]
pub async fn refresh_family_on_startup(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Option<FamilyInfo>> {
    if state
        .family_startup_refresh_started
        .swap(true, Ordering::SeqCst)
    {
        return Ok(None);
    }
    if state.steamid().is_none() {
        return Ok(None);
    }
    if state
        .family_import_active
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Ok(None);
    }

    let result = service::refresh_family_on_startup(&app, &state).await;
    state.family_import_active.store(false, Ordering::SeqCst);

    match result {
        Ok(info) => Ok(Some(info)),
        Err(err) => {
            eprintln!("Steam family startup refresh failed: {err}");
            Err(err)
        }
    }
}

#[tauri::command]
pub fn clear_family_library(state: State<'_, AppState>) -> AppResult<()> {
    if state
        .family_import_active
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err(
            AppError::new("familyImportRunning", "A family refresh is still running.")
                .hint("Wait for it to finish, then remove the library."),
        );
    }
    if let Some(me) = state.steamid() {
        let _ = std::fs::remove_file(state.dir.join(format!("family_{me}.json")));
    }
    state
        .family_startup_refresh_started
        .store(true, Ordering::SeqCst);
    state.clear_comparisons();
    state.family_import_active.store(false, Ordering::SeqCst);
    Ok(())
}

#[tauri::command]
pub async fn clear_cache(state: State<'_, AppState>) -> AppResult<()> {
    state.cache.clear_network()?;
    state.clear_comparisons();
    Ok(())
}
