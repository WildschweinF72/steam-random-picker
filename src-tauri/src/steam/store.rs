use crate::error::{AppError, AppResult};
use crate::models::{AppAssets, GameDetail, StoreItem};
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;

const BROWSE_ENDPOINT: &str = "https://api.steampowered.com/IStoreBrowseService/GetItems/v1/";
const APP_DETAILS_ENDPOINT: &str = "https://store.steampowered.com/api/appdetails";

const BATCH_SIZE: usize = 100;

const LANGUAGE: &str = "english";
const COUNTRY: &str = "DE";

#[derive(Clone)]
pub struct StoreClient {
    client: reqwest::Client,
}

#[derive(Deserialize)]
struct BrowseEnvelope {
    #[serde(default)]
    response: Option<BrowseInner>,
}

#[derive(Deserialize)]
struct BrowseInner {
    #[serde(default)]
    store_items: Vec<RawItem>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Flag {
    Bool(bool),
    Int(i64),
}

impl Flag {
    fn is_true(&self) -> bool {
        match self {
            Flag::Bool(value) => *value,
            Flag::Int(value) => *value == 1,
        }
    }
}

#[derive(Deserialize, Default)]
struct RawItem {
    #[serde(default)]
    appid: u32,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    is_free: Option<Flag>,
    #[serde(default)]
    r#type: Option<i32>,
    #[serde(default)]
    success: Option<Flag>,
    #[serde(default)]
    basic_info: Option<RawBasicInfo>,
    #[serde(default)]
    categories: Option<RawCategories>,
    #[serde(default)]
    assets: Option<AppAssets>,
    #[serde(default)]
    reviews: Option<RawReviews>,
}

#[derive(Deserialize, Default)]
struct RawBasicInfo {
    #[serde(default)]
    short_description: Option<String>,
}

#[derive(Deserialize, Default)]
struct RawCategories {
    #[serde(default)]
    supported_player_categoryids: Vec<i32>,
    #[serde(default)]
    feature_categoryids: Vec<i32>,
}

#[derive(Deserialize, Default)]
struct RawReviews {
    #[serde(default)]
    summary_filtered: Option<RawReviewSummary>,
}

#[derive(Deserialize, Default)]
struct RawReviewSummary {
    #[serde(default)]
    review_count: Option<i64>,
    #[serde(default)]
    percent_positive: Option<i32>,
}

#[derive(Deserialize)]
struct DetailsEnvelope {
    #[serde(default)]
    success: bool,
    #[serde(default)]
    data: Option<RawDetails>,
}

#[derive(Deserialize)]
struct RawDetails {
    #[serde(default)]
    name: String,
    #[serde(default)]
    is_free: bool,
    #[serde(default)]
    short_description: Option<String>,
    #[serde(default)]
    detailed_description: Option<String>,
    #[serde(default)]
    genres: Option<Vec<RawLabel>>,
    #[serde(default)]
    categories: Option<Vec<RawLabel>>,
    #[serde(default)]
    developers: Option<Vec<String>>,
    #[serde(default)]
    publishers: Option<Vec<String>>,
    #[serde(default)]
    release_date: Option<RawReleaseDate>,
    #[serde(default)]
    metacritic: Option<RawMetacritic>,
    #[serde(default)]
    screenshots: Option<Vec<RawScreenshot>>,
    #[serde(default)]
    header_image: Option<String>,
}

#[derive(Deserialize)]
struct RawLabel {
    #[serde(default)]
    description: String,
}

#[derive(Deserialize)]
struct RawReleaseDate {
    #[serde(default)]
    date: String,
}

#[derive(Deserialize)]
struct RawMetacritic {
    #[serde(default)]
    score: i32,
}

#[derive(Deserialize)]
struct RawScreenshot {
    #[serde(default)]
    path_full: String,
}

fn absolute(url: &str) -> String {
    if url.starts_with("http://") || url.starts_with("https://") {
        url.to_string()
    } else {
        format!("https://store.steampowered.com/{url}")
    }
}

pub fn strip_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '<' => {
                let mut tag = String::new();
                for next in chars.by_ref() {
                    if next == '>' {
                        break;
                    }
                    tag.push(next);
                }
                let lowered = tag.to_lowercase();
                if lowered.starts_with("br")
                    || lowered.starts_with("p")
                    || lowered.starts_with("/p")
                    || lowered.starts_with("li")
                    || lowered.starts_with("/li")
                {
                    out.push('\n');
                }
            }
            '&' => {
                let mut entity = String::new();
                while let Some(next) = chars.peek() {
                    if *next == ';' || entity.len() > 8 {
                        if *next == ';' {
                            chars.next();
                        }
                        break;
                    }
                    entity.push(*next);
                    chars.next();
                }
                let decoded = match entity.as_str() {
                    "amp" => "&",
                    "lt" => "<",
                    "gt" => ">",
                    "quot" => "\"",
                    "#39" => "'",
                    "nbsp" => " ",
                    _ => "",
                };
                out.push_str(decoded);
            }
            other => out.push(other),
        }
    }
    let mut cleaned = String::with_capacity(out.len());
    let mut last_was_space = false;
    for ch in out.chars() {
        if ch.is_whitespace() {
            if !last_was_space {
                cleaned.push(if ch == '\n' { '\n' } else { ' ' });
                last_was_space = true;
            }
        } else {
            cleaned.push(ch);
            last_was_space = false;
        }
    }
    cleaned.trim().to_string()
}

impl StoreClient {
    pub fn new(client: reqwest::Client) -> Self {
        Self { client }
    }

    async fn fetch_batch(&self, appids: &[u32]) -> AppResult<Vec<(u32, Option<StoreItem>)>> {
        let payload = json!({
            "ids": appids.iter().map(|appid| json!({ "appid": appid })).collect::<Vec<_>>(),
            "context": { "language": LANGUAGE, "country_code": COUNTRY, "steam_realm": 1 },
            "data_request": {
                "include_basic_info": true,
                "include_assets": true,
                "include_reviews": true
            }
        });
        let encoded = serde_json::to_string(&payload)?;
        let url = reqwest::Url::parse_with_params(BROWSE_ENDPOINT, &[("input_json", encoded)])?;
        let response = self
            .client
            .get(url)
            .header(reqwest::header::ACCEPT, "application/json")
            .send()
            .await?;

        let status = response.status();
        if status == reqwest::StatusCode::TOO_MANY_REQUESTS
            || status == reqwest::StatusCode::FORBIDDEN
        {
            return Err(AppError::rate_limited());
        }
        if !status.is_success() {
            return Err(AppError::new(
                "storeUnavailable",
                format!("The Steam Store is not responding (HTTP {status})."),
            ));
        }

        let envelope: BrowseEnvelope = response
            .json()
            .await
            .map_err(|err| AppError::new("parse", format!("Store response unreadable: {err}")))?;
        let items = envelope
            .response
            .map(|inner| inner.store_items)
            .unwrap_or_default();

        Ok(appids
            .iter()
            .enumerate()
            .map(|(index, appid)| {
                let raw = items.get(index);
                let item = raw.and_then(|entry| {
                    if entry.success.as_ref().is_some_and(|flag| flag.is_true()) && entry.appid != 0
                    {
                        Some(StoreItem {
                            appid: entry.appid,
                            name: entry.name.clone().filter(|n| !n.is_empty()),
                            is_free: entry.is_free.as_ref().is_some_and(|flag| flag.is_true()),
                            kind: entry.r#type,
                            short_description: entry
                                .basic_info
                                .as_ref()
                                .and_then(|b| b.short_description.clone())
                                .filter(|d| !d.is_empty()),
                            player_categories: entry
                                .categories
                                .as_ref()
                                .map(|c| c.supported_player_categoryids.clone())
                                .unwrap_or_default(),
                            feature_categories: entry
                                .categories
                                .as_ref()
                                .map(|c| c.feature_categoryids.clone())
                                .unwrap_or_default(),
                            assets: entry.assets.clone().unwrap_or_default(),
                            review_percent: entry
                                .reviews
                                .as_ref()
                                .and_then(|r| r.summary_filtered.as_ref())
                                .and_then(|s| s.percent_positive),
                            review_count: entry
                                .reviews
                                .as_ref()
                                .and_then(|r| r.summary_filtered.as_ref())
                                .and_then(|s| s.review_count),
                        })
                    } else {
                        None
                    }
                });
                (*appid, item)
            })
            .collect())
    }

    pub async fn fetch(&self, appids: &[u32]) -> AppResult<Vec<(u32, Option<StoreItem>)>> {
        let mut out = Vec::with_capacity(appids.len());
        for chunk in appids.chunks(BATCH_SIZE) {
            out.extend(self.fetch_batch(chunk).await?);
            if appids.len() > BATCH_SIZE {
                tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            }
        }
        Ok(out)
    }

    pub async fn app_details(&self, appid: u32) -> AppResult<Option<GameDetail>> {
        let url = reqwest::Url::parse_with_params(
            APP_DETAILS_ENDPOINT,
            &[
                ("appids", appid.to_string()),
                ("l", LANGUAGE.to_string()),
                ("cc", COUNTRY.to_string()),
            ],
        )?;
        let response = self.client.get(url).send().await?;
        if response.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
            return Err(AppError::rate_limited());
        }
        if !response.status().is_success() {
            return Ok(None);
        }
        let parsed: HashMap<String, DetailsEnvelope> = response
            .json()
            .await
            .map_err(|err| AppError::new("parse", format!("Store details unreadable: {err}")))?;
        let Some(entry) = parsed.get(&appid.to_string()) else {
            return Ok(None);
        };
        if !entry.success {
            return Ok(None);
        }
        let Some(data) = entry.data.as_ref() else {
            return Ok(None);
        };

        let labels = |list: &Option<Vec<RawLabel>>| {
            list.as_ref()
                .map(|items| {
                    items
                        .iter()
                        .map(|i| i.description.trim().to_string())
                        .filter(|i| !i.is_empty())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        };

        Ok(Some(GameDetail {
            appid,
            name: data.name.clone(),
            short_description: data
                .short_description
                .as_ref()
                .map(|d| strip_html(d))
                .filter(|d| !d.is_empty()),
            description: data
                .detailed_description
                .as_ref()
                .map(|d| strip_html(d))
                .filter(|d| !d.is_empty()),
            genres: labels(&data.genres),
            categories: labels(&data.categories),
            developers: data.developers.clone().unwrap_or_default(),
            publishers: data.publishers.clone().unwrap_or_default(),
            release_date: data
                .release_date
                .as_ref()
                .map(|r| r.date.clone())
                .filter(|d| !d.is_empty()),
            is_free: data.is_free,
            metacritic: data.metacritic.as_ref().map(|m| m.score).filter(|s| *s > 0),
            screenshots: data
                .screenshots
                .as_ref()
                .map(|shots| {
                    shots
                        .iter()
                        .filter(|s| !s.path_full.is_empty())
                        .take(6)
                        .map(|s| absolute(&s.path_full))
                        .collect()
                })
                .unwrap_or_default(),
            header_image: data.header_image.clone(),
        }))
    }
}
