import { useState } from "react";
import { api, asError, type AppErrorLike } from "../api";
import type { Bootstrap } from "../types";
import { ErrorBox, Logo, Spinner, cx } from "../components/ui";

export function Onboarding({
  boot,
  onChanged,
}: {
  boot: Bootstrap;
  onChanged: () => Promise<void>;
}) {
  const [key, setKey] = useState("");
  const [savingKey, setSavingKey] = useState(false);
  const [keyError, setKeyError] = useState<AppErrorLike | null>(null);
  const [loggingIn, setLoggingIn] = useState(false);
  const [loginError, setLoginError] = useState<AppErrorLike | null>(null);

  const keyDone = boot.hasApiKey;
  const loginDone = boot.hasSession;

  async function submitKey(event: React.FormEvent) {
    event.preventDefault();
    if (!key.trim() || savingKey) return;
    setSavingKey(true);
    setKeyError(null);
    try {
      await api.saveApiKey(key.trim());
      setKey("");
      await onChanged();
    } catch (error) {
      setKeyError(asError(error));
    } finally {
      setSavingKey(false);
    }
  }

  async function startLogin() {
    if (loggingIn) return;
    setLoggingIn(true);
    setLoginError(null);
    try {
      await api.steamLogin();
      await onChanged();
    } catch (error) {
      const parsed = asError(error);
      if (parsed.code !== "loginCancelled") {
        setLoginError(parsed);
      }
    } finally {
      setLoggingIn(false);
    }
  }

  async function cancelLogin() {
    try {
      await api.cancelLogin();
    } catch {
    }
  }

  return (
    <div className="setup">
      <div className="setup__box">
        <div className="setup__brand">
          <Logo size={20} />
          <div>
            <h1>Steam Random Picker</h1>
            <p>by WildschweinF · Version {boot.appVersion} · first-run setup</p>
          </div>
        </div>

        <p className="setup__intro">
          Connect a Steam account and a web API key. The app then reads your friends list and your
          game libraries to work out which games your group can play together.
        </p>

        <section className={cx("step", keyDone && "is-done")}>
          <span className="step__n">{keyDone ? "✓" : "1"}</span>
          <div className="step__body">
            <h2>Steam web API key</h2>
            <p>Required to read profiles, friends lists and libraries from the Steam Web API.</p>

            {keyDone ? (
              <p className="step__state">Key saved in the Windows Credential Manager.</p>
            ) : (
              <form className="step__form" onSubmit={submitKey}>
                <div className="field">
                  <label className="field__label" htmlFor="api-key">
                    Key
                  </label>
                  <input
                    id="api-key"
                    className="input"
                    placeholder="32 characters"
                    autoComplete="off"
                    spellCheck={false}
                    value={key}
                    onChange={(event) => setKey(event.target.value)}
                  />
                  <p className="field__hint">
                    The domain field can be anything, for example <code>localhost</code>.
                  </p>
                </div>
                {keyError && <ErrorBox message={keyError.message} hint={keyError.hint} />}
                <div className="step__actions">
                  <button
                    type="button"
                    className="btn btn--sm"
                    onClick={() => api.openExternal("https://steamcommunity.com/dev/apikey")}
                  >
                    Create a key ↗
                  </button>
                  <button type="submit" className="btn btn--primary btn--sm" disabled={savingKey || !key.trim()}>
                    {savingKey ? <Spinner size={12} /> : null}
                    {savingKey ? "Checking…" : "Save key"}
                  </button>
                </div>
              </form>
            )}
          </div>
        </section>

        <section className={cx("step", loginDone && "is-done")}>
          <span className="step__n">{loginDone ? "✓" : "2"}</span>
          <div className="step__body">
            <h2>Steam account</h2>
            <p>Sign-in runs in your browser through Steam OpenID. No password is entered here.</p>

            {loginDone ? (
              <p className="step__state">Signed in as SteamID {boot.steamid}</p>
            ) : (
              <div className="step__form">
                {loginError && <ErrorBox message={loginError.message} hint={loginError.hint} />}
                {loggingIn ? (
                  <div className="loginwait">
                    <Spinner size={13} />
                    <div className="loginwait__text">
                      <span>Waiting for confirmation in the browser…</span>
                      <span className="muted">Sign in and approve the request there.</span>
                    </div>
                    <button type="button" className="btn btn--sm" onClick={cancelLogin}>
                      Cancel
                    </button>
                  </div>
                ) : (
                  <div className="step__actions">
                    <button type="button" className="btn btn--primary btn--sm" onClick={startLogin} disabled={!keyDone}>
                      Sign in with Steam
                    </button>
                    {!keyDone && <span className="field__hint">Save the API key first.</span>}
                  </div>
                )}
              </div>
            )}
          </div>
        </section>

        <p className="setup__foot">
          Steam requires the profile and game details to be public for this to work. The API key is
          stored in the Windows Credential Manager; the session file only contains your SteamID.
          Imported Steam Family data is cached locally and can be removed in Settings.
        </p>
      </div>
    </div>
  );
}
