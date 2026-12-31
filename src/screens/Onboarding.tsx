import { useState, type FormEvent } from 'react';
import { ArrowRight, Clock } from 'lucide-react';
import { useApp } from '../state';
import { CHALLENGE_DEFAULT_START, EXERCISES } from '../shared/logic';
import { Toggle, Wordmark, cx } from '../components/ui';

export function Onboarding() {
  const app = useApp();
  const today = app.today;
  const beforeNewYear = today < CHALLENGE_DEFAULT_START;

  const [displayName, setDisplayName] = useState(app.displayName || '');
  const [exerciseId, setExerciseId] = useState('pushups');
  const [customExercise, setCustomExercise] = useState('');
  const [startChoice, setStartChoice] = useState<'newyear' | 'today'>(beforeNewYear ? 'newyear' : 'today');
  const [proofMode, setProofMode] = useState(true);
  const [reminderEnabled, setReminderEnabled] = useState(true);
  const [reminderTime, setReminderTime] = useState('19:00');
  const [error, setError] = useState('');

  const startDate = beforeNewYear && startChoice === 'newyear' ? CHALLENGE_DEFAULT_START : today;
  const activeExercise = EXERCISES.find((e) => e.id === exerciseId) ?? EXERCISES[0];

  function submit(event: FormEvent) {
    event.preventDefault();
    const name = displayName.trim();
    if (!name) {
      setError('Bitte gib deinen Namen ein.');
      return;
    }
    if (exerciseId === 'custom' && !customExercise.trim()) {
      setError('Bitte gib deine eigene Übung ein.');
      return;
    }
    app.startChallenge({
      displayName: name,
      exerciseId,
      customExercise,
      startDate,
      proofMode,
      reminderEnabled,
      reminderTime,
    });
  }

  return (
    <main className="onboard">
      <div className="onboard-inner">
        <header className="onboard-top">
          <Wordmark />
          <span className="quiet-tag">Open Source</span>
        </header>

        <section className="onboard-hero">
          <p className="eyebrow">Deine Jahres-Challenge</p>
          <h1 className="display">
            Jeden Tag
            <br />
            eins mehr.
          </h1>
          <p className="lede">
            Tag 1: 1 Liegestütz. Tag 2: 2. Und so weiter bis Tag 365. Ein Jahr, eine Zahl pro Tag.
          </p>
          <div className="rule-strip" aria-hidden="true">
            <span className="rule-day">
              <span className="rule-num">1</span>
              <span className="rule-label">Tag 1</span>
            </span>
            <span className="rule-line">
              <span className="rule-dot" />
            </span>
            <span className="rule-day">
              <span className="rule-num">365</span>
              <span className="rule-label">Tag 365</span>
            </span>
          </div>
        </section>

        <form className="glass onboard-form" onSubmit={submit} noValidate>
          <label className="field">
            <span className="field-label">Dein Name</span>
            <input
              className="input"
              value={displayName}
              onChange={(event) => {
                setDisplayName(event.target.value);
                if (error) setError('');
              }}
              placeholder="So steht er auf deiner Karte"
              maxLength={30}
              autoComplete="name"
              name="name"
            />
          </label>

          <fieldset className="field">
            <legend className="field-label">Übung</legend>
            <div className="chip-row" role="group" aria-label="Übung wählen">
              {EXERCISES.map((exercise) => (
                <button
                  key={exercise.id}
                  type="button"
                  className={cx('chip', exerciseId === exercise.id && 'is-active')}
                  aria-pressed={exerciseId === exercise.id}
                  onClick={() => {
                    setExerciseId(exercise.id);
                    if (error) setError('');
                  }}
                >
                  {exercise.id === 'custom' ? 'Eigene' : exercise.name}
                </button>
              ))}
            </div>
            {exerciseId === 'custom' && (
              <input
                className="input input-sub"
                value={customExercise}
                onChange={(event) => setCustomExercise(event.target.value)}
                placeholder="z. B. Bankdrücken"
                maxLength={30}
                aria-label="Eigene Übung"
              />
            )}
            <p className="field-hint">Standard ist Liegestütze. Die Übung gilt für das ganze Jahr.</p>
          </fieldset>

          <fieldset className="field">
            <legend className="field-label">Start</legend>
            {beforeNewYear ? (
              <div className="segmented" role="group" aria-label="Startdatum wählen">
                <button
                  type="button"
                  className={cx('segment', startChoice === 'newyear' && 'is-active')}
                  aria-pressed={startChoice === 'newyear'}
                  onClick={() => setStartChoice('newyear')}
                >
                  1. Januar 2027
                </button>
                <button
                  type="button"
                  className={cx('segment', startChoice === 'today' && 'is-active')}
                  aria-pressed={startChoice === 'today'}
                  onClick={() => setStartChoice('today')}
                >
                  Heute starten
                </button>
              </div>
            ) : (
              <p className="field-static">Heute · Tag 1</p>
            )}
            <p className="field-hint">
              {startDate === CHALLENGE_DEFAULT_START
                ? '365 Tage bis zum 31. Dezember 2027.'
                : 'Dein Jahr beginnt heute mit Tag 1.'}
            </p>
          </fieldset>

          <div className="setting-row">
            <div className="setting-copy">
              <div className="setting-title">Video-Beweis mit KI</div>
              <p className="setting-desc">
                Kurzer Clip pro Tag, 4–15 Sekunden. Die KI zählt deine Wiederholungen direkt auf dem Gerät.
                Abschalten = Vertrauensmodus.
              </p>
            </div>
            <Toggle checked={proofMode} onChange={setProofMode} label="Video-Beweis mit KI" />
          </div>

          <div className="setting-row">
            <div className="setting-copy">
              <div className="setting-title">Tägliche Erinnerung</div>
              <p className="setting-desc">Eine ruhige Erinnerung zur Uhrzeit deiner Wahl.</p>
            </div>
            <Toggle checked={reminderEnabled} onChange={setReminderEnabled} label="Tägliche Erinnerung" />
          </div>

          {reminderEnabled && (
            <label className="field field-inline">
              <span className="field-label">
                <Clock size={14} strokeWidth={1.75} aria-hidden="true" /> Uhrzeit
              </span>
              <input
                className="input input-time"
                type="time"
                value={reminderTime}
                onChange={(event) => setReminderTime(event.target.value)}
                aria-label="Erinnerungszeit"
              />
            </label>
          )}

          {error && (
            <p className="form-error" role="alert">
              {error}
            </p>
          )}

          <button type="submit" className="btn btn-primary btn-block" data-testid="start-challenge">
            Challenge starten
            <ArrowRight size={18} strokeWidth={1.75} aria-hidden="true" />
          </button>
          <p className="form-foot">
            {activeExercise.aiMode === 'elbow'
              ? 'Die KI erkennt Knie- und Armwinkel. Film dich so, dass Oberkörper und Arme sichtbar sind.'
              : 'Die KI erkennt deine Kniebeuge über den Knie- und Hüftwinkel. Film dich von der Seite.'}{' '}
            Allein trainieren geht sofort und offline. Für Freunde legst du später ein Konto an.
          </p>
        </form>
      </div>
    </main>
  );
}
