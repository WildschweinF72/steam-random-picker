use crate::error::{AppError, AppResult};
use crate::models::FamilyLibrary;
use crate::steam::family::{base64_decode, import_script, parse_group, parse_shared};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tiny_http::{Header, Method, Response, Server};

const INTERACTIVE_TIMEOUT: Duration = Duration::from_secs(15 * 60);
const BACKGROUND_TIMEOUT: Duration = Duration::from_secs(45);

const DONE_HTML: &str = r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>Import received</title>
<style>
  :root { color-scheme: dark; }
  body { margin:0; min-height:100vh; display:grid; place-items:center;
         background:#0d1117; font-family:'Segoe UI',system-ui,sans-serif; color:#d7dce3; }
  .box { width:380px; padding:24px; border:1px solid #2a3139; border-radius:6px; background:#151a20; }
  h1 { font-size:15px; font-weight:600; margin:0 0 8px; }
  p { margin:0; color:#97a1af; font-size:12.5px; line-height:1.55; }
  .bar { height:2px; background:#4d9fd6; margin:-24px -24px 20px; border-radius:6px 6px 0 0; }
</style></head>
<body><div class="box"><div class="bar"></div>
<h1>Import received</h1>
<p>The app is checking the data. This window closes by itself.</p>
</div></body></html>"#;

fn html_response(body: &str, status: u16) -> Response<std::io::Cursor<Vec<u8>>> {
    let header = Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..])
        .expect("static header");
    Response::from_string(body)
        .with_status_code(status)
        .with_header(header)
}

fn cancelled() -> AppError {
    AppError::new("familyCancelled", "The family import was cancelled.")
}

fn no_family() -> AppError {
    AppError::new("noFamily", "This Steam account is not in a Steam Family.")
        .hint("Start the import again and sign in in the Steam window with the account shown in the app. If you really left the family, remove the old library in Settings.")
}

fn signed_out() -> AppError {
    AppError::new("signedOut", "Steam is not signed in.")
        .hint("Sign in to Steam in the app's Steam window, then refresh the family library.")
}

fn timeout_error() -> AppError {
    AppError::new("familyTimeout", "Timed out waiting for Steam.")
        .hint("Start the import again in Settings. A manual import keeps the Steam window open for up to 15 minutes.")
}

fn serve(
    server: Server,
    nonce: String,
    cancel: Arc<AtomicBool>,
    timeout: Duration,
) -> AppResult<(Vec<u8>, Vec<u8>)> {
    let deadline = Instant::now() + timeout;
    loop {
        if cancel.load(Ordering::SeqCst) {
            return Err(cancelled());
        }
        if Instant::now() > deadline {
            return Err(timeout_error());
        }

        let mut request = match server.recv_timeout(Duration::from_millis(300)) {
            Ok(Some(request)) => request,
            Ok(None) => continue,
            Err(err) => {
                return Err(AppError::new(
                    "familyImport",
                    format!("The local import server stopped: {err}"),
                ))
            }
        };

        let path = request
            .url()
            .split('?')
            .next()
            .unwrap_or_default()
            .to_string();
        if request.method() != &Method::Post || path != "/import" {
            let _ = request.respond(Response::empty(404));
            continue;
        }

        let mut body = String::new();
        if request.as_reader().read_to_string(&mut body).is_err() {
            let _ = request.respond(Response::empty(400));
            continue;
        }

        let payload = url::form_urlencoded::parse(body.as_bytes())
            .find_map(|(key, value)| (key == "payload").then(|| value.into_owned()));
        let Some(payload) = payload else {
            let _ = request.respond(Response::empty(400));
            continue;
        };
        let parsed: serde_json::Value = match serde_json::from_str(&payload) {
            Ok(value) => value,
            Err(_) => {
                let _ = request.respond(Response::empty(400));
                continue;
            }
        };

        if parsed.get("nonce").and_then(|value| value.as_str()) != Some(nonce.as_str()) {
            let _ = request.respond(Response::empty(403));
            continue;
        }

        if let Some(code) = parsed.get("error").and_then(|value| value.as_str()) {
            let error = match code {
                "noFamily" => no_family(),
                "signedOut" => signed_out(),
                other => AppError::new(
                    "familyGateway",
                    format!("Steam could not provide the family library: {other}"),
                )
                .hint("Try again. If it keeps failing, Steam may have changed its family page."),
            };
            let _ = request.respond(html_response(DONE_HTML, 200));
            return Err(error);
        }

        let family = parsed
            .get("family")
            .and_then(|value| value.as_str())
            .and_then(base64_decode);
        let shared = parsed
            .get("shared")
            .and_then(|value| value.as_str())
            .and_then(base64_decode);
        let (Some(family), Some(shared)) = (family, shared) else {
            let _ = request.respond(Response::empty(400));
            continue;
        };

        let _ = request.respond(html_response(DONE_HTML, 200));
        return Ok((family, shared));
    }
}

pub async fn run(app: &AppHandle, steamid: &str, background: bool) -> AppResult<FamilyLibrary> {
    let timeout = if background {
        BACKGROUND_TIMEOUT
    } else {
        INTERACTIVE_TIMEOUT
    };
    let server = Server::http("127.0.0.1:0").map_err(|err| {
        AppError::new(
            "familyWindow",
            format!("The local import server could not be started: {err}"),
        )
    })?;
    let port = server
        .server_addr()
        .to_ip()
        .ok_or_else(|| AppError::new("familyWindow", "No local port available."))?
        .port();
    let nonce = format!("{:016x}", fastrand::u64(..));
    let script = import_script(port, &nonce, steamid, background)?;

    let (tx, rx) = tokio::sync::oneshot::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    let thread_cancel = Arc::clone(&cancel);
    std::thread::spawn(move || {
        let _ = tx.send(serve(server, nonce, thread_cancel, timeout));
    });

    if let Some(existing) = app.get_webview_window("family-import") {
        let _ = existing.close();
    }

    let url = url::Url::parse("https://store.steampowered.com/pointssummary/")
        .map_err(AppError::internal)?;
    let init_script = script.clone();
    let load_script = script.clone();
    let window = match WebviewWindowBuilder::new(app, "family-import", WebviewUrl::External(url))
        .title("Steam Family Import")
        .inner_size(1000.0, 800.0)
        .center()
        .visible(!background)
        .focused(!background)
        .skip_taskbar(background)
        .initialization_script(&init_script)
        .on_page_load(move |window, _payload| {
            let _ = window.eval(&load_script);
        })
        .build()
    {
        Ok(window) => window,
        Err(err) => {
            cancel.store(true, Ordering::SeqCst);
            return Err(AppError::new(
                "familyWindow",
                format!("The Steam window could not be opened: {err}"),
            ));
        }
    };

    let window_cancel = Arc::clone(&cancel);
    window.on_window_event(move |event| {
        if matches!(
            event,
            WindowEvent::Destroyed | WindowEvent::CloseRequested { .. }
        ) {
            window_cancel.store(true, Ordering::SeqCst);
        }
    });

    let outcome = tokio::time::timeout(timeout, rx).await;
    let _ = window.close();

    let (family, shared) = match outcome {
        Ok(Ok(result)) => result?,
        Ok(Err(_)) => {
            return Err(AppError::new(
                "familyImport",
                "The family import ended unexpectedly.",
            ))
        }
        Err(_) => return Err(timeout_error()),
    };

    let group = parse_group(&family)?.ok_or_else(no_family)?;
    let apps = parse_shared(&shared)?;
    Ok(FamilyLibrary {
        group_id: group.group_id.to_string(),
        group_name: group.name,
        members: group.members,
        apps,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::steam::family::base64_encode;
    use std::sync::mpsc;

    #[test]
    fn accepts_a_valid_import_payload() {
        let server = Server::http("127.0.0.1:0").expect("local server");
        let port = server.server_addr().to_ip().expect("ip addr").port();
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(serve(
                server,
                "nonce-1".to_string(),
                cancel,
                INTERACTIVE_TIMEOUT,
            ));
        });

        let payload = serde_json::json!({
            "nonce": "nonce-1",
            "family": base64_encode(&[8, 1]),
            "shared": base64_encode(&[1, 2, 3])
        });
        let body = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("payload", &payload.to_string())
            .finish();
        let response = reqwest::blocking::Client::new()
            .post(format!("http://127.0.0.1:{port}/import"))
            .header("content-type", "application/x-www-form-urlencoded")
            .body(body)
            .send()
            .expect("post import payload");

        assert!(response.status().is_success());
        let (family, shared) = rx
            .recv_timeout(Duration::from_secs(5))
            .expect("result")
            .expect("ok");
        assert_eq!(family, vec![8, 1]);
        assert_eq!(shared, vec![1, 2, 3]);
    }

    #[test]
    fn reports_no_family_from_the_script() {
        let server = Server::http("127.0.0.1:0").expect("local server");
        let port = server.server_addr().to_ip().expect("ip addr").port();
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(serve(
                server,
                "nonce-2".to_string(),
                cancel,
                INTERACTIVE_TIMEOUT,
            ));
        });

        let payload = serde_json::json!({ "nonce": "nonce-2", "error": "noFamily" });
        let body = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("payload", &payload.to_string())
            .finish();
        let _ = reqwest::blocking::Client::new()
            .post(format!("http://127.0.0.1:{port}/import"))
            .header("content-type", "application/x-www-form-urlencoded")
            .body(body)
            .send();

        let error = rx
            .recv_timeout(Duration::from_secs(5))
            .expect("result")
            .unwrap_err();
        assert_eq!(error.code, "noFamily");
    }

    #[test]
    fn reports_signed_out_from_the_script() {
        let server = Server::http("127.0.0.1:0").expect("local server");
        let port = server.server_addr().to_ip().expect("ip addr").port();
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(serve(
                server,
                "nonce-2".to_string(),
                cancel,
                INTERACTIVE_TIMEOUT,
            ));
        });

        let payload = serde_json::json!({ "nonce": "nonce-2", "error": "signedOut" });
        let body = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("payload", &payload.to_string())
            .finish();
        let _ = reqwest::blocking::Client::new()
            .post(format!("http://127.0.0.1:{port}/import"))
            .header("content-type", "application/x-www-form-urlencoded")
            .body(body)
            .send();

        let error = rx
            .recv_timeout(Duration::from_secs(5))
            .expect("result")
            .unwrap_err();
        assert_eq!(error.code, "signedOut");
    }

    #[test]
    fn reports_window_cancellation() {
        let server = Server::http("127.0.0.1:0").expect("local server");
        let cancel = Arc::new(AtomicBool::new(false));
        let thread_cancel = Arc::clone(&cancel);
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(serve(
                server,
                "nonce-3".to_string(),
                thread_cancel,
                INTERACTIVE_TIMEOUT,
            ));
        });

        cancel.store(true, Ordering::SeqCst);
        let error = rx
            .recv_timeout(Duration::from_secs(5))
            .expect("result")
            .unwrap_err();
        assert_eq!(error.code, "familyCancelled");
    }
}
