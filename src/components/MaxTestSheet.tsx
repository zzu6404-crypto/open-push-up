import { useState, type FormEvent } from 'react';
import { useApp } from '../state';
import { useToast } from './Toast';
import { Sheet } from './ui';
import { exerciseFor } from '../shared/logic';

export function MaxTestSheet({ onClose }: { onClose: () => void }) {
  const app = useApp();
  const toast = useToast();
  const exerciseName = app.challenge ? exerciseFor(app.challenge).name : 'Wiederholungen';
  const current = app.entries[app.today]?.maxTest;
  const [value, setValue] = useState(current ? String(current) : '');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);

  async function save(event: FormEvent) {
    event.preventDefault();
    const v = Number.parseInt(value, 10);
    if (!Number.isFinite(v) || v < 1 || v > 1000) {
      setError('Bitte gib eine Zahl zwischen 1 und 1000 ein.');
      return;
    }
    setBusy(true);
    setError('');
    try {
      await app.setMaxTest(v);
      toast(`Max-Test gespeichert: ${v} am Stück`, 'success');
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Speichern fehlgeschlagen.');
    } finally {
      setBusy(false);
    }
  }

  return (
    <Sheet title="Max-Test" onClose={onClose}>
      <form className="form-stack" onSubmit={save}>
        <p className="sheet-lede">
          Wie viele {exerciseName} schaffst du gerade am Stück? Der Wert zeigt dir im Jahres-Rückblick, wie viel
          stärker du geworden bist.
        </p>
        <label className="field">
          <span className="field-label">Am Stück</span>
          <input
            className="input input-test"
            inputMode="numeric"
            pattern="[0-9]*"
            autoFocus
            value={value}
            onChange={(event) => {
              setValue(event.target.value.replace(/[^0-9]/g, '').slice(0, 4));
              if (error) setError('');
            }}
            placeholder="z. B. 25"
            aria-label="Wiederholungen am Stück"
            data-testid="max-test-input"
          />
        </label>
        {error && (
          <p className="form-error" role="alert">
            {error}
          </p>
        )}
        <button type="submit" className="btn btn-primary btn-block" disabled={busy} data-testid="max-test-save">
          {busy ? 'Wird gespeichert…' : 'Test speichern'}
        </button>
      </form>
    </Sheet>
  );
}
