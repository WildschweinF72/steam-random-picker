use crate::error::{AppError, AppResult};
use crate::models::{OwnedGame, OwnedGames, SteamProfile};
use serde::de::DeserializeOwned;
use serde::Deserialize;

const API_BASE: &str = "https://api.steampowered.com";

#[derive(Clone)]
pub struct SteamApi {
    pub client: reqwest::Client,
    pub key: String,
}

#[derive(Deserialize)]
struct SummariesEnvelope {
    #[serde(default)]
    response: Option<SummariesInner>,
}

#[derive(Deserialize, Default)]
struct SummariesInner {
    #[serde(default)]
    players: Vec<RawPlayer>,
}

#[derive(Deserialize, Default)]
struct RawPlayer {
    #[serde(default)]
    steamid: String,
    #[serde(default)]
    personaname: String,
    #[serde(default)]
    avatar: String,
    #[serde(default)]
    avatarmedium: String,
    #[serde(default)]
    avatarfull: String,
    #[serde(default)]
    profileurl: String,
    #[serde(default)]
    personastate: i32,
    #[serde(default)]
    lastlogoff: Option<i64>,
    #[serde(default)]
    timecreated: Option<i64>,
    #[serde(default)]
    loccountrycode: Option<String>,
    #[serde(default)]
    realname: Option<String>,
    #[serde(default)]
    gameextrainfo: Option<String>,
    #[serde(default)]
    communityvisibilitystate: Option<i32>,
}

#[derive(Deserialize)]
struct FriendListEnvelope {
    #[serde(default)]
    friendslist: Option<FriendListInner>,
}

#[derive(Deserialize)]
struct FriendListInner {
    #[serde(default)]
    friends: Option<Vec<RawFriend>>,
}

#[derive(Deserialize)]
struct RawFriend {
    #[serde(default)]
    steamid: String,
    #[serde(default)]
    friend_since: i64,
}

#[derive(Deserialize)]
struct OwnedEnvelope {
    #[serde(default)]
    response: Option<OwnedInner>,
}

#[derive(Deserialize, Default)]
struct OwnedInner {
    #[serde(default)]
    game_count: Option<i64>,
    #[serde(default)]
    games: Option<Vec<RawOwnedGame>>,
}

#[derive(Deserialize)]
struct RawOwnedGame {
    #[serde(default)]
    appid: u32,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    playtime_forever: i64,
}

pub fn persona_state_label(state: i32) -> &'static str {
    match state {
        1 => "Online",
        2 => "Busy",
        3 => "Away",
        4 => "Snooze",
        5 => "Looking to trade",
        6 => "Looking to play",
        _ => "Offline",
    }
}

impl SteamApi {
    async fn get_json<T: DeserializeOwned>(
        &self,
        path: &str,
        params: &[(&str, &str)],
    ) -> AppResult<T> {
        let mut pairs: Vec<(&str, String)> = vec![("key", self.key.clone())];
        for (name, value) in params {
            pairs.push((name, (*value).to_string()));
        }
        let url = reqwest::Url::parse_with_params(&format!("{API_BASE}/{path}"), &pairs)?;
        let response = self
            .client
            .get(url)
            .header(reqwest::header::ACCEPT, "application/json")
            .send()
            .await?;
        Self::parse(response).await
    }

    async fn parse<T: DeserializeOwned>(response: reqwest::Response) -> AppResult<T> {
        let status = response.status();
        if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
            return Err(AppError::invalid_key());
        }
        if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
            return Err(AppError::rate_limited());
        }
        if !status.is_success() {
            return Err(AppError::new(
                "steamUnavailable",
                format!("Steam rejected the request (HTTP {status})."),
            )
            .hint("Try again in a few minutes."));
        }
        let body = response.text().await?;
        serde_json::from_str::<T>(&body).map_err(|err| {
            AppError::new(
                "parse",
                format!("The response from Steam could not be read: {err}"),
            )
        })
    }

    pub async fn player_summaries(&self, steamids: &[String]) -> AppResult<Vec<SteamProfile>> {
        let mut out = Vec::new();
        for chunk in steamids.chunks(100) {
            let joined = chunk.join(",");
            let envelope: SummariesEnvelope = self
                .get_json(
                    "ISteamUser/GetPlayerSummaries/v2/",
                    &[("steamids", &joined)],
                )
                .await?;
            let inner = envelope.response.unwrap_or_default();
            for raw in inner.players {
                let persona_state = raw.personastate;
                out.push(SteamProfile {
                    steamid: raw.steamid,
                    persona_name: if raw.personaname.is_empty() {
                        "Unknown".to_string()
                    } else {
                        raw.personaname
                    },
                    avatar: raw.avatar,
                    avatar_medium: raw.avatarmedium,
                    avatar_full: raw.avatarfull,
                    profile_url: raw.profileurl,
                    persona_state,
                    persona_state_label: persona_state_label(persona_state).to_string(),
                    current_game: raw.gameextrainfo,
                    last_logoff: raw.lastlogoff,
                    created: raw.timecreated,

                    country_code: raw.loccountrycode,
                    real_name: raw.realname,
                    visibility: raw.communityvisibilitystate,
                });
            }
        }
        Ok(out)
    }

    pub async fn profile(&self, steamid: &str) -> AppResult<Option<SteamProfile>> {
        let mut players = self.player_summaries(&[steamid.to_string()]).await?;
        Ok(players.pop())
    }

    pub async fn friend_ids(&self, steamid: &str) -> AppResult<Option<Vec<(String, i64)>>> {
        let envelope: FriendListEnvelope = self
            .get_json(
                "ISteamUser/GetFriendList/v1/",
                &[("steamid", steamid), ("relationship", "friend")],
            )
            .await?;
        let friends = envelope.friendslist.and_then(|inner| inner.friends);
        Ok(friends.map(|list| {
            list.into_iter()
                .filter(|f| !f.steamid.is_empty())
                .map(|f| (f.steamid, f.friend_since))
                .collect()
        }))
    }

    pub async fn owned_games(&self, steamid: &str) -> AppResult<OwnedGames> {
        let envelope: OwnedEnvelope = self
            .get_json(
                "IPlayerService/GetOwnedGames/v1/",
                &[
                    ("steamid", steamid),
                    ("include_appinfo", "1"),
                    ("include_played_free_games", "1"),
                    ("skip_unvetted_apps", "0"),
                ],
            )
            .await?;
        let inner = envelope.response.unwrap_or_default();
        let visible = inner.games.is_some() || inner.game_count == Some(0);
        let games = inner
            .games
            .unwrap_or_default()
            .into_iter()
            .filter(|g| g.appid != 0)
            .map(|g| OwnedGame {
                appid: g.appid,
                name: g.name.unwrap_or_else(|| format!("App {}", g.appid)),
                playtime_minutes: g.playtime_forever,
            })
            .collect::<Vec<_>>();
        Ok(OwnedGames {
            steamid: steamid.to_string(),
            visible,
            game_count: inner.game_count.unwrap_or(games.len() as i64),
            games,
        })
    }
}
