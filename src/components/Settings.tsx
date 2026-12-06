import { useEffect, useRef, useState } from "react";
import { api, asError, type AppErrorLike } from "../api";
import type { Bootstrap } from "../types";
import { ErrorBox, Spinner, formatDateTime } from "./ui";

export function Settings({
  open,
  boot,
  onClose,
  onChanged,
  onLogout,
  onToast,
}: {
  open: boolean;
  boot: Bootstrap;
  onClose: () => void;
  onChanged: () => Promise<void>;
  onLogout: () => Promise<void>;
  onToast: (message: string) => void;
}) {
  const [key, setKey] = useState("");
  const [savingKey, setSavingKey] = useState(false);
  const [keyError, setKeyError] = useState<AppErrorLike | null>(null);
  const [importing, setImporting] = useState(false);
  const [familyError, setFamilyError] = useState<AppErrorLike | null>(null);
  const [actionError, setActionError] = useState<AppErrorLike | null>(null);
  const [clearing, setClearing] = useState(false);
  const panelRef = useRef<HTMLDivElement>(null);
  const closeRef = useRef<HTMLButtonElement>(null);
  const onCloseRef = useRef(onClose);

  useEffect(() => {
    onCloseRef.current = onClose;
  }, [onClose]);

  useEffect(() => {
    if (!open) return;
    const previous = document.activeElement as HTMLElement | null;
    closeRef.current?.focus();

    function focusableItems(): HTMLElement[] {
      const panel = panelRef.current;
      if (!panel) return [];
      return Array.from(
        panel.querySelectorAll<HTMLElement>(
          'button:not([disabled]), input:not([disabled]), a[href], select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
        ),
      );
    }

    function onKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") {
        event.preventDefault();
        onCloseRef.current();
        return;
      }
      if (event.key !== "Tab") return;
      const items = focusableItems();
      if (items.length === 0) return;
      const first = items[0];
      const last = items[items.length - 1];
      const active = document.activeElement;
      if (event.shiftKey && (active === first || !panelRef.current?.contains(active))) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && active === last) {
        event.preventDefault();
        first.focus();
      }
    }

    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("keydown", onKeyDown);
      previous?.focus?.();
    };
  }, [open]);

  useEffect(() => {
    if (open) {
      setKey("");
      setKeyError(null);
      setFamilyError(null);
      setActionError(null);
    }
  }, [open]);

  if (!open) return null;

  async function saveKey(event: React.FormEvent) {
    event.preventDefault();
    if (!key.trim()) return;
    setSavingKey(true);
    setKeyError(null);
    try {
      await api.saveApiKey(key.trim());
      setKey("");
      await onChanged();
      onToast("API key updated.");
    } catch (value) {
      setKeyError(asError(value));
    } finally {
      setSavingKey(false);
    }
  }

  async function importFamily() {
    if (importing) return;
    setImporting(true);
    setFamilyError(null);
    try {
      const info = await api.importFamily();
      await onChanged().catch(() => {});
      onToast(`Family library imported: ${info.appCount} apps.`);
    } catch (value) {
      const parsed = asError(value);
      if (parsed.code !== "familyCancelled") {
        setFamilyError(parsed);
        onToast(
          parsed.code === "noFamily"
            ? "Steam says this account has no family. Start the import again and check the signed-in account."
            : parsed.message,
        );
      }
      await onChanged().catch(() => {});
    } finally {
      setImporting(false);
    }
  }

  async function removeFamily() {
    setFamilyError(null);
    try {
      await api.clearFamilyLibrary();
      await onChanged();
      onToast("Family library removed.");
    } catch (value) {
      setFamilyError(asError(value));
    }
  }

  async function clearCache() {
    setClearing(true);
    setActionError(null);
    try {
      await api.clearCache();
      await onChanged();
      onToast("Cache cleared.");
    } catch (value) {
      setActionError(asError(value));
    } finally {
      setClearing(false);
    }
  }

  async function signOut() {
    setActionError(null);
    try {
      await onLogout();
      onToast("Signed out.");
    } catch (value) {
      setActionError(asError(value));
    }
  }

  return (
    <div className="modal" role="dialog" aria-modal="true" aria-label="Settings">
      <div className="modal__bg" onClick={onClose} />
      <div className="modal__panel" ref={panelRef}>
        <header className="modal__head">
          <h2>Settings</h2>
          <button ref={closeRef} type="button" className="modal__close" onClick={onClose} aria-label="Close">
            ×
          </button>
        </header>

        {actionError && (
          <div className="modal__alert">
            <ErrorBox message={actionError.message} hint={actionError.hint} />
          </div>
        )}

        <div className="modal__body">
          <section className="section">
            <h3>Steam web API key</h3>
            <p className="section__meta">
              {boot.hasApiKey
                ? "A key is stored in the Windows Credential Manager."
                : "No key stored."}
            </p>
            <form className="section__row" onSubmit={saveKey}>
              <input
                className="input"
                placeholder="Enter a new key"
                autoComplete="off"
                spellCheck={false}
                value={key}
                onChange={(event) => setKey(event.target.value)}
              />
              <button type="submit" className="btn btn--sm" disabled={savingKey || !key.trim()}>
                {savingKey ? <Spinner size={11} /> : null}
                Save
              </button>
            </form>
            {keyError && <ErrorBox message={keyError.message} hint={keyError.hint} />}
            <button
              type="button"
              className="linkbtn"
              onClick={() => api.openExternal("https://steamcommunity.com/dev/apikey")}
            >
              Manage keys on steamcommunity.com ↗
            </button>
          </section>

          <section className="section">
            <h3>Steam Family library</h3>

            {boot.family ? (
              <>
                <p className="section__meta">
                  {boot.family.groupName} · {boot.family.memberCount} members · {" "}
                  {boot.family.appCount} apps
                </p>
                <p className="section__meta">
                  {boot.familyImportedAt
                    ? `Last refreshed ${formatDateTime(boot.familyImportedAt)}. It refreshes automatically on every app start; use the button if your family changes in between.`
                    : "Imported from Steam. It refreshes automatically on every app start."}
                </p>
                <div className="section__row">
                  <button
                    type="button"
                    className="btn btn--sm"
                    disabled={importing}
                    onClick={() => void importFamily()}
                  >
                    {importing ? (
                      <>
                        <Spinner size={11} /> Waiting for Steam…
                      </>
                    ) : (
                      "Refresh library"
                    )}
                  </button>
                  <button
                    type="button"
                    className="btn btn--sm"
                    disabled={importing}
                    onClick={() => void removeFamily()}
                  >
                    Remove
                  </button>
                </div>
              </>
            ) : (
              <>
                <p className="section__meta">
                  Steam doesn't provide a public family API or token. The app opens a Steam window and
                  goes straight to Steam's sign-in page if needed. Sign in once there (your normal
                  browser login does not carry over); it then reads your family library and stores
                  the result locally.
                </p>
                <div className="section__row">
                  <button
                    type="button"
                    className="btn btn--sm"
                    disabled={importing}
                    onClick={() => void importFamily()}
                  >
                    {importing ? <Spinner size={11} /> : null}
                    {importing ? "Waiting for Steam…" : "Import from Steam"}
                  </button>
                </div>
              </>
            )}
            {importing && (
              <p className="section__meta">
                A Steam window is open. If it asks you to sign in, do that there; the import
                continues automatically.
              </p>
            )}
            {familyError && <ErrorBox message={familyError.message} hint={familyError.hint} />}
          </section>

          <section className="section">
            <h3>Local data</h3>
            <p className="section__meta">
              Cached store data, libraries and friends lists take up space and can go stale.
            </p>
            <div className="section__row">
              <button type="button" className="btn btn--sm" disabled={clearing} onClick={() => void clearCache()}>
                {clearing ? <Spinner size={11} /> : null}
                Clear cache
              </button>
            </div>
          </section>

          <section className="section">
            <h3>Account</h3>
            <p className="section__meta">Signed in as SteamID {boot.steamid ?? "—"}</p>
            <div className="section__row">
              <button type="button" className="btn btn--sm" onClick={() => void signOut()}>
                Sign out
              </button>
            </div>
          </section>

          <section className="section">
            <h3>API limitations</h3>
            <ul>
              <li>Private profiles or libraries return no data. Steam does not expose them.</li>
              <li>
                Multiplayer data comes from the official store categories. When they are missing the
                status stays unknown instead of being guessed.
              </li>
              <li>
                Family sharing is a pool of copies. A group can only play a shared game at once when
                the family owns a copy for every family member in the group, or everyone owns it
                separately.
              </li>
            </ul>
            <p className="section__meta">Steam Random Picker by WildschweinF · Version {boot.appVersion}</p>
          </section>
        </div>
      </div>
    </div>
  );
}
