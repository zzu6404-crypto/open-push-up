import { useEffect, useState } from 'react';
import {
  ArrowUpRight,
  Check,
  Clock,
  LogOut,
  Pencil,
  Server,
  ShieldCheck,
  Video,
} from 'lucide-react';
import { useApp } from '../state';
import { useToast } from '../components/Toast';
import { Avatar, Toggle } from '../components/ui';
import { AuthSheet } from '../components/AuthSheet';
import { MaxTestSheet } from '../components/MaxTestSheet';
import { exerciseFor } from '../shared/logic';
import { formatLongDate, formatShortDateNoYear } from '../lib/format';
import { DEV_TOOLS, getDevDate, getServerBase, getToday, isNative } from '../lib/storage';

const REPO_URL = 'https://github.com/zzu6404-crypto/open-push-up';

export function ProfileScreen() {
  const app = useApp();
  const toast = useToast();
  const { challenge, ledger, user } = app;

  const [maxTestOpen, setMaxTestOpen] = useState(false);
  const [authMode, setAuthMode] = useState<'login' | 'register' | null>(null);
  const [editingName, setEditingName] = useState(false);
  const [nameInput, setNameInput] = useState(app.displayName);
  const [savingName, setSavingName] = useState(false);
  const [togglingProof, setTogglingProof] = useState(false);
  const [savingReminder, setSavingReminder] = useState(false);
  const [serverInput, setServerInput] = useState(() => getServerBase());
  const [devDateInput, setDevDateInput] = useState(() => getDevDate() ?? app.today);

  useEffect(() => {
    setDevDateInput(getDevDate() ?? app.today);
  }, [app.today]);

  if (!challenge || !ledger) return null;

  const exercise = exerciseFor(challenge);
  const tests = ledger.maxTests;
  const todayTest = app.entries[app.today]?.maxTest ?? null;
  const isAccount = app.mode === 'account';

  async function saveName() {
    const clean = nameInput.trim();
    if (!clean) {
      toast('Bitte gib einen Namen ein.', 'error');
      return;
    }
    setSavingName(true);
    try {
      await app.setDisplayName(clean);
      toast('Name gespeichert', 'success');
      setEditingName(false);
    } catch (err) {
      toast(err instanceof Error ? err.message : 'Speichern fehlgeschlagen.', 'error');
    } finally {
      setSavingName(false);
    }
  }

  async function toggleProof(next: boolean) {
    setTogglingProof(true);
    try {
      await app.setProofMode(next);
      toast(next ? 'Video-Beweis an' : 'Vertrauensmodus an');
    } catch (err) {
      toast(err instanceof Error ? err.message : 'Ändern fehlgeschlagen.', 'error');
    } finally {
      setTogglingProof(false);
    }
  }

  async function updateReminder(enabled: boolean, time: string) {
    setSavingReminder(true);
    try {
      await app.setReminder(enabled, time);
    } catch (err) {
      toast(err instanceof Error ? err.message : 'Ändern fehlgeschlagen.', 'error');
    } finally {
      setSavingReminder(false);
    }
  }

  function applyDevDate() {
    if (!/^\d{4}-\d{2}-\d{2}$/.test(devDateInput)) {
      toast('Bitte ein Datum wie 2027-03-14 eingeben.', 'error');
      return;
    }
    app.devSetDate(devDateInput);
    toast(`Testdatum: ${devDateInput}`);
  }

  function resetDevDate() {
    app.devSetDate(null);
    setDevDateInput(getToday());
    toast('Zurück zum echten Datum');
  }

  return (
    <div className="screen">
      <header className="screen-head">
        <div>
          <h1 className="screen-title">Profil</h1>
          <p className="screen-sub">Dein Stand &amp; Einstellungen</p>
        </div>
      </header>

      <section className="glass profile-id">
        <Avatar name={app.displayName} size={56} />
        <div className="profile-id-copy">
          {editingName ? (
            <div className="name-edit">
              <input
                className="input"
                value={nameInput}
                maxLength={30}
                onChange={(event) => setNameInput(event.target.value)}
                aria-label="Dein Name"
                data-testid="profile-name-input"
              />
              <div className="name-edit-actions">
                <button type="button" className="btn btn-primary btn-small" onClick={() => void saveName()} disabled={savingName} data-testid="profile-name-save">
                  <Check size={15} strokeWidth={2} aria-hidden="true" /> Speichern
                </button>
                <button
                  type="button"
                  className="btn-quiet btn-small"
                  onClick={() => {
                    setNameInput(app.displayName);
                    setEditingName(false);
                  }}
                >
                  Abbrechen
                </button>
              </div>
            </div>
          ) : (
            <>
              <div className="profile-name">{app.displayName}</div>
              <div className="profile-sub">
                {isAccount && user ? `@${user.username} · ${user.email}` : 'Lokal auf diesem Gerät'}
              </div>
            </>
          )}
        </div>
        {!editingName && (
          <button
            type="button"
            className="icon-btn"
            aria-label="Namen ändern"
            onClick={() => {
              setNameInput(app.displayName);
              setEditingName(true);
            }}
          >
            <Pencil size={17} strokeWidth={1.75} />
          </button>
        )}
      </section>

      <section className="glass settings-card">
        <div className="card-head">
          <h2 className="card-title">Max-Test</h2>
          <span className="card-caption">Wie viele am Stück?</span>
        </div>
        {tests.length === 0 ? (
          <p className="sheet-lede">
            Noch kein Test eingetragen. Ein Test an Tag 1, 100, 200 und 365 zeigt dir im Rückblick, wie viel stärker
            du geworden bist.
          </p>
        ) : (
          <div className="stat-list">
            {tests
              .slice(-4)
              .reverse()
              .map((test) => (
                <div key={test.date}>
                  <span>
                    Tag {test.dayNumber} · {formatShortDateNoYear(test.date)}
                  </span>
                  <strong>{test.value} am Stück</strong>
                </div>
              ))}
          </div>
        )}
        <button type="button" className="btn btn-glass btn-block" onClick={() => setMaxTestOpen(true)} data-testid="profile-max-test">
          {todayTest ? `Heute: ${todayTest} am Stück · ändern` : 'Test eintragen'}
        </button>
      </section>

      <section className="glass settings-card">
        <h2 className="card-title">Einstellungen</h2>

        <div className="setting-row">
          <div className="setting-copy">
            <div className="setting-title">Video-Beweis mit KI</div>
            <p className="setting-desc">
              {challenge.proofMode
                ? `An: Jeder Tag braucht einen Clip mit 4–15 Sekunden. Die KI prüft ${exercise.name} auf deinem Gerät.`
                : 'Aus: Vertrauensmodus. Kein Clip nötig, die Karte zeigt „Vertrauensmodus“.'}
            </p>
          </div>
          <Toggle checked={challenge.proofMode} onChange={(next) => void toggleProof(next)} label="Video-Beweis mit KI" />
        </div>

        <div className="hairline" />

        <div className="setting-row">
          <div className="setting-copy">
            <div className="setting-title">Tägliche Erinnerung</div>
            <p className="setting-desc">
              {challenge.reminderEnabled
                ? isNative()
                  ? `Jeden Tag um ${challenge.reminderTime} Uhr, nur wenn der Tag noch offen ist.`
                  : `Gespeichert für ${challenge.reminderTime} Uhr. Geplant wird die Erinnerung in der Android-App.`
                : 'Aus. Du öffnest die App, wann du willst.'}
            </p>
          </div>
          <Toggle
            checked={challenge.reminderEnabled}
            onChange={(next) => void updateReminder(next, challenge.reminderTime)}
            label="Tägliche Erinnerung"
          />
        </div>

        {challenge.reminderEnabled && (
          <label className="field field-inline reminder-time">
            <span className="field-label">
              <Clock size={14} strokeWidth={1.75} aria-hidden="true" /> Uhrzeit
            </span>
            <input
              className="input input-time"
              type="time"
              value={challenge.reminderTime}
              onChange={(event) => {
                if (event.target.value) void updateReminder(true, event.target.value);
              }}
              disabled={savingReminder}
              aria-label="Uhrzeit der Erinnerung"
              data-testid="reminder-time"
            />
          </label>
        )}

        <div className="hairline" />

        <div className="stat-list stat-list-compact">
          <div>
            <span>Übung</span>
            <strong>{exercise.name}</strong>
          </div>
          <div>
            <span>Start</span>
            <strong>{formatLongDate(challenge.startDate)}</strong>
          </div>
        </div>
      </section>

      <section className="glass settings-card">
        <h2 className="card-title">Konto</h2>
        {isAccount && user ? (
          <>
            <p className="sheet-lede">
              Angemeldet als <strong>@{user.username}</strong>. Freunde sehen deinen Fortschritt, deine Videos bleiben
              auf dem Gerät.
            </p>
            <button
              type="button"
              className="btn btn-glass btn-block"
              onClick={() => {
                app.logout();
                toast('Abgemeldet');
              }}
              data-testid="logout"
            >
              <LogOut size={17} strokeWidth={1.75} aria-hidden="true" /> Abmelden
            </button>
          </>
        ) : (
          <>
            <p className="sheet-lede">
              Du trainierst lokal auf diesem Gerät. Für Freunde, Bestenliste und die Prüfseite deiner Karte brauchst du
              ein Konto. Dein Fortschritt wird übernommen.
            </p>
            <div className="btn-row">
              <button type="button" className="btn btn-primary" onClick={() => setAuthMode('register')} data-testid="profile-register">
                Konto erstellen
              </button>
              <button type="button" className="btn btn-glass" onClick={() => setAuthMode('login')} data-testid="profile-login">
                Anmelden
              </button>
            </div>
          </>
        )}
      </section>

      <details className="glass details-card">
        <summary>
          <span>
            <Server size={16} strokeWidth={1.75} aria-hidden="true" /> Server &amp; App
          </span>
        </summary>
        <div className="details-body">
          <label className="field">
            <span className="field-label">Server-Adresse</span>
            <input
              className="input input-mono"
              value={serverInput}
              onChange={(event) => setServerInput(event.target.value)}
              spellCheck={false}
              autoCapitalize="none"
              aria-label="Server-Adresse"
            />
            <p className="field-hint">
              Für Freunde braucht die App einen erreichbaren Server. Nur ändern, wenn du Open Push-Up selbst hostest.
            </p>
          </label>
          <button
            type="button"
            className="btn btn-glass btn-small"
            onClick={() => app.changeServer(serverInput)}
            disabled={!serverInput.trim()}
          >
            Server wechseln &amp; neu laden
          </button>
          <div className="hairline" />
          <div className="about-lines">
            <span>Open Push-Up 1.0.0 · MIT-Lizenz</span>
            <span>
              KI: MediaPipe Pose Landmarker Lite (Apache-2.0), läuft auf dem Gerät.
            </span>
            <a href={REPO_URL} target="_blank" rel="noreferrer noopener">
              Quellcode auf GitHub <ArrowUpRight size={14} strokeWidth={1.75} aria-hidden="true" />
            </a>
          </div>
        </div>
      </details>

      {DEV_TOOLS && (
        <section className="glass settings-card dev-card">
          <div className="card-head">
            <h2 className="card-title">Entwickler</h2>
            <span className="card-caption">nur Vorschau</span>
          </div>
          <p className="sheet-lede">
            Zeitreise und Demo-Daten für Tests. In der Android-App sind diese Werkzeuge nicht enthalten. Demo-Daten
            wechseln in den lokalen Modus.
          </p>
          <div className="dev-row">
            <input
              className="input"
              type="date"
              value={devDateInput}
              onChange={(event) => setDevDateInput(event.target.value)}
              aria-label="Testdatum"
              data-testid="dev-date-input"
            />
            <button type="button" className="btn btn-glass btn-small" onClick={applyDevDate} data-testid="dev-date-set">
              Setzen
            </button>
            <button type="button" className="btn-quiet btn-small" onClick={resetDevDate} data-testid="dev-date-reset">
              Heute
            </button>
          </div>
          <div className="btn-row">
            <button type="button" className="btn btn-glass btn-small" onClick={() => app.devLoadDemo()} data-testid="dev-demo">
              Demo-Daten laden
            </button>
            <button type="button" className="btn btn-glass btn-small" onClick={() => app.devReset()} data-testid="dev-reset">
              Lokal zurücksetzen
            </button>
          </div>
          <p className="field-hint">
            Aktiv: {app.mode === 'account' ? 'Konto' : 'lokal'} · App-Datum {app.today}
          </p>
        </section>
      )}

      <p className="fineprint profile-foot">
        <ShieldCheck size={13} strokeWidth={1.75} aria-hidden="true" /> Keine Werbung, kein Tracking. Deine Videos
        bleiben auf dem Gerät.
      </p>

      {maxTestOpen && <MaxTestSheet onClose={() => setMaxTestOpen(false)} />}
      {authMode && <AuthSheet initialMode={authMode} onClose={() => setAuthMode(null)} />}
    </div>
  );
}
