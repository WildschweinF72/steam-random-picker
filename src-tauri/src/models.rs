use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Access {
    Owned,
    Family,
    Free,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Multiplayer {
    pub shared: Option<bool>,
    pub co_op: bool,
    pub online: bool,
    pub local: bool,
    pub remote_play: bool,
    pub labels: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SteamProfile {
    pub steamid: String,
    pub persona_name: String,
    pub avatar: String,
    pub avatar_medium: String,
    pub avatar_full: String,
    pub profile_url: String,
    pub persona_state: i32,
    pub persona_state_label: String,
    pub current_game: Option<String>,
    pub last_logoff: Option<i64>,
    pub created: Option<i64>,
    pub country_code: Option<String>,
    pub real_name: Option<String>,
    pub visibility: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Friend {
    #[serde(flatten)]
    pub profile: SteamProfile,
    pub friend_since: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnedGame {
    pub appid: u32,
    pub name: String,
    pub playtime_minutes: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnedGames {
    pub steamid: String,
    pub visible: bool,
    pub game_count: i64,
    pub games: Vec<OwnedGame>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppAssets {
    #[serde(default)]
    pub asset_url_format: Option<String>,
    #[serde(default)]
    pub header: Option<String>,
    #[serde(default)]
    pub header_2x: Option<String>,
    #[serde(default)]
    pub main_capsule: Option<String>,
    #[serde(default)]
    pub main_capsule_2x: Option<String>,
    #[serde(default)]
    pub small_capsule: Option<String>,
    #[serde(default)]
    pub library_capsule: Option<String>,
    #[serde(default)]
    pub library_capsule_2x: Option<String>,
    #[serde(default)]
    pub library_hero: Option<String>,
    #[serde(default)]
    pub library_hero_2x: Option<String>,
    #[serde(default)]
    pub hero_capsule: Option<String>,
    #[serde(default)]
    pub hero_capsule_2x: Option<String>,
}

pub fn steam_cdn(appid: u32, file: &str) -> String {
    format!("https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/{appid}/{file}")
}

impl AppAssets {
    fn build(&self, file: Option<&String>) -> Option<String> {
        let format = self.asset_url_format.as_ref()?;
        let file = file?;
        Some(format!(
            "https://shared.akamai.steamstatic.com/store_item_assets/{}",
            format.replace("${FILENAME}", file)
        ))
    }

    pub fn hero(&self, appid: u32) -> String {
        self.build(self.library_hero_2x.as_ref())
            .or_else(|| self.build(self.library_hero.as_ref()))
            .unwrap_or_else(|| steam_cdn(appid, "library_hero.jpg"))
    }

    pub fn header(&self, appid: u32) -> String {
        self.build(self.header_2x.as_ref())
            .or_else(|| self.build(self.header.as_ref()))
            .unwrap_or_else(|| steam_cdn(appid, "header.jpg"))
    }

    pub fn capsule(&self, appid: u32) -> String {
        self.build(self.library_capsule_2x.as_ref())
            .or_else(|| self.build(self.library_capsule.as_ref()))
            .or_else(|| self.build(self.main_capsule_2x.as_ref()))
            .or_else(|| self.build(self.main_capsule.as_ref()))
            .unwrap_or_else(|| steam_cdn(appid, "library_600x900.jpg"))
    }

    pub fn wide_capsule(&self, appid: u32) -> String {
        self.build(self.main_capsule_2x.as_ref())
            .or_else(|| self.build(self.main_capsule.as_ref()))
            .or_else(|| self.build(self.hero_capsule_2x.as_ref()))
            .unwrap_or_else(|| steam_cdn(appid, "header.jpg"))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoreItem {
    pub appid: u32,
    pub name: Option<String>,
    pub is_free: bool,
    pub kind: Option<i32>,
    pub short_description: Option<String>,
    pub player_categories: Vec<i32>,
    pub feature_categories: Vec<i32>,
    #[serde(default)]
    pub assets: AppAssets,
    pub review_percent: Option<i32>,
    pub review_count: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FriendAccess {
    pub steamid: String,
    pub access: Access,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SharedGame {
    pub appid: u32,
    pub name: String,
    pub hero_image: String,
    pub header_image: String,
    pub capsule_image: String,
    pub wide_capsule_image: String,
    pub short_description: Option<String>,
    pub is_free: bool,
    pub my_access: Access,
    pub friend_accesses: Vec<FriendAccess>,
    pub all_own: bool,
    pub family_license_risk: bool,
    pub family_copies: usize,
    pub family_member_copies: usize,
    pub family_players: usize,
    pub outside_owners: usize,
    pub multiplayer: Multiplayer,
    pub review_percent: Option<i32>,
    pub review_count: Option<i64>,
    pub store_details_known: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComparisonStats {
    pub my_owned_games: i64,
    pub family_apps: i64,
    pub shared_total: i64,
    pub shown_total: i64,
    pub multiplayer_total: i64,
    pub unknown_total: i64,
    pub singleplayer_total: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComparisonResult {
    pub friends: Vec<Friend>,
    pub games: Vec<SharedGame>,
    pub stats: ComparisonStats,
    pub warnings: Vec<String>,
    pub built_at: i64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PickFilters {
    pub multiplayer_only: bool,
    pub include_family_shared: bool,
}

impl Default for PickFilters {
    fn default() -> Self {
        Self {
            multiplayer_only: true,
            include_family_shared: true,
        }
    }
}

impl SharedGame {
    pub fn matches(&self, filters: &PickFilters) -> bool {
        if filters.multiplayer_only {
            match self.multiplayer.shared {
                Some(true) => {}
                Some(false) | None => return false,
            }
        }
        if !filters.include_family_shared {
            return !(self.family_license_risk
                || self.my_access == Access::Family
                || self
                    .friend_accesses
                    .iter()
                    .any(|friend| friend.access == Access::Family));
        }
        true
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PickedGame {
    pub game: SharedGame,
    pub candidates: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameDetail {
    pub appid: u32,
    pub name: String,
    pub short_description: Option<String>,
    pub description: Option<String>,
    pub genres: Vec<String>,
    pub categories: Vec<String>,
    pub developers: Vec<String>,
    pub publishers: Vec<String>,
    pub release_date: Option<String>,
    pub is_free: bool,
    pub metacritic: Option<i32>,
    pub screenshots: Vec<String>,
    pub header_image: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FamilyInfo {
    pub group_name: String,
    pub member_count: usize,
    pub app_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FamilyApp {
    pub appid: u32,
    pub name: String,
    pub owners: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FamilyLibrary {
    pub group_id: String,
    pub group_name: String,
    pub members: Vec<String>,
    pub apps: HashMap<u32, FamilyApp>,
}

impl FamilyLibrary {
    pub fn info(&self) -> FamilyInfo {
        FamilyInfo {
            group_name: self.group_name.clone(),
            member_count: self.members.len(),
            app_count: self.apps.len(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bootstrap {
    pub has_api_key: bool,
    pub has_session: bool,
    pub steamid: Option<String>,
    pub family: Option<FamilyInfo>,
    pub family_imported_at: Option<i64>,
    pub cached_me: Option<SteamProfile>,
    pub app_version: String,
}
