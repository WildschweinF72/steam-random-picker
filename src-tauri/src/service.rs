use crate::cache::now;
use crate::error::{AppError, AppResult};
use crate::models::*;
use crate::session;
use crate::state::AppState;
use crate::steam::api::SteamApi;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, HashSet};

const PROFILE_TTL: i64 = 120;
const FRIENDS_TTL: i64 = 300;
const LIBRARY_TTL: i64 = 1800;
const DETAIL_TTL: i64 = 7 * 24 * 3600;
const MAX_GROUP_SIZE: usize = 10;

const VALIDATION_STEAMID: &str = "76561197960287930";

const CAT_MULTIPLAYER: i32 = 1;
const CAT_COOP: i32 = 9;
const CAT_MMO: i32 = 20;
const CAT_SHARED_SPLIT: i32 = 24;
const CAT_CROSS_PLATFORM: i32 = 27;
const CAT_ONLINE_PVP: i32 = 36;
const CAT_SPLIT_PVP: i32 = 37;
const CAT_ONLINE_COOP: i32 = 38;
const CAT_SPLIT_COOP: i32 = 39;
const CAT_REMOTE_PLAY_TOGETHER: i32 = 44;
const CAT_LAN_PVP: i32 = 47;
const CAT_LAN_COOP: i32 = 48;
const CAT_PVP: i32 = 49;

const ONLINE_IDS: &[i32] = &[
    CAT_MULTIPLAYER,
    CAT_MMO,
    CAT_CROSS_PLATFORM,
    CAT_ONLINE_PVP,
    CAT_ONLINE_COOP,
    CAT_LAN_PVP,
    CAT_LAN_COOP,
    CAT_PVP,
];
const COOP_IDS: &[i32] = &[CAT_COOP, CAT_ONLINE_COOP, CAT_SPLIT_COOP, CAT_LAN_COOP];
const LOCAL_IDS: &[i32] = &[CAT_SHARED_SPLIT, CAT_SPLIT_PVP, CAT_SPLIT_COOP];

fn multiplayer_from(item: Option<&StoreItem>) -> Multiplayer {
    let Some(item) = item else {
        return Multiplayer::default();
    };
    if item.player_categories.is_empty() && item.feature_categories.is_empty() {
        return Multiplayer::default();
    }
    let all: HashSet<i32> = item
        .player_categories
        .iter()
        .chain(item.feature_categories.iter())
        .copied()
        .collect();
    let has = |ids: &[i32]| ids.iter().any(|id| all.contains(id));

    let online = has(ONLINE_IDS);
    let local = has(LOCAL_IDS);
    let remote_play = all.contains(&CAT_REMOTE_PLAY_TOGETHER);
    let co_op = has(COOP_IDS);
    let shared = online || local || remote_play;

    let mut labels = Vec::new();
    for (id, label) in [
        (CAT_MULTIPLAYER, "Multiplayer"),
        (CAT_ONLINE_COOP, "Online co-op"),
        (CAT_ONLINE_PVP, "Online PvP"),
        (CAT_SPLIT_COOP, "Local co-op"),
        (CAT_SHARED_SPLIT, "Shared/split screen"),
        (CAT_LAN_COOP, "LAN co-op"),
        (CAT_LAN_PVP, "LAN PvP"),
        (CAT_REMOTE_PLAY_TOGETHER, "Remote Play Together"),
        (CAT_CROSS_PLATFORM, "Cross-platform"),
        (CAT_MMO, "MMO"),
    ] {
        if all.contains(&id) {
            labels.push(label.to_string());
        }
    }

    Multiplayer {
        shared: Some(shared),
        co_op,
        online,
        local,
        remote_play,
        labels,
    }
}

#[derive(Serialize, Deserialize)]
struct CachedOwned {
    fetched_at: i64,
    data: OwnedGames,
}

#[derive(Serialize, Deserialize)]
struct CachedFriends {
    fetched_at: i64,
    data: Option<Vec<(String, i64)>>,
}

#[derive(Serialize, Deserialize)]
struct CachedProfile {
    fetched_at: i64,
    data: SteamProfile,
}

#[derive(Serialize, Deserialize)]
struct CachedFamily {
    fetched_at: i64,
    data: FamilyLibrary,
}

#[derive(Serialize, Deserialize)]
struct CachedDetail {
    fetched_at: i64,
    data: GameDetail,
}

pub async fn profile_cached(state: &AppState, steamid: &str) -> AppResult<Option<SteamProfile>> {
    let file = format!("profile_{steamid}.json");
    if let Some(cached) = state.cache.read_json::<CachedProfile>(&file) {
        if now() - cached.fetched_at <= PROFILE_TTL {
            return Ok(Some(cached.data));
        }
    }
    let api = state.api()?;
    let profile = api.profile(steamid).await?;
    if let Some(profile) = profile.as_ref() {
        let _ = state.cache.write_json(
            &file,
            &CachedProfile {
                fetched_at: now(),
                data: profile.clone(),
            },
        );
    }
    Ok(profile)
}

pub async fn me(state: &AppState) -> AppResult<SteamProfile> {
    let steamid = state.require_steamid()?;
    let profile = profile_cached(state, &steamid).await?;
    Ok(profile.unwrap_or_else(|| placeholder_profile(&steamid)))
}

fn placeholder_profile(steamid: &str) -> SteamProfile {
    SteamProfile {
        steamid: steamid.to_string(),
        persona_name: format!("SteamID {steamid}"),
        avatar: String::new(),
        avatar_medium: String::new(),
        avatar_full: String::new(),
        profile_url: format!("https://steamcommunity.com/profiles/{steamid}"),
        persona_state: 0,
        persona_state_label: "Offline".to_string(),
        current_game: None,
        last_logoff: None,
        created: None,
        country_code: None,
        real_name: None,
        visibility: None,
    }
}

pub async fn my_library_count(state: &AppState) -> AppResult<i64> {
    let api = state.api()?;
    let me = state.require_steamid()?;
    let library = owned_games_cached(state, &api, &me).await?;
    if !library.visible {
        return Err(AppError::own_library_private());
    }
    Ok(library.game_count)
}

pub async fn friends(state: &AppState) -> AppResult<Vec<Friend>> {
    let api = state.api()?;
    let me = state.require_steamid()?;
    let file = format!("friends_{me}.json");

    let mut list: Option<Vec<(String, i64)>> = None;
    if let Some(cached) = state.cache.read_json::<CachedFriends>(&file) {
        if now() - cached.fetched_at <= FRIENDS_TTL {
            list = Some(cached.data.unwrap_or_default());
        }
    }
    if list.is_none() {
        let fetched = api.friend_ids(&me).await?;
        let _ = state.cache.write_json(
            &file,
            &CachedFriends {
                fetched_at: now(),
                data: fetched.clone(),
            },
        );
        if fetched.is_none() {
            return Err(AppError::private_profile());
        }
        list = Some(fetched.unwrap_or_default());
    }

    let entries = list.unwrap_or_default();
    if entries.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<String> = entries.iter().map(|(id, _)| id.clone()).collect();
    let profiles = api.player_summaries(&ids).await?;
    let since: HashMap<String, i64> = entries.into_iter().collect();
    let mut friends: Vec<Friend> = profiles
        .into_iter()
        .map(|profile| {
            let friend_since = since.get(&profile.steamid).copied().unwrap_or(0);
            Friend {
                profile,
                friend_since,
            }
        })
        .collect();
    friends.sort_by(|a, b| {
        let a_online = a.profile.persona_state > 0;
        let b_online = b.profile.persona_state > 0;
        b_online.cmp(&a_online).then_with(|| {
            a.profile
                .persona_name
                .to_lowercase()
                .cmp(&b.profile.persona_name.to_lowercase())
        })
    });
    Ok(friends)
}

async fn owned_games_cached(
    state: &AppState,
    api: &SteamApi,
    steamid: &str,
) -> AppResult<OwnedGames> {
    let file = format!("library_{steamid}.json");
    if let Some(cached) = state.cache.read_json::<CachedOwned>(&file) {
        if now() - cached.fetched_at <= LIBRARY_TTL {
            return Ok(cached.data);
        }
    }
    let data = api.owned_games(steamid).await?;
    let _ = state.cache.write_json(
        &file,
        &CachedOwned {
            fetched_at: now(),
            data: data.clone(),
        },
    );
    Ok(data)
}

fn family_library(state: &AppState, me: &str) -> Option<FamilyLibrary> {
    state
        .cache
        .read_json::<CachedFamily>(&format!("family_{me}.json"))
        .map(|cached| cached.data)
}

pub fn group_key<'a>(ids: impl IntoIterator<Item = &'a str>) -> String {
    let mut ids: Vec<&str> = ids.into_iter().collect();
    ids.sort_unstable();
    ids.dedup();
    ids.join(",")
}

fn validated_friend_ids(me: &str, requested: &[String]) -> AppResult<Vec<String>> {
    if requested.is_empty() {
        return Err(
            AppError::new("noFriends", "Select at least one friend for the group.")
                .hint("Pick one or more friends from your Steam friends list."),
        );
    }
    if requested.len() > MAX_GROUP_SIZE {
        return Err(AppError::new(
            "groupTooLarge",
            format!("Select at most {MAX_GROUP_SIZE} friends for one group."),
        )
        .hint("Split a larger party into smaller groups and compare again."));
    }

    let mut seen = HashSet::new();
    let mut ids = Vec::with_capacity(requested.len());
    for raw in requested {
        let id = session::validate_steamid(raw)?;
        if id == me {
            return Err(
                AppError::new("selfCompare", "You cannot compare with yourself.")
                    .hint("Pick friends from your friends list."),
            );
        }
        if !seen.insert(id.clone()) {
            return Err(
                AppError::new("duplicateFriend", "A friend is selected more than once.")
                    .hint("Remove the duplicate selection and try again."),
            );
        }
        ids.push(id);
    }
    Ok(ids)
}

fn group_license_risk(
    all_own: bool,
    is_free: bool,
    in_family: bool,
    family_players: usize,
    family_copies: usize,
) -> bool {
    !all_own && !is_free && in_family && family_copies < family_players
}

fn hidden_from_comparison(family_license_risk: bool, multiplayer: &Multiplayer) -> bool {
    family_license_risk || multiplayer.shared.is_none()
}

fn access_for(owned: bool, family_accessible: bool, is_free: bool) -> Option<Access> {
    if owned {
        Some(Access::Owned)
    } else if family_accessible {
        Some(Access::Family)
    } else if is_free {
        Some(Access::Free)
    } else {
        None
    }
}

fn library_for_group(
    friend_id: &str,
    library: OwnedGames,
    in_family: bool,
) -> AppResult<Option<OwnedGames>> {
    if library.visible {
        return Ok(Some(library));
    }
    if !in_family {
        return Err(AppError::friend_library_private_for(friend_id));
    }
    Ok(None)
}

fn outside_owner_count(
    me_in_family: bool,
    my_access: Access,
    friend_accesses: &[FriendAccess],
    friend_in_family: &[bool],
) -> usize {
    usize::from(my_access == Access::Owned && !me_in_family)
        + friend_accesses
            .iter()
            .zip(friend_in_family.iter())
            .filter(|(friend, in_family)| friend.access == Access::Owned && !**in_family)
            .count()
}

fn family_member_separate_copies(
    me: &str,
    me_in_family: bool,
    my_access: Access,
    friend_accesses: &[FriendAccess],
    friend_in_family: &[bool],
    family_owners: &[String],
) -> usize {
    let owned_outside = |steamid: &str, access: Access, in_family: bool| {
        in_family && access == Access::Owned && !family_owners.iter().any(|owner| owner == steamid)
    };
    usize::from(owned_outside(me, my_access, me_in_family))
        + friend_accesses
            .iter()
            .zip(friend_in_family.iter())
            .filter(|(friend, in_family)| {
                owned_outside(&friend.steamid, friend.access, **in_family)
            })
            .count()
}

pub async fn comparison(
    state: &AppState,
    friend_steamids: &[String],
) -> AppResult<ComparisonResult> {
    let api = state.api()?;
    let me = state.require_steamid()?;
    let friend_ids = validated_friend_ids(&me, friend_steamids)?;

    let my_library = owned_games_cached(state, &api, &me).await?;
    if !my_library.visible {
        return Err(AppError::own_library_private());
    }

    let mut warnings: Vec<String> = Vec::new();
    let family = family_library(state, &me);
    if family.is_none() {
        warnings.push(
            "Family-shared games are not included. Import the Steam Family library in Settings."
                .to_string(),
        );
    }

    let family_apps = family.as_ref().map(|f| &f.apps);
    let me_in_family = family
        .as_ref()
        .is_some_and(|f| f.members.iter().any(|member| member == &me));
    let friend_in_family: Vec<bool> = friend_ids
        .iter()
        .map(|id| {
            family
                .as_ref()
                .is_some_and(|f| f.members.iter().any(|member| member == id))
        })
        .collect();
    let family_players =
        usize::from(me_in_family) + friend_in_family.iter().filter(|member| **member).count();

    let mut friend_libraries = Vec::with_capacity(friend_ids.len());
    let mut private_family_friends = 0usize;
    for (index, friend_id) in friend_ids.iter().enumerate() {
        let library = owned_games_cached(state, &api, friend_id).await?;
        match library_for_group(friend_id, library, friend_in_family[index])? {
            Some(library) => friend_libraries.push(library),
            None => {
                private_family_friends += 1;
                friend_libraries.push(OwnedGames {
                    steamid: friend_id.clone(),
                    visible: true,
                    game_count: 0,
                    games: Vec::new(),
                });
            }
        }
    }
    if private_family_friends > 0 {
        warnings.push(format!(
            "{private_family_friends} selected family member(s) have private game details; only games from the imported Steam Family can be compared for them."
        ));
    }

    let my_owned_names: HashMap<u32, String> = my_library
        .games
        .iter()
        .map(|g| (g.appid, g.name.clone()))
        .collect();

    let mut friend_owned: Vec<HashSet<u32>> = friend_libraries
        .iter()
        .map(|library| library.games.iter().map(|g| g.appid).collect())
        .collect();
    if let Some(apps) = family_apps {
        for (index, friend_id) in friend_ids.iter().enumerate() {
            for app in apps.values() {
                if app.owners.iter().any(|owner| owner == friend_id) {
                    friend_owned[index].insert(app.appid);
                }
            }
        }
    }

    let mut names: HashMap<u32, String> = HashMap::new();
    for library in &friend_libraries {
        for game in &library.games {
            names.insert(game.appid, game.name.clone());
        }
    }
    if let Some(apps) = family_apps {
        for (appid, app) in apps.iter() {
            names.entry(*appid).or_insert_with(|| app.name.clone());
        }
    }
    names.extend(my_owned_names.iter().map(|(k, v)| (*k, v.clone())));

    let mut candidates: BTreeSet<u32> = my_owned_names.keys().copied().collect();
    for library in &friend_libraries {
        candidates.extend(library.games.iter().map(|g| g.appid));
    }
    if let Some(apps) = family_apps {
        candidates.extend(apps.keys().copied());
    }

    let missing: Vec<u32> = candidates
        .iter()
        .copied()
        .filter(|appid| !state.cache.has_entry(*appid))
        .collect();
    if !missing.is_empty() {
        let store = state.store();
        match store.fetch(&missing).await {
            Ok(items) => state.cache.put_items(items),
            Err(err) => warnings.push(format!(
                "Game details could not be loaded completely: {}",
                err.message
            )),
        }
    }

    let mut store_failures = 0usize;
    let mut games: Vec<SharedGame> = Vec::new();
    let mut stats = ComparisonStats {
        my_owned_games: my_library.game_count,
        family_apps: family_apps.map(|apps| apps.len() as i64).unwrap_or(0),
        ..Default::default()
    };

    for appid in candidates {
        let item = state.cache.get_item(appid);
        if let Some(kind) = item.as_ref().and_then(|i| i.kind) {
            if kind != 0 {
                continue;
            }
        }
        if item.is_none() {
            store_failures += 1;
        }

        let is_free = item.as_ref().map(|i| i.is_free).unwrap_or(false);
        let in_family = family_apps.is_some_and(|apps| apps.contains_key(&appid));
        let my_access = access_for(
            my_owned_names.contains_key(&appid),
            in_family && me_in_family,
            is_free,
        );
        let Some(my_access) = my_access else {
            continue;
        };

        let mut friend_accesses = Vec::with_capacity(friend_ids.len());
        let mut all_have_access = true;
        for index in 0..friend_ids.len() {
            let family_accessible = in_family && friend_in_family[index];
            match access_for(
                friend_owned[index].contains(&appid),
                family_accessible,
                is_free,
            ) {
                Some(access) => friend_accesses.push(FriendAccess {
                    steamid: friend_ids[index].clone(),
                    access,
                }),
                None => {
                    all_have_access = false;
                    break;
                }
            }
        }
        if !all_have_access {
            continue;
        }

        let all_own = my_access == Access::Owned
            && friend_accesses
                .iter()
                .all(|friend| friend.access == Access::Owned);
        let family_owners: &[String] = family_apps
            .and_then(|apps| apps.get(&appid))
            .map(|app| app.owners.as_slice())
            .unwrap_or(&[]);
        let family_copies = family_owners.len();
        let family_member_copies = family_member_separate_copies(
            &me,
            me_in_family,
            my_access,
            &friend_accesses,
            &friend_in_family,
            family_owners,
        );
        let family_license_risk = group_license_risk(
            all_own,
            is_free,
            in_family,
            family_players,
            family_copies + family_member_copies,
        );
        let outside_owners =
            outside_owner_count(me_in_family, my_access, &friend_accesses, &friend_in_family);

        let name = item
            .as_ref()
            .and_then(|i| i.name.clone())
            .or_else(|| names.get(&appid).cloned())
            .unwrap_or_else(|| format!("App {appid}"));

        stats.shared_total += 1;
        let multiplayer = multiplayer_from(item.as_ref());
        match multiplayer.shared {
            Some(true) => stats.multiplayer_total += 1,
            Some(false) => stats.singleplayer_total += 1,
            None => stats.unknown_total += 1,
        }
        if hidden_from_comparison(family_license_risk, &multiplayer) {
            continue;
        }
        let assets = item.as_ref().map(|i| i.assets.clone()).unwrap_or_default();
        games.push(SharedGame {
            appid,
            name,
            hero_image: assets.hero(appid),
            header_image: assets.header(appid),
            capsule_image: assets.capsule(appid),
            wide_capsule_image: assets.wide_capsule(appid),
            short_description: item.as_ref().and_then(|i| i.short_description.clone()),
            is_free,
            my_access,
            friend_accesses,
            all_own,
            family_license_risk,
            family_copies,
            family_member_copies,
            family_players: if in_family { family_players } else { 0 },
            outside_owners,
            multiplayer,
            review_percent: item.as_ref().and_then(|i| i.review_percent),
            review_count: item.as_ref().and_then(|i| i.review_count),
            store_details_known: item.is_some(),
        });
    }

    if store_failures > 0 {
        warnings.push(format!(
            "{store_failures} games without store data - multiplayer status unknown there."
        ));
    }

    games.sort_by_key(|game| game.name.to_lowercase());
    stats.shown_total = games.len() as i64;

    let mut friends = Vec::with_capacity(friend_ids.len());
    for friend_id in &friend_ids {
        let profile = profile_cached(state, friend_id)
            .await?
            .unwrap_or_else(|| placeholder_profile(friend_id));
        friends.push(Friend {
            profile,
            friend_since: 0,
        });
    }

    Ok(ComparisonResult {
        friends,
        games,
        stats,
        warnings,
        built_at: now(),
    })
}

pub fn pick(
    state: &AppState,
    friend_steamids: &[String],
    filters: PickFilters,
    excluded_appids: &[u32],
) -> AppResult<PickedGame> {
    let me = state.require_steamid()?;
    let friend_ids = validated_friend_ids(&me, friend_steamids)?;
    let key = group_key(friend_ids.iter().map(String::as_str));
    let snapshot = state.comparison(&key).ok_or_else(|| {
        AppError::new("noComparison", "No comparison for this group yet.")
            .hint("Select the friends again.")
    })?;

    let matching: Vec<&SharedGame> = snapshot
        .games
        .iter()
        .filter(|game| game.matches(&filters))
        .collect();
    let playable: Vec<&SharedGame> = matching
        .iter()
        .copied()
        .filter(|game| !hidden_from_comparison(game.family_license_risk, &game.multiplayer))
        .collect();
    let excluded: HashSet<u32> = excluded_appids.iter().copied().collect();
    let candidates: Vec<&SharedGame> = playable
        .iter()
        .copied()
        .filter(|game| !excluded.contains(&game.appid))
        .collect();
    if candidates.is_empty() {
        if !playable.is_empty() && playable.iter().all(|game| excluded.contains(&game.appid)) {
            return Err(
                AppError::new("allExcluded", "Every playable game is excluded.")
                    .hint("Remove some red X exclusions or adjust the filters."),
            );
        }
        let hidden_short_copies = matching.iter().any(|game| game.family_license_risk);
        let error = if hidden_short_copies {
            AppError::new("noCandidates", "No playable game matches the current filters.").hint(
                "Family-shared games without enough copies for the whole group are skipped. A game is playable together when the family owns a copy for every family member in the group, or everyone owns it outright.",
            )
        } else {
            AppError::new("noCandidates", "No game matches the current filters.")
                .hint("Adjust the filters.")
        };
        return Err(error);
    }

    let last = state.last_pick(&key);
    let pool: Vec<&&SharedGame> = if candidates.len() > 1 {
        candidates
            .iter()
            .filter(|game| Some(game.appid) != last)
            .collect()
    } else {
        candidates.iter().collect()
    };
    let pool: Vec<&SharedGame> = if pool.is_empty() {
        candidates.clone()
    } else {
        pool.into_iter().copied().collect()
    };

    let index = fastrand::usize(..pool.len());
    let game = pool[index].clone();
    state.set_last_pick(&key, game.appid);

    Ok(PickedGame {
        game,
        candidates: candidates.len(),
    })
}

pub async fn detail(state: &AppState, appid: u32) -> AppResult<GameDetail> {
    let file = format!("detail_{appid}.json");
    if let Some(cached) = state.cache.read_json::<CachedDetail>(&file) {
        if now() - cached.fetched_at <= DETAIL_TTL {
            return Ok(cached.data);
        }
    }
    let store = state.store();
    let detail = store.app_details(appid).await?;
    match detail {
        Some(detail) => {
            let _ = state.cache.write_json(
                &file,
                &CachedDetail {
                    fetched_at: now(),
                    data: detail.clone(),
                },
            );
            Ok(detail)
        }
        None => Err(
            AppError::new("noDetails", "No store details available for this game.")
                .hint("The game may not be listed on the Steam Store (any more)."),
        ),
    }
}

pub async fn validate_api_key(state: &AppState, key: &str) -> AppResult<()> {
    let api = SteamApi {
        client: state.http.clone(),
        key: key.trim().to_string(),
    };
    api.player_summaries(&[VALIDATION_STEAMID.to_string()])
        .await
        .map(|_| ())
}

pub fn bootstrap(state: &AppState) -> Bootstrap {
    let steamid = state.steamid();
    let cached_me = steamid.as_ref().and_then(|id| {
        state
            .cache
            .read_json::<CachedProfile>(&format!("profile_{id}.json"))
            .map(|cached| cached.data)
    });
    let cached_family = steamid.as_ref().and_then(|id| {
        state
            .cache
            .read_json::<CachedFamily>(&format!("family_{id}.json"))
    });
    let family = cached_family.as_ref().map(|cached| cached.data.info());
    let family_imported_at = cached_family.as_ref().map(|cached| cached.fetched_at);
    Bootstrap {
        has_api_key: state.api_key().is_some(),
        has_session: steamid.is_some(),
        steamid,
        family,
        family_imported_at,
        cached_me,
        app_version: env!("CARGO_PKG_VERSION").to_string(),
    }
}

async fn import_family_with_mode(
    app: &tauri::AppHandle,
    state: &AppState,
    background: bool,
) -> AppResult<FamilyInfo> {
    let me = state.require_steamid()?;
    let library = crate::family_import::run(app, &me, background).await?;
    if !library.members.iter().any(|member| member == &me) {
        return Err(AppError::new(
            "familyAccount",
            "The Steam window is signed in to a different account.",
        )
        .hint("Start the import again, use Steam's account menu in that window to sign out, then sign in with the account shown in the app."));
    }
    state.cache.write_json(
        &format!("family_{me}.json"),
        &CachedFamily {
            fetched_at: now(),
            data: library.clone(),
        },
    )?;
    state.clear_comparisons();
    Ok(library.info())
}

pub async fn import_family(app: &tauri::AppHandle, state: &AppState) -> AppResult<FamilyInfo> {
    import_family_with_mode(app, state, false).await
}

pub async fn refresh_family_on_startup(
    app: &tauri::AppHandle,
    state: &AppState,
) -> AppResult<FamilyInfo> {
    import_family_with_mode(app, state, true).await
}

pub fn logout(state: &AppState) {
    session::clear_session(&state.dir);
    state.set_session(None);
    state.clear_comparisons();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_family_copies_allow_two_family_players() {
        assert!(!group_license_risk(false, false, true, 2, 2));
        assert!(!group_license_risk(false, false, true, 2, 6));
    }

    #[test]
    fn too_few_family_copies_for_the_group_are_flagged() {
        assert!(group_license_risk(false, false, true, 2, 1));
        assert!(group_license_risk(false, false, true, 3, 2));
        assert!(group_license_risk(false, false, true, 1, 0));
    }

    #[test]
    fn owners_free_games_and_non_family_games_are_never_flagged() {
        assert!(!group_license_risk(true, false, true, 3, 1));
        assert!(!group_license_risk(false, true, true, 3, 1));
        assert!(!group_license_risk(false, false, false, 3, 1));
    }

    #[test]
    fn one_family_player_plus_outside_owners_is_playable_with_a_known_copy() {
        assert!(!group_license_risk(false, false, true, 1, 1));
        assert!(group_license_risk(false, false, true, 1, 0));
    }

    #[test]
    fn group_key_is_order_independent() {
        assert_eq!(group_key(["b", "a"]), "a,b");
        assert_eq!(group_key(["a", "b"]), "a,b");
        assert_eq!(group_key(["a", "a"]), "a");
    }

    #[test]
    fn private_family_libraries_use_the_family_snapshot() {
        let library = OwnedGames {
            steamid: "76561198000000002".into(),
            visible: false,
            game_count: 0,
            games: Vec::new(),
        };
        assert!(library_for_group("76561198000000002", library, true)
            .unwrap()
            .is_none());

        let library = OwnedGames {
            steamid: "76561198000000003".into(),
            visible: false,
            game_count: 0,
            games: Vec::new(),
        };
        let error = library_for_group("76561198000000003", library, false).unwrap_err();
        assert_eq!(error.code, "privateLibrary");
        assert!(error.message.contains("76561198000000003"));
    }

    #[test]
    fn outside_owners_exclude_family_members() {
        let owned = |steamid: &str| FriendAccess {
            steamid: steamid.into(),
            access: Access::Owned,
        };
        let family = owned("family");
        let outside_a = owned("outside-a");
        let outside_b = owned("outside-b");
        let outside = [family, outside_a, outside_b];
        let in_family = [true, false, false];
        assert_eq!(
            outside_owner_count(true, Access::Owned, &outside, &in_family),
            2
        );
        assert_eq!(
            outside_owner_count(false, Access::Owned, &outside, &in_family),
            3
        );
    }

    #[test]
    fn family_members_own_copies_outside_the_shared_library() {
        let owned = |steamid: &str, access: Access| FriendAccess {
            steamid: steamid.into(),
            access,
        };
        let accesses = [
            owned("shared", Access::Owned),
            owned("separate", Access::Owned),
            owned("outside", Access::Owned),
        ];
        let in_family = [true, true, false];
        let owners = vec!["shared".to_string(), "another".to_string()];
        assert_eq!(
            family_member_separate_copies(
                "me",
                true,
                Access::Owned,
                &accesses,
                &in_family,
                &owners
            ),
            2
        );
        assert_eq!(
            family_member_separate_copies(
                "me",
                false,
                Access::Owned,
                &accesses,
                &in_family,
                &owners
            ),
            1
        );
    }

    fn test_game(appid: u32) -> SharedGame {
        SharedGame {
            appid,
            name: format!("Game {appid}"),
            hero_image: String::new(),
            header_image: String::new(),
            capsule_image: String::new(),
            wide_capsule_image: String::new(),
            short_description: None,
            is_free: false,
            my_access: Access::Owned,
            friend_accesses: Vec::new(),
            all_own: true,
            family_license_risk: false,
            family_copies: 0,
            family_member_copies: 0,
            family_players: 0,
            outside_owners: 0,
            multiplayer: Multiplayer {
                shared: Some(true),
                co_op: false,
                online: true,
                local: false,
                remote_play: false,
                labels: vec!["Multiplayer".into()],
            },
            review_percent: None,
            review_count: None,
            store_details_known: true,
        }
    }

    #[test]
    fn unknown_modes_and_short_family_copies_are_hidden() {
        let mut multiplayer = Multiplayer::default();
        assert!(hidden_from_comparison(false, &multiplayer));
        multiplayer.shared = Some(true);
        assert!(!hidden_from_comparison(false, &multiplayer));
        assert!(hidden_from_comparison(true, &multiplayer));
    }

    #[test]
    fn excluded_games_never_enter_the_pick() {
        let dir =
            std::env::temp_dir().join(format!("steam-random-picker-test-{}", fastrand::u64(..)));
        let state = AppState::for_test(dir.clone());
        let me = "76561198000000001";
        let friend = "76561198000000002";
        state.set_session(Some(me.into()));
        let snapshot = snapshot_with(vec![test_game(1), test_game(2)]);
        assert!(state.cache_comparison(&group_key([friend]), snapshot, 0));

        let picked = pick(&state, &[friend.to_string()], PickFilters::default(), &[1]).unwrap();
        assert_eq!(picked.game.appid, 2);

        let error = pick(
            &state,
            &[friend.to_string()],
            PickFilters::default(),
            &[1, 2],
        )
        .unwrap_err();
        assert_eq!(error.code, "allExcluded");

        drop(state);
        let _ = std::fs::remove_dir_all(dir);
    }

    fn snapshot_with(games: Vec<SharedGame>) -> ComparisonResult {
        ComparisonResult {
            friends: Vec::new(),
            games,
            stats: Default::default(),
            warnings: Vec::new(),
            built_at: 0,
        }
    }

    #[test]
    fn pick_skips_hidden_games_from_a_legacy_snapshot() {
        let dir =
            std::env::temp_dir().join(format!("steam-random-picker-test-{}", fastrand::u64(..)));
        let state = AppState::for_test(dir.clone());
        let me = "76561198000000001";
        let friend = "76561198000000002";
        state.set_session(Some(me.into()));

        let mut short_copies = test_game(2);
        short_copies.family_license_risk = true;
        let mut unknown_modes = test_game(3);
        unknown_modes.multiplayer.shared = None;
        let snapshot = snapshot_with(vec![test_game(1), short_copies, unknown_modes]);
        assert!(state.cache_comparison(&group_key([friend]), snapshot, 0));

        let picked = pick(&state, &[friend.to_string()], PickFilters::default(), &[]).unwrap();
        assert_eq!(picked.game.appid, 1);

        let mut short_copies = test_game(2);
        short_copies.family_license_risk = true;
        let mut unknown_modes = test_game(3);
        unknown_modes.multiplayer.shared = None;
        let snapshot = snapshot_with(vec![short_copies, unknown_modes]);
        assert!(state.cache_comparison(&group_key([friend]), snapshot, 0));

        let error = pick(&state, &[friend.to_string()], PickFilters::default(), &[]).unwrap_err();
        assert_eq!(error.code, "noCandidates");

        let mut unknown_modes = test_game(3);
        unknown_modes.multiplayer.shared = None;
        let snapshot = snapshot_with(vec![unknown_modes]);
        assert!(state.cache_comparison(&group_key([friend]), snapshot, 0));
        let filters = PickFilters {
            multiplayer_only: false,
            include_family_shared: true,
        };
        let error = pick(&state, &[friend.to_string()], filters, &[]).unwrap_err();
        assert_eq!(error.code, "noCandidates");

        drop(state);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn rejects_groups_above_the_limit() {
        let me = "76561198000000001";
        let ids: Vec<String> = (1..=11)
            .map(|index| format!("7656119800000{index:04}"))
            .collect();
        assert_eq!(
            validated_friend_ids(me, &ids).unwrap_err().code,
            "groupTooLarge"
        );
    }

    #[test]
    fn friend_ids_are_validated_and_unique() {
        let me = "76561198000000001";
        assert_eq!(
            validated_friend_ids(me, &["76561198000000002".to_string()]).unwrap(),
            vec!["76561198000000002"]
        );
        assert_eq!(
            validated_friend_ids(
                me,
                &[
                    "76561198000000002".to_string(),
                    "76561198000000002".to_string(),
                ],
            )
            .unwrap_err()
            .code,
            "duplicateFriend"
        );
        assert_eq!(
            validated_friend_ids(me, &[me.to_string()])
                .unwrap_err()
                .code,
            "selfCompare"
        );
        assert_eq!(validated_friend_ids(me, &[]).unwrap_err().code, "noFriends");
    }
}
