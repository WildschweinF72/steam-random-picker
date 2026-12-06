use crate::error::{AppError, AppResult};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tiny_http::{Header, Response, Server};

const LOGIN_TIMEOUT: Duration = Duration::from_secs(300);

const SUCCESS_HTML: &str = r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>Signed in</title>
<style>
  :root { color-scheme: dark; }
  body { margin:0; min-height:100vh; display:grid; place-items:center;
         background:#0d1117; font-family:"Segoe UI",system-ui,sans-serif; color:#d6dbe2; }
  .box { width:360px; padding:24px; border:1px solid #2a3139; border-radius:6px; background:#151a20; }
  h1 { font-size:15px; font-weight:600; margin:0 0 8px; }
  p { margin:0; color:#8b94a1; font-size:12.5px; line-height:1.55; }
  .bar { height:2px; background:#4d9fd6; margin:-24px -24px 20px; border-radius:6px 6px 0 0; }
</style></head>
<body><div class="box"><div class="bar"></div>
<h1>Signed in</h1>
<p>You can close this browser window and return to Steam Random Picker.</p>
</div></body></html>"#;

const FAILURE_HTML: &str = r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>Sign-in failed</title>
<style>
  :root { color-scheme: dark; }
  body { margin:0; min-height:100vh; display:grid; place-items:center;
         background:#0d1117; font-family:"Segoe UI",system-ui,sans-serif; color:#d6dbe2; }
  .box { width:360px; padding:24px; border:1px solid #2a3139; border-radius:6px; background:#151a20; }
  h1 { font-size:15px; font-weight:600; margin:0 0 8px; }
  p { margin:0; color:#8b94a1; font-size:12.5px; line-height:1.55; }
  .bar { height:2px; background:#c25b5b; margin:-24px -24px 20px; border-radius:6px 6px 0 0; }
</style></head>
<body><div class="box"><div class="bar"></div>
<h1>Sign-in failed</h1>
<p>Steam could not confirm the sign-in. Close this window and try again in the app.</p>
</div></body></html>"#;

fn html_response(body: &str, status: u16) -> Response<std::io::Cursor<Vec<u8>>> {
    let header = Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..])
        .expect("static header");
    Response::from_string(body)
        .with_status_code(status)
        .with_header(header)
}

pub async fn login(cancel: Arc<AtomicBool>) -> AppResult<String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send(run_blocking(cancel));
    });
    match rx.await {
        Ok(result) => result,
        Err(_) => Err(AppError::new(
            "loginFailed",
            "The Steam sign-in ended unexpectedly.",
        )),
    }
}

fn run_blocking(cancel: Arc<AtomicBool>) -> AppResult<String> {
    let server = Server::http("127.0.0.1:0").map_err(|err| {
        AppError::new(
            "loginFailed",
            format!("The local sign-in server could not be started: {err}"),
        )
    })?;
    let port = server
        .server_addr()
        .to_ip()
        .ok_or_else(|| AppError::new("loginFailed", "No local port available."))?
        .port();
    let return_to = format!("http://127.0.0.1:{port}/callback");
    let realm = format!("http://127.0.0.1:{port}/");

    let login_url = reqwest::Url::parse_with_params(
        "https://steamcommunity.com/openid/login",
        &[
            ("openid.ns", "http://specs.openid.net/auth/2.0".to_string()),
            ("openid.mode", "checkid_setup".to_string()),
            ("openid.return_to", return_to.clone()),
            ("openid.realm", realm),
            (
                "openid.identity",
                "http://specs.openid.net/auth/2.0/identifier_select".to_string(),
            ),
            (
                "openid.claimed_id",
                "http://specs.openid.net/auth/2.0/identifier_select".to_string(),
            ),
        ],
    )?;

    opener::open(login_url.as_str()).map_err(|err| {
        AppError::new(
            "loginFailed",
            format!("The browser could not be opened: {err}"),
        )
        .hint("Open the sign-in link manually in your browser.")
    })?;

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(25))
        .user_agent("SteamRandomPicker/1.0")
        .build()
        .map_err(AppError::internal)?;

    let deadline = Instant::now() + LOGIN_TIMEOUT;
    loop {
        if cancel.load(Ordering::SeqCst) {
            return Err(AppError::new("loginCancelled", "Sign-in cancelled."));
        }
        if Instant::now() > deadline {
            return Err(
                AppError::new("loginTimeout", "Timed out waiting for the Steam sign-in.")
                    .hint("Start the sign-in again and leave the browser dialog open."),
            );
        }

        let request = match server.recv_timeout(Duration::from_millis(400)) {
            Ok(Some(request)) => request,
            Ok(None) => continue,
            Err(err) => return Err(AppError::new("loginFailed", format!("Local server: {err}"))),
        };

        let url = request.url().to_string();
        let Some(query) = url.split_once('?').map(|(_, q)| q.to_string()) else {
            let _ = request.respond(Response::empty(404));
            continue;
        };
        if !url.starts_with("/callback") {
            let _ = request.respond(Response::empty(404));
            continue;
        }

        match verify(&client, &query) {
            Ok(steamid) => {
                let _ = request.respond(html_response(SUCCESS_HTML, 200));
                return Ok(steamid);
            }
            Err(err) => {
                let _ = request.respond(html_response(FAILURE_HTML, 200));
                return Err(err);
            }
        }
    }
}

fn verify(client: &reqwest::blocking::Client, query: &str) -> AppResult<String> {
    let pairs: Vec<(String, String)> = url::form_urlencoded::parse(query.as_bytes())
        .into_owned()
        .collect();

    let field = |name: &str| {
        pairs
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
    };

    let mode = field("openid.mode").unwrap_or_default();
    if mode != "id_res" {
        return Err(AppError::new(
            "loginFailed",
            "Steam did not confirm the sign-in.",
        ));
    }
    let claimed = field("openid.claimed_id").unwrap_or_default();

    let mut form: Vec<(String, String)> = pairs
        .into_iter()
        .filter(|(key, _)| key != "openid.mode")
        .collect();
    form.push((
        "openid.mode".to_string(),
        "check_authentication".to_string(),
    ));

    let response = client
        .post("https://steamcommunity.com/openid/login")
        .form(&form)
        .send()
        .map_err(AppError::network)?;
    let body = response.text().map_err(AppError::network)?;

    if !body.contains("is_valid:true") {
        return Err(AppError::new(
            "loginFailed",
            "Steam rejected the OpenID signature.",
        ));
    }

    let steamid = claimed
        .rsplit('/')
        .next()
        .filter(|id| id.len() == 17 && id.chars().all(|c| c.is_ascii_digit()))
        .ok_or_else(|| {
            AppError::new(
                "loginFailed",
                "The SteamID could not be read from the response.",
            )
        })?;

    Ok(steamid.to_string())
}
