use crate::error::{AppError, AppResult};
use crate::models::FamilyApp;
use std::collections::{HashMap, HashSet};

fn parse_error() -> AppError {
    AppError::new("familyParse", "Steam's family response could not be read.")
}

fn push_varint(mut value: u64, out: &mut Vec<u8>) {
    while value >= 0x80 {
        out.push((value as u8) | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

fn push_tag(field: u32, wire: u8, out: &mut Vec<u8>) {
    push_varint(u64::from((field << 3) | u32::from(wire)), out);
}

fn push_varint_field(field: u32, value: u64, out: &mut Vec<u8>) {
    push_tag(field, 0, out);
    push_varint(value, out);
}

fn push_fixed64_field(field: u32, value: u64, out: &mut Vec<u8>) {
    push_tag(field, 1, out);
    out.extend_from_slice(&value.to_le_bytes());
}

fn push_bytes_field(field: u32, bytes: &[u8], out: &mut Vec<u8>) {
    push_tag(field, 2, out);
    push_varint(bytes.len() as u64, out);
    out.extend_from_slice(bytes);
}

pub fn group_request(steamid: &str) -> AppResult<Vec<u8>> {
    let id: u64 = steamid.parse().map_err(|_| AppError::invalid_steamid())?;
    let mut out = Vec::new();
    push_varint_field(1, id, &mut out);
    push_varint_field(2, 1, &mut out);
    Ok(out)
}

pub fn shared_request(group_id: u64, steamid: &str) -> AppResult<Vec<u8>> {
    let id: u64 = steamid.parse().map_err(|_| AppError::invalid_steamid())?;
    let mut out = Vec::new();
    push_fixed64_field(1, group_id, &mut out);
    push_varint_field(2, 1, &mut out);
    push_bytes_field(5, b"english", &mut out);
    push_varint_field(6, 10_000, &mut out);
    push_fixed64_field(8, id, &mut out);
    Ok(out)
}

struct Proto<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Proto<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn varint(&mut self) -> Option<u64> {
        let mut value = 0u64;
        let mut shift = 0u32;
        loop {
            let byte = *self.data.get(self.pos)?;
            self.pos += 1;
            value |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Some(value);
            }
            shift += 7;
            if shift >= 64 {
                return None;
            }
        }
    }

    fn tag(&mut self) -> Option<(u32, u8)> {
        let tag = self.varint()?;
        Some(((tag >> 3) as u32, (tag & 7) as u8))
    }

    fn fixed64(&mut self) -> Option<u64> {
        let end = self.pos.checked_add(8)?;
        let slice = self.data.get(self.pos..end)?;
        self.pos = end;
        Some(u64::from_le_bytes(slice.try_into().ok()?))
    }

    fn bytes(&mut self) -> Option<&'a [u8]> {
        let len = self.varint()? as usize;
        let end = self.pos.checked_add(len)?;
        let slice = self.data.get(self.pos..end)?;
        self.pos = end;
        Some(slice)
    }

    fn skip(&mut self, wire: u8) -> Option<()> {
        match wire {
            0 => {
                self.varint()?;
            }
            1 => {
                self.pos = self.pos.checked_add(8)?;
            }
            2 => {
                self.bytes()?;
            }
            5 => {
                self.pos = self.pos.checked_add(4)?;
            }
            _ => return None,
        }
        (self.pos <= self.data.len()).then_some(())
    }
}

#[derive(Debug, Clone)]
pub struct FamilyGroup {
    pub group_id: u64,
    pub name: String,
    pub members: Vec<String>,
}

pub fn parse_group(data: &[u8]) -> AppResult<Option<FamilyGroup>> {
    let mut reader = Proto::new(data);
    let mut group_id = 0u64;
    let mut not_member = false;
    let mut name: Option<String> = None;
    let mut members: Vec<String> = Vec::new();

    while let Some((field, wire)) = reader.tag() {
        match (field, wire) {
            (1, 0) => group_id = reader.varint().ok_or_else(parse_error)?,
            (2, 0) => not_member = reader.varint().ok_or_else(parse_error)? != 0,
            (8, 2) => {
                let nested = reader.bytes().ok_or_else(parse_error)?;
                parse_family_group(nested, &mut name, &mut members)?;
            }
            _ => reader.skip(wire).ok_or_else(parse_error)?,
        }
    }

    if not_member || group_id == 0 {
        return Ok(None);
    }

    let mut seen = HashSet::new();
    members.retain(|member| seen.insert(member.clone()));
    Ok(Some(FamilyGroup {
        group_id,
        name: name
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "Steam Family".to_string()),
        members,
    }))
}

fn parse_family_group(
    data: &[u8],
    name: &mut Option<String>,
    members: &mut Vec<String>,
) -> AppResult<()> {
    let mut reader = Proto::new(data);
    while let Some((field, wire)) = reader.tag() {
        match (field, wire) {
            (1, 2) => {
                let raw = reader.bytes().ok_or_else(parse_error)?;
                *name = Some(String::from_utf8_lossy(raw).to_string());
            }
            (2, 2) => {
                let raw = reader.bytes().ok_or_else(parse_error)?;
                parse_member(raw, members)?;
            }
            _ => reader.skip(wire).ok_or_else(parse_error)?,
        }
    }
    Ok(())
}

fn parse_member(data: &[u8], members: &mut Vec<String>) -> AppResult<()> {
    let mut reader = Proto::new(data);
    while let Some((field, wire)) = reader.tag() {
        if field == 1 {
            match wire {
                0 => {
                    if let Some(id) = reader.varint() {
                        members.push(id.to_string());
                    }
                }
                1 => {
                    if let Some(id) = reader.fixed64() {
                        members.push(id.to_string());
                    }
                }
                _ => reader.skip(wire).ok_or_else(parse_error)?,
            }
        } else {
            reader.skip(wire).ok_or_else(parse_error)?;
        }
    }
    Ok(())
}

pub fn parse_shared(data: &[u8]) -> AppResult<HashMap<u32, FamilyApp>> {
    let mut reader = Proto::new(data);
    let mut library = HashMap::new();
    while let Some((field, wire)) = reader.tag() {
        if field == 1 && wire == 2 {
            let raw = reader.bytes().ok_or_else(parse_error)?;
            if let Some(app) = parse_app(raw)? {
                library.insert(app.appid, app);
            }
        } else {
            reader.skip(wire).ok_or_else(parse_error)?;
        }
    }
    Ok(library)
}

fn parse_app(data: &[u8]) -> AppResult<Option<FamilyApp>> {
    let mut reader = Proto::new(data);
    let mut appid = 0u32;
    let mut name: Option<String> = None;
    let mut owners: Vec<String> = Vec::new();
    let mut exclude_reason = 0i32;

    while let Some((field, wire)) = reader.tag() {
        match (field, wire) {
            (1, 0) => appid = reader.varint().ok_or_else(parse_error)? as u32,
            (2, 0) => owners.push(reader.varint().ok_or_else(parse_error)?.to_string()),
            (2, 1) => {
                if let Some(id) = reader.fixed64() {
                    owners.push(id.to_string());
                }
            }
            (2, 2) => {
                let packed = reader.bytes().ok_or_else(parse_error)?;
                for chunk in packed.chunks_exact(8) {
                    let bytes: [u8; 8] = chunk.try_into().map_err(|_| parse_error())?;
                    owners.push(u64::from_le_bytes(bytes).to_string());
                }
            }
            (6, 2) => {
                let raw = reader.bytes().ok_or_else(parse_error)?;
                let value = String::from_utf8_lossy(raw).to_string();
                if !value.is_empty() {
                    name = Some(value);
                }
            }
            (10, 0) => {
                exclude_reason = reader.varint().ok_or_else(parse_error)? as i64 as i32;
            }
            _ => reader.skip(wire).ok_or_else(parse_error)?,
        }
    }

    if appid == 0 || exclude_reason != 0 {
        return Ok(None);
    }

    owners.sort();
    owners.dedup();
    Ok(Some(FamilyApp {
        appid,
        name: name.unwrap_or_else(|| format!("App {appid}")),
        owners,
    }))
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0];
        let b1 = *chunk.get(1).unwrap_or(&0);
        let b2 = *chunk.get(2).unwrap_or(&0);
        out.push(B64[usize::from(b0 >> 2)] as char);
        out.push(B64[usize::from(((b0 & 0x03) << 4) | (b1 >> 4))] as char);
        if chunk.len() > 1 {
            out.push(B64[usize::from(((b1 & 0x0f) << 2) | (b2 >> 6))] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(B64[usize::from(b2 & 0x3f)] as char);
        } else {
            out.push('=');
        }
    }
    out
}

pub fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    for byte in text.bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return None,
        } as u32;
        buffer = (buffer << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    Some(out)
}

fn js_string(value: &str) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "\"\"".to_string())
}

pub fn import_script(port: u16, nonce: &str, steamid: &str, background: bool) -> AppResult<String> {
    let family_request = base64_encode(&group_request(steamid)?);
    let shared_template = base64_encode(&shared_request(0, steamid)?);
    Ok(SCRIPT
        .replace("%PORT%", &port.to_string())
        .replace("%NONCE%", &js_string(nonce))
        .replace("%FAMILY_REQ%", &js_string(&family_request))
        .replace("%SHARED_REQ%", &js_string(&shared_template))
        .replace("%BACKGROUND%", if background { "true" } else { "false" }))
}

const SCRIPT: &str = r#"
(function () {
  if (window.top !== window) return;
  if (window.__rgpFamilyImport) return;
  const STORE_HOST = "store.steampowered.com";
  const LOGIN_HOST = "login.steampowered.com";
  if (location.hostname !== STORE_HOST && location.hostname !== LOGIN_HOST) return;
  window.__rgpFamilyImport = true;

  const PORT = %PORT%;
  const NONCE = %NONCE%;
  const FAMILY_REQ = %FAMILY_REQ%;
  const SHARED_REQ = %SHARED_REQ%;
  const BACKGROUND = %BACKGROUND%;

  function b64(bytes) {
    let binary = "";
    for (let i = 0; i < bytes.length; i += 0x8000) {
      binary += String.fromCharCode.apply(null, bytes.subarray(i, i + 0x8000));
    }
    return btoa(binary);
  }

  function sharedRequest(group) {
    const binary = atob(SHARED_REQ);
    const bytes = new Uint8Array(binary.length);
    for (let i = 0; i < bytes.length; i++) bytes[i] = binary.charCodeAt(i);
    let value = group;
    for (let i = 0; i < 8; i++) {
      bytes[1 + i] = Number(value & 255n);
      value >>= 8n;
    }
    let text = "";
    for (let i = 0; i < bytes.length; i++) text += String.fromCharCode(bytes[i]);
    return btoa(text);
  }

  function firstGroupId(bytes) {
    let i = 0;
    function readVarint() {
      let value = 0n;
      let shift = 0n;
      while (true) {
        const byte = bytes[i++];
        value |= BigInt(byte & 127) << shift;
        if (!(byte & 128)) return value;
        shift += 7n;
      }
    }
    while (i < bytes.length) {
      const tag = readVarint();
      const field = Number(tag >> 3n);
      const wire = Number(tag & 7n);
      if (wire === 0) {
        const value = readVarint();
        if (field === 1) return value;
      } else if (wire === 1) {
        i += 8;
      } else if (wire === 2) {
        i += Number(readVarint());
      } else if (wire === 5) {
        i += 4;
      } else {
        return 0n;
      }
    }
    return 0n;
  }

  async function fetchMethod(method, request) {
    const url = "/um/FamilyGroups/" + method + "/?input_protobuf_encoded=" + encodeURIComponent(request);
    const response = await fetch(url, { credentials: "same-origin" });
    const type = response.headers.get("content-type") || "";
    if (!type.includes("application/octet-stream") && !type.includes("application/x-protobuf")) {
      throw new Error("signedOut");
    }
    const eresult = response.headers.get("x-eresult");
    if (eresult === "8" || response.status === 401 || response.status === 403) {
      throw new Error("signedOut");
    }
    if (eresult && eresult !== "1") throw new Error("Steam error " + eresult);
    return new Uint8Array(await response.arrayBuffer());
  }

  function banner(text, withLogin) {
    if (document.getElementById("rgp-family-banner")) return;
    const box = document.createElement("div");
    box.id = "rgp-family-banner";
    box.style.cssText = "position:fixed;top:0;left:0;right:0;z-index:2147483647;background:#151a21;color:#d7dce3;border-bottom:1px solid #333c47;padding:12px 16px;font:13px 'Segoe UI',system-ui,sans-serif;display:flex;gap:12px;align-items:center;box-shadow:0 2px 12px rgba(0,0,0,.5)";
    const title = document.createElement("strong");
    title.textContent = "Steam Random Picker";
    title.style.cssText = "color:#4d9fd6;font-weight:600";
    const label = document.createElement("span");
    label.textContent = text;
    label.style.cssText = "color:#97a1af";
    box.appendChild(title);
    box.appendChild(label);
    if (withLogin) {
      const link = document.createElement("a");
      link.href = "https://store.steampowered.com/login/?redir=pointssummary%2F";
      link.textContent = "Sign in to Steam";
      link.style.cssText = "margin-left:auto;background:#4d9fd6;color:#0d1117;padding:6px 10px;border-radius:2px;text-decoration:none;font-weight:600";
      box.appendChild(link);
    }
    (document.body || document.documentElement).appendChild(box);
  }

  function send(values) {
    const form = document.createElement("form");
    form.method = "POST";
    form.action = "http://127.0.0.1:" + PORT + "/import";
    const input = document.createElement("input");
    input.type = "hidden";
    input.name = "payload";
    input.value = JSON.stringify(Object.assign({ nonce: NONCE }, values));
    form.appendChild(input);
    (document.body || document.documentElement).appendChild(form);
    form.submit();
  }

  function openLogin() {
    if (location.pathname.indexOf("/login") === 0) return false;
    try {
      if (sessionStorage.getItem("rgpFamilyLogin") === "1") return false;
      sessionStorage.setItem("rgpFamilyLogin", "1");
    } catch (error) {}
    location.href = "https://store.steampowered.com/login/?redir=pointssummary%2F";
    return true;
  }

  async function run() {
    if (location.hostname === LOGIN_HOST || location.pathname.indexOf("/login") === 0) {
      if (BACKGROUND) send({ error: "signedOut" });
      return;
    }
    try {
      const family = await fetchMethod("GetFamilyGroupForUser", FAMILY_REQ);
      const group = firstGroupId(family);
      if (group === 0n) {
        banner("This Steam account is not in a Steam Family.");
        send({ error: "noFamily" });
        return;
      }
      const shared = await fetchMethod("GetSharedLibraryApps", sharedRequest(group));
      send({ family: b64(family), shared: b64(shared) });
    } catch (error) {
      const reason = error && error.message ? error.message : "unknown";
      if (reason === "signedOut") {
        if (BACKGROUND) {
          send({ error: "signedOut" });
          return;
        }
        const redirecting = openLogin();
        banner(
          redirecting
            ? "Steam is not signed in. Opening the Steam sign-in page…"
            : "Steam denied access. Sign in with the account shown in the app, or switch accounts in Steam's menu.",
          true
        );
      } else {
        banner("The family import failed (" + reason + "). Returning to the app.", false);
        send({ error: reason });
      }
    }
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", run);
  } else {
    run();
  }
})();
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_request_uses_a_varint_steamid() {
        let bytes = group_request("76561198000000000").unwrap();
        assert_eq!(bytes[0], 0x08);
        assert!(bytes.len() > 2);
    }

    #[test]
    fn shared_request_uses_fixed64_ids() {
        let bytes = shared_request(12345, "76561198000000000").unwrap();
        assert_eq!(bytes[0], 0x09);
        assert_eq!(&bytes[1..9], &12345u64.to_le_bytes());
        let tail = &bytes[bytes.len() - 9..];
        assert_eq!(tail[0], 0x41);
        assert_eq!(&tail[1..], &76_561_198_000_000_000u64.to_le_bytes());
    }

    #[test]
    fn patching_the_group_id_matches_the_encoder() {
        let steamid = "76561198000000000";
        let template = shared_request(0, steamid).unwrap();
        assert_eq!(template[0], 0x09);
        let mut patched = template;
        patched[1..9].copy_from_slice(&12345u64.to_le_bytes());
        assert_eq!(patched, shared_request(12345, steamid).unwrap());
    }

    #[test]
    fn parses_the_family_group() {
        let mut group = Vec::new();
        push_bytes_field(1, b"Test Family", &mut group);
        let mut member = Vec::new();
        push_fixed64_field(1, 76_561_198_000_000_000, &mut member);
        push_bytes_field(2, &member, &mut group);

        let mut response = Vec::new();
        push_varint_field(1, 42, &mut response);
        push_bytes_field(8, &group, &mut response);

        let parsed = parse_group(&response).unwrap().unwrap();
        assert_eq!(parsed.group_id, 42);
        assert_eq!(parsed.name, "Test Family");
        assert_eq!(parsed.members, vec!["76561198000000000"]);
    }

    #[test]
    fn detects_accounts_without_a_family() {
        let mut response = Vec::new();
        push_varint_field(2, 1, &mut response);
        assert!(parse_group(&response).unwrap().is_none());
    }

    #[test]
    fn accepts_varint_member_ids() {
        let mut member = Vec::new();
        push_varint_field(1, 76_561_198_000_000_000, &mut member);
        let mut group = Vec::new();
        push_bytes_field(2, &member, &mut group);
        let mut response = Vec::new();
        push_varint_field(1, 42, &mut response);
        push_bytes_field(8, &group, &mut response);

        let parsed = parse_group(&response).unwrap().unwrap();
        assert_eq!(parsed.members, vec!["76561198000000000"]);
    }

    #[test]
    fn accepts_varint_owner_ids() {
        let mut app = Vec::new();
        push_varint_field(1, 440, &mut app);
        push_varint_field(2, 111, &mut app);
        let mut response = Vec::new();
        push_bytes_field(1, &app, &mut response);

        let apps = parse_shared(&response).unwrap();
        assert_eq!(apps[&440].owners, vec!["111"]);
    }

    #[test]
    fn parses_shared_apps_with_owner_lists() {
        let mut app = Vec::new();
        push_varint_field(1, 440, &mut app);
        push_fixed64_field(2, 111, &mut app);
        push_fixed64_field(2, 222, &mut app);
        push_bytes_field(6, b"Team Fortress 2", &mut app);

        let mut response = Vec::new();
        push_bytes_field(1, &app, &mut response);

        let apps = parse_shared(&response).unwrap();
        assert_eq!(apps[&440].name, "Team Fortress 2");
        assert_eq!(apps[&440].owners, vec!["111", "222"]);
    }

    #[test]
    fn skips_excluded_apps() {
        let mut app = Vec::new();
        push_varint_field(1, 10, &mut app);
        push_varint_field(10, 2, &mut app);
        let mut response = Vec::new();
        push_bytes_field(1, &app, &mut response);
        assert!(parse_shared(&response).unwrap().is_empty());
    }

    #[test]
    fn base64_round_trips() {
        let data = b"Steam Random Picker";
        let encoded = base64_encode(data);
        assert_eq!(base64_decode(&encoded).unwrap(), data);
        assert!(encoded.starts_with("U3RlYW0"));
    }

    #[test]
    fn script_embeds_port_nonce_and_requests() {
        let script = import_script(4567, "abc123", "76561198000000000", false).unwrap();
        assert!(script.contains("const PORT = 4567;"));
        assert!(script.contains("const NONCE = \"abc123\";"));
        assert!(script.contains("const FAMILY_REQ = \""));
        assert!(script.contains("const SHARED_REQ = \""));
        assert!(script.contains("const BACKGROUND = false;"));
        assert!(script.contains("/um/FamilyGroups/"));
        assert!(!script.contains("%SHARED_REQ%"));
        assert!(!script.contains("%BACKGROUND%"));
    }

    #[test]
    fn background_script_fails_instead_of_opening_login() {
        let script = import_script(4567, "abc123", "76561198000000000", true).unwrap();
        assert!(script.contains("const BACKGROUND = true;"));
        assert!(script.contains("const LOGIN_HOST = \"login.steampowered.com\";"));
        assert!(script.contains("if (BACKGROUND) send({ error: \"signedOut\" });"));
        assert!(script.contains("if (BACKGROUND) {\n          send({ error: \"signedOut\" });"));
    }

    #[test]
    fn access_denied_opens_the_sign_in_page() {
        let script = import_script(4567, "abc123", "76561198000000000", false).unwrap();
        assert!(script.contains("eresult === \"8\""));
        assert!(script.contains("response.status === 401"));
        assert!(script.contains("response.status === 403"));
        assert!(script.contains("throw new Error(\"signedOut\")"));
        assert!(script.contains("Opening the Steam sign-in page"));
        assert!(script.contains(
            "location.href = \"https://store.steampowered.com/login/?redir=pointssummary%2F\""
        ));
        assert!(script.contains("Sign in with the account shown in the app"));
        assert!(script.contains("sessionStorage"));
    }
}
