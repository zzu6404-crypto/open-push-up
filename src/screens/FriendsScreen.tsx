import { useState, type FormEvent } from 'react';
import { Check, Copy, Hand, UserPlus, Users } from 'lucide-react';
import { useApp } from '../state';
import { useToast } from '../components/Toast';
import { Avatar, Sheet, cx } from '../components/ui';
import { AuthSheet } from '../components/AuthSheet';
import { formatNumber, type DayStatus, type FriendSummary } from '../shared/logic';

export function FriendsScreen() {
  const app = useApp();
  const toast = useToast();
  const [authMode, setAuthMode] = useState<'login' | 'register' | null>(null);
  const [addInput, setAddInput] = useState('');
  const [adding, setAdding] = useState(false);
  const [responding, setResponding] = useState<number | null>(null);
  const [nudgingId, setNudgingId] = useState<number | null>(null);
  const [detailId, setDetailId] = useState<number | null>(null);

  const friends = app.friends;
  const sentToday = friends?.sentToday ?? [];

  async function copyHandle() {
    if (!app.user) return;
    const text = `Trainier mit mir bei Open Push-Up: @${app.user.username}`;
    try {
      await navigator.clipboard.writeText(text);
      toast('Einladung kopiert', 'success');
    } catch {
      toast(`Dein @Name: @${app.user.username}`);
    }
  }

  async function handleAdd(event: FormEvent) {
    event.preventDefault();
    const username = addInput.trim();
    if (!username) return;
    setAdding(true);
    try {
      const res = await app.addFriend(username);
      toast(res.status === 'accepted' ? 'Ihr seid jetzt Freunde' : 'Anfrage gesendet', 'success');
      setAddInput('');
    } catch (err) {
      toast(err instanceof Error ? err.message : 'Anfrage fehlgeschlagen.', 'error');
    } finally {
      setAdding(false);
    }
  }

  async function handleRespond(id: number, accept: boolean) {
    setResponding(id);
    try {
      await app.respondRequest(id, accept);
      toast(accept ? 'Freund hinzugefügt' : 'Anfrage abgelehnt');
    } catch (err) {
      toast(err instanceof Error ? err.message : 'Das hat nicht geklappt.', 'error');
    } finally {
      setResponding(null);
    }
  }

  async function handleNudge(friendId: number) {
    setNudgingId(friendId);
    try {
      await app.nudge(friendId);
      toast('Angestupst', 'success');
    } catch (err) {
      toast(err instanceof Error ? err.message : 'Anstupsen fehlgeschlagen.', 'error');
    } finally {
      setNudgingId(null);
    }
  }

  const friendList = friends?.friends ?? [];
  const incoming = friends?.incoming ?? [];
  const outgoing = friends?.outgoing ?? [];
  const detailFriend = detailId != null ? friendList.find((f) => f.id === detailId) ?? null : null;

  if (app.mode !== 'account') {
    return (
      <div className="screen">
        <header className="screen-head">
          <div>
            <h1 className="screen-title">Freunde</h1>
            <p className="screen-sub">Gemeinsam dranbleiben</p>
          </div>
        </header>
        <section className="glass friends-intro">
          <div className="friends-art" aria-hidden="true">
            <Users size={34} strokeWidth={1.5} />
          </div>
          <h2 className="intro-title">Allein trainieren. Oder mit Freunden.</h2>
          <p className="sheet-lede">
            Mit Konto siehst du, wie weit deine Freunde sind, wer diese Woche vorn liegt und kannst sie anstupsen.
            Dein Fortschritt von diesem Gerät wird übernommen.
          </p>
          <button type="button" className="btn btn-primary btn-block" onClick={() => setAuthMode('register')} data-testid="friends-register">
            Konto erstellen
          </button>
          <button type="button" className="btn btn-glass btn-block" onClick={() => setAuthMode('login')} data-testid="friends-login">
            Anmelden
          </button>
        </section>
        <p className="fineprint">Ohne Konto bleibt alles lokal und offline. Nichts wird hochgeladen.</p>
        {authMode && <AuthSheet initialMode={authMode} onClose={() => setAuthMode(null)} />}
      </div>
    );
  }

  const me = app.meSummary;
  type Row = { key: string; self: boolean; id: number | null; name: string; username: string; summary: FriendSummary | null };
  const rows: Row[] = [
    {
      key: 'me',
      self: true,
      id: null,
      name: app.displayName,
      username: app.user?.username ?? '',
      summary: me,
    },
    ...friendList.map((f) => ({
      key: `f${f.id}`,
      self: false,
      id: f.id,
      name: f.displayName,
      username: f.username,
      summary: f.summary,
    })),
  ];
  const ratio = (s: FriendSummary | null) => (s && s.weekElapsed > 0 ? s.weekDone / s.weekElapsed : -1);
  rows.sort((a, b) => {
    const ra = ratio(a.summary);
    const rb = ratio(b.summary);
    if (rb !== ra) return rb - ra;
    const da = a.summary?.daysDone ?? -1;
    const db = b.summary?.daysDone ?? -1;
    if (db !== da) return db - da;
    return a.name.localeCompare(b.name, 'de');
  });

  return (
    <div className="screen">
      <header className="screen-head">
        <div>
          <h1 className="screen-title">Freunde</h1>
          <p className="screen-sub">Diese Woche · erledigte Tage</p>
        </div>
      </header>

      <section className="glass me-card">
        <Avatar name={app.displayName} size={48} />
        <div className="me-copy">
          <div className="me-name">{app.displayName}</div>
          <div className="me-handle">@{app.user?.username}</div>
        </div>
        <button type="button" className="btn btn-glass btn-small" onClick={() => void copyHandle()} aria-label="Einladung kopieren">
          <Copy size={15} strokeWidth={1.75} aria-hidden="true" /> Einladen
        </button>
      </section>

      {incoming.length > 0 && (
        <section className="glass request-card">
          <h2 className="card-title">Anfragen</h2>
          {incoming.map((req) => (
            <div className="request-row" key={req.requestId}>
              <Avatar name={req.displayName} size={36} />
              <div className="request-copy">
                <div className="request-name">{req.displayName}</div>
                <div className="request-handle">@{req.username}</div>
              </div>
              <button
                type="button"
                className="btn btn-primary btn-small"
                onClick={() => void handleRespond(req.requestId, true)}
                disabled={responding === req.requestId}
                data-testid={`accept-${req.username}`}
              >
                Annehmen
              </button>
              <button
                type="button"
                className="btn-quiet btn-small"
                onClick={() => void handleRespond(req.requestId, false)}
                disabled={responding === req.requestId}
              >
                Ablehnen
              </button>
            </div>
          ))}
        </section>
      )}

      <form className="add-friend" onSubmit={handleAdd} noValidate>
        <div className="input-wrap add-friend-input">
          <span className="input-prefix" aria-hidden="true">@</span>
          <input
            className="input input-with-prefix"
            autoCapitalize="none"
            autoCorrect="off"
            spellCheck={false}
            value={addInput}
            onChange={(event) => setAddInput(event.target.value.toLowerCase().replace(/[^a-z0-9_]/g, '').slice(0, 20))}
            placeholder="name eines Freundes"
            aria-label="Name des Freundes"
            data-testid="friend-input"
          />
        </div>
        <button type="submit" className="btn btn-glass add-friend-btn" disabled={adding || !addInput.trim()} data-testid="friend-add">
          <UserPlus size={17} strokeWidth={1.75} aria-hidden="true" />
          {adding ? '…' : 'Anfragen'}
        </button>
      </form>

      {outgoing.length > 0 && (
        <p className="outgoing-line">
          Wartet auf Antwort: {outgoing.map((o, i) => `${i > 0 ? ', ' : ''}@${o.username}`).join('')}
        </p>
      )}

      {app.friendsError && (
        <p className="form-error form-error-card" role="alert">
          {app.friendsError}
        </p>
      )}

      {friendList.length === 0 ? (
        <section className="glass empty-card">
          <h2 className="card-title">Noch keine Freunde</h2>
          <p className="sheet-lede">
            Teile deinen @Namen <strong>@{app.user?.username}</strong> oder gib oben den @Namen eines Freundes ein.
          </p>
        </section>
      ) : (
        <section className="glass leaderboard" aria-label="Bestenliste dieser Woche">
          <div className="card-head">
            <h2 className="card-title">Diese Woche</h2>
            <span className="card-caption">Tage erledigt</span>
          </div>
          <div className="lb-list">
            {rows.map((row, index) => {
              const s = row.summary;
              const nudged = row.id != null && sentToday.includes(row.id);
              return (
                <div className={cx('lb-row', row.self && 'is-me')} key={row.key} data-testid={`lb-row-${row.username || 'me'}`}>
                  <span className="lb-rank">{index + 1}</span>
                  <Avatar name={row.name} size={36} />
                  <button
                    type="button"
                    className="lb-main"
                    onClick={() => {
                      if (!row.self && row.id != null) setDetailId(row.id);
                    }}
                    disabled={row.self}
                    aria-label={row.self ? 'Du' : `${row.name} öffnen`}
                  >
                    <span className="lb-name">{row.self ? 'Du' : row.name}</span>
                    <span className="lb-sub">
                      {s
                        ? `Jahr ${String(s.percentDays).replace('.', ',')} % · Serie ${s.currentStreak}`
                        : 'Noch kein Stand'}
                    </span>
                  </button>
                  <div className="lb-right">
                    <span className="lb-score">{s ? `${s.weekDone}/${s.weekElapsed}` : '–'}</span>
                    <span className="lb-score-label">Tage</span>
                  </div>
                  {row.self || row.id == null ? (
                    <span className="nudge-slot" aria-hidden="true" />
                  ) : (
                    <button
                      type="button"
                      className={cx('nudge-btn', nudged && 'is-done')}
                      aria-label={nudged ? `${row.name} heute schon angestupst` : `${row.name} anstupsen`}
                      title={nudged ? 'Heute schon angestupst' : 'Anstupsen'}
                      disabled={nudged || nudgingId === row.id}
                      onClick={() => void handleNudge(row.id as number)}
                      data-testid={`nudge-${row.username}`}
                    >
                      {nudged ? <Check size={16} strokeWidth={2} aria-hidden="true" /> : <Hand size={16} strokeWidth={1.75} aria-hidden="true" />}
                    </button>
                  )}
                </div>
              );
            })}
          </div>
          <p className="lb-foot">Tippe auf einen Freund für Details. Ein Tipp auf die Hand stupst an.</p>
        </section>
      )}

      {detailFriend && (
        <FriendDetailSheet
          friend={detailFriend}
          sent={sentToday.includes(detailFriend.id)}
          busy={nudgingId === detailFriend.id}
          onNudge={() => void handleNudge(detailFriend.id)}
          onClose={() => setDetailId(null)}
        />
      )}
    </div>
  );
}

const RECENT_LABEL: Record<DayStatus, string> = {
  done: 'Erledigt',
  joker: 'Joker',
  open: 'Offen',
  pending: 'Heute offen',
  future: 'Kommt noch',
};

function FriendDetailSheet({
  friend,
  sent,
  busy,
  onNudge,
  onClose,
}: {
  friend: { id: number; username: string; displayName: string; summary: FriendSummary | null };
  sent: boolean;
  busy: boolean;
  onNudge: () => void;
  onClose: () => void;
}) {
  const s = friend.summary;
  return (
    <Sheet title="Freund" onClose={onClose}>
      <div className="friend-detail">
        <div className="friend-head">
          <Avatar name={friend.displayName} size={56} />
          <div>
            <div className="friend-name">{friend.displayName}</div>
            <div className="friend-handle">@{friend.username}</div>
          </div>
        </div>
        {s ? (
          <>
            <div className="friend-today">
              <span className={cx('friend-today-dot', s.todayComplete && 'is-done')} aria-hidden="true" />
              {s.ended
                ? 'Jahr abgeschlossen'
                : s.todayComplete
                  ? `Heute erledigt: ${s.todayTarget} ${s.exercise}`
                  : s.dayNumber != null
                    ? `Heute: ${s.todayDone} von ${s.todayTarget} ${s.exercise}`
                    : 'Noch nicht gestartet'}
              {s.todayProofRequired && !s.todayComplete && s.dayNumber != null ? ' · Videobeweis offen' : ''}
            </div>
            <div className="friend-stats">
              <div>
                <span className="summary-num">{s.weekElapsed > 0 ? `${s.weekDone}/${s.weekElapsed}` : '–'}</span>
                <span className="summary-label">Diese Woche</span>
              </div>
              <div>
                <span className="summary-num">{String(s.percentDays).replace('.', ',')} %</span>
                <span className="summary-label">Jahr erledigt</span>
              </div>
              <div>
                <span className="summary-num">{s.currentStreak}</span>
                <span className="summary-label">Serie</span>
              </div>
              <div>
                <span className="summary-num">{formatNumber(s.totalReps)}</span>
                <span className="summary-label">{s.exercise} gesamt</span>
              </div>
              <div>
                <span className="summary-num">{s.verifiedDays}</span>
                <span className="summary-label">Tage KI-belegt</span>
              </div>
              <div>
                <span className="summary-num">{s.longestStreak}</span>
                <span className="summary-label">Längste Serie</span>
              </div>
            </div>
            <div className="recent-block">
              <div className="field-label">Letzte 14 Tage</div>
              <div className="recent-strip" aria-label="Letzte 14 Tage">
                {s.recent.map((d, index) => (
                  <span
                    key={`${d.date}-${index}`}
                    className={`hm-cell hm-${d.status}`}
                    title={`${d.date.slice(8, 10)}.${d.date.slice(5, 7)}. · ${RECENT_LABEL[d.status]}`}
                  />
                ))}
              </div>
            </div>
          </>
        ) : (
          <p className="sheet-lede">Dieser Freund hat noch keine Challenge gestartet.</p>
        )}
        <button
          type="button"
          className="btn btn-primary btn-block"
          onClick={onNudge}
          disabled={sent || busy}
          data-testid="friend-detail-nudge"
        >
          <Hand size={17} strokeWidth={1.75} aria-hidden="true" /> {sent ? 'Heute angestupst' : 'Anstupsen'}
        </button>
        <p className="form-foot">Ein Anstupser pro Freund und Tag. Er erscheint in der App des Freundes.</p>
      </div>
    </Sheet>
  );
}
