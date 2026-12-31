import { useState, type FormEvent } from 'react';
import { useApp } from '../state';
import { useToast } from './Toast';
import { Sheet } from './ui';

export function AuthSheet({
  initialMode,
  onClose,
}: {
  initialMode: 'login' | 'register';
  onClose: () => void;
}) {
  const app = useApp();
  const toast = useToast();
  const [mode, setMode] = useState<'login' | 'register'>(initialMode);
  const [email, setEmail] = useState('');
  const [username, setUsername] = useState('');
  const [login, setLogin] = useState('');
  const [password, setPassword] = useState('');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);

  function switchMode(next: 'login' | 'register') {
    setMode(next);
    setError('');
  }

  async function submit(event: FormEvent) {
    event.preventDefault();
    setError('');
    if (mode === 'register') {
      if (!email.trim() || !username.trim()) {
        setError('Bitte E-Mail und @Name eingeben.');
        return;
      }
      if (password.length < 8) {
        setError('Das Passwort braucht mindestens 8 Zeichen.');
        return;
      }
    } else if (!login.trim() || !password) {
      setError('Bitte E-Mail oder @Name und Passwort eingeben.');
      return;
    }
    setBusy(true);
    try {
      if (mode === 'register') {
        await app.register({ email: email.trim(), username: username.trim(), password });
        toast('Konto erstellt. Dein Fortschritt ist dabei.', 'success');
      } else {
        await app.login({ login: login.trim(), password });
        toast('Angemeldet', 'success');
      }
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Das hat nicht geklappt.');
    } finally {
      setBusy(false);
    }
  }

  return (
    <Sheet title={mode === 'register' ? 'Konto erstellen' : 'Anmelden'} onClose={onClose}>
      <form className="form-stack" onSubmit={submit} noValidate>
        {mode === 'register' ? (
          <>
            <p className="sheet-lede">
              Nur für Freunde. Dein Fortschritt von diesem Gerät wird übernommen, deine Videos bleiben auf dem Handy.
            </p>
            <label className="field">
              <span className="field-label">E-Mail</span>
              <input
                className="input"
                type="email"
                inputMode="email"
                autoComplete="email"
                value={email}
                onChange={(event) => setEmail(event.target.value)}
                placeholder="du@beispiel.de"
                data-testid="auth-email"
              />
            </label>
            <label className="field">
              <span className="field-label">@Name</span>
              <div className="input-wrap">
                <span className="input-prefix" aria-hidden="true">@</span>
                <input
                  className="input input-with-prefix"
                  autoCapitalize="none"
                  autoCorrect="off"
                  spellCheck={false}
                  value={username}
                  onChange={(event) => setUsername(event.target.value.toLowerCase().replace(/[^a-z0-9_]/g, '').slice(0, 20))}
                  placeholder="deinname"
                  data-testid="auth-username"
                />
              </div>
              <p className="field-hint">3–20 Zeichen: Kleinbuchstaben, Zahlen, Unterstrich.</p>
            </label>
          </>
        ) : (
          <>
            <p className="sheet-lede">Melde dich an, um Freunde, Bestenliste und Karte zu nutzen.</p>
            <label className="field">
              <span className="field-label">E-Mail oder @Name</span>
              <input
                className="input"
                autoCapitalize="none"
                autoCorrect="off"
                spellCheck={false}
                value={login}
                onChange={(event) => setLogin(event.target.value)}
                placeholder="du@beispiel.de oder @deinname"
                data-testid="auth-login"
              />
            </label>
          </>
        )}

        <label className="field">
          <span className="field-label">Passwort</span>
          <input
            className="input"
            type="password"
            autoComplete={mode === 'register' ? 'new-password' : 'current-password'}
            value={password}
            onChange={(event) => setPassword(event.target.value)}
            placeholder={mode === 'register' ? 'Mindestens 8 Zeichen' : 'Dein Passwort'}
            data-testid="auth-password"
          />
        </label>

        {error && (
          <p className="form-error" role="alert" data-testid="auth-error">
            {error}
          </p>
        )}

        <button type="submit" className="btn btn-primary btn-block" disabled={busy} data-testid="auth-submit">
          {busy ? 'Einen Moment …' : mode === 'register' ? 'Konto erstellen' : 'Anmelden'}
        </button>
        <button
          type="button"
          className="btn-quiet btn-block btn-small"
          onClick={() => switchMode(mode === 'register' ? 'login' : 'register')}
          data-testid="auth-switch"
        >
          {mode === 'register' ? 'Du hast schon ein Konto? Anmelden' : 'Noch kein Konto? Erstellen'}
        </button>
        <p className="form-foot">
          {app.friendsError ? app.friendsError : 'Open Source. Keine Werbung. Kein Tracking.'}
        </p>
      </form>
    </Sheet>
  );
}
