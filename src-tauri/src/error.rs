use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppError {
    pub code: String,
    pub message: String,
    pub hint: Option<String>,
}

impl AppError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            hint: None,
        }
    }

    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn network(err: impl fmt::Display) -> Self {
        Self::new("network", format!("Cannot reach Steam: {err}"))
            .hint("Check your internet connection and try again.")
    }

    pub fn internal(err: impl fmt::Display) -> Self {
        Self::new("internal", format!("Unexpected error: {err}"))
    }

    pub fn invalid_key() -> Self {
        Self::new("invalidApiKey", "Steam rejected the web API key.")
            .hint("Create a valid key at steamcommunity.com/dev/apikey.")
    }

    pub fn rate_limited() -> Self {
        Self::new("rateLimited", "Steam returned too many requests.")
            .hint("Wait a minute or two, then try again.")
    }

    pub fn no_api_key() -> Self {
        Self::new("noApiKey", "No Steam web API key is configured.")
            .hint("Add your key to load friends and libraries.")
    }

    pub fn no_session() -> Self {
        Self::new("noSession", "Not signed in to Steam.").hint("Sign in with your Steam account.")
    }

    pub fn private_profile() -> Self {
        Self::new("privateProfile", "This Steam profile is not visible.")
            .hint("In Steam: Profile → Edit Profile → Privacy Settings → set Profile to Public.")
    }

    pub fn own_library_private() -> Self {
        Self::new("privateLibrary", "Your game library is not visible.").hint(
            "In Steam: Profile → Edit Profile → Privacy Settings → set Game details to Public.",
        )
    }

    pub fn friend_library_private_for(steamid: &str) -> Self {
        Self::new(
            "privateLibrary",
            format!("The game library of SteamID {steamid} is not visible."),
        )
        .hint("Ask that friend to set Game details to Public in Steam, or add them to your Steam Family.")
    }

    pub fn invalid_steamid() -> Self {
        Self::new("invalidSteamId", "The SteamID is invalid.")
            .hint("Valid SteamID64 values start with 7656119.")
    }

    pub fn secret_store(err: impl fmt::Display) -> Self {
        Self::new(
            "secretStore",
            format!("The Windows Credential Manager is not available: {err}"),
        )
        .hint("Start the app as the signed-in Windows user.")
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for AppError {}

impl From<reqwest::Error> for AppError {
    fn from(err: reqwest::Error) -> Self {
        if err.is_timeout() {
            AppError::new("timeout", "The request to Steam took too long.").hint("Try again.")
        } else {
            AppError::network(err)
        }
    }
}

impl From<std::io::Error> for AppError {
    fn from(err: std::io::Error) -> Self {
        AppError::new("io", format!("File system error: {err}"))
    }
}

impl From<serde_json::Error> for AppError {
    fn from(err: serde_json::Error) -> Self {
        AppError::new(
            "parse",
            format!("Steam returned an unexpected response: {err}"),
        )
    }
}

impl From<url::ParseError> for AppError {
    fn from(err: url::ParseError) -> Self {
        AppError::internal(err)
    }
}

pub type AppResult<T> = Result<T, AppError>;
