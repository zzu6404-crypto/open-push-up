import { useEffect, useState } from 'react';
import { CalendarDays, Home, RefreshCw, User, Users } from 'lucide-react';
import { AppProvider, useApp } from './state';
import { ToastProvider } from './components/Toast';
import { Spinner, Wordmark, cx } from './components/ui';
import { Onboarding } from './screens/Onboarding';
import { TodayScreen } from './screens/TodayScreen';
import { YearScreen } from './screens/YearScreen';
import { FriendsScreen } from './screens/FriendsScreen';
import { ProfileScreen } from './screens/ProfileScreen';
import { WrappedOverlay } from './components/WrappedOverlay';
import { CardOverlay } from './components/CardOverlay';
import { PublicCardPage } from './components/PublicCardPage';

type Tab = 'today' | 'year' | 'friends' | 'profile';

const TABS: { id: Tab; label: string; Icon: typeof Home }[] = [
  { id: 'today', label: 'Heute', Icon: Home },
  { id: 'year', label: 'Jahr', Icon: CalendarDays },
  { id: 'friends', label: 'Freunde', Icon: Users },
  { id: 'profile', label: 'Profil', Icon: User },
];

function publicToken(): string | null {
  const match = window.location.pathname.match(/^\/c\/([^/]+)\/?$/);
  return match ? decodeURIComponent(match[1]) : null;
}

export default function App() {
  const token = publicToken();
  if (token) {
    return (
      <ToastProvider>
        <PublicCardPage token={token} />
      </ToastProvider>
    );
  }
  return (
    <ToastProvider>
      <AppProvider>
        <Shell />
      </AppProvider>
    </ToastProvider>
  );
}

function Shell() {
  const app = useApp();
  const [tab, setTab] = useState<Tab>('today');
  const [overlay, setOverlay] = useState<'wrapped' | 'card' | null>(null);

  useEffect(() => {
    window.scrollTo({ top: 0 });
  }, [tab]);

  if (app.mode === 'loading') {
    return (
      <div className="boot">
        <Wordmark />
        <Spinner label="Einen Moment …" />
      </div>
    );
  }

  if (app.bootError) {
    return (
      <div className="boot-screen">
        <div className="glass boot-card">
          <Wordmark />
          <h1 className="boot-title">Server nicht erreichbar</h1>
          <p className="sheet-lede">{app.bootError}</p>
          <p className="sheet-lede">
            Dein Konto liegt auf dem Server. Ohne Verbindung kommst du nicht an deinen Stand. Du kannst es noch
            einmal versuchen oder dich abmelden und lokal weitertrainieren.
          </p>
          <button type="button" className="btn btn-primary btn-block" onClick={() => void app.retryBoot()} data-testid="boot-retry">
            <RefreshCw size={17} strokeWidth={1.75} aria-hidden="true" /> Erneut versuchen
          </button>
          <button type="button" className="btn btn-quiet btn-block" onClick={() => app.logout()}>
            Abmelden &amp; lokal starten
          </button>
        </div>
      </div>
    );
  }

  if (app.mode === 'onboarding' || !app.challenge || !app.ledger) {
    return <Onboarding />;
  }

  return (
    <div className="app-shell">
      <div className="app-bg" aria-hidden="true" />
      <main className="app-main">
        {tab === 'today' && (
          <TodayScreen onOpenWrapped={() => setOverlay('wrapped')} onOpenCard={() => setOverlay('card')} />
        )}
        {tab === 'year' && (
          <YearScreen onOpenWrapped={() => setOverlay('wrapped')} onOpenCard={() => setOverlay('card')} />
        )}
        {tab === 'friends' && <FriendsScreen />}
        {tab === 'profile' && <ProfileScreen />}
      </main>

      <nav className="bottom-nav" aria-label="Hauptnavigation">
        {TABS.map(({ id, label, Icon }) => (
          <button
            key={id}
            type="button"
            className={cx('nav-item', tab === id && 'is-active')}
            aria-current={tab === id ? 'page' : undefined}
            onClick={() => setTab(id)}
            data-testid={`tab-${id}`}
          >
            <Icon size={21} strokeWidth={1.75} aria-hidden="true" />
            <span>{label}</span>
          </button>
        ))}
      </nav>

      {overlay === 'wrapped' && (
        <WrappedOverlay onClose={() => setOverlay(null)} onOpenCard={() => setOverlay('card')} />
      )}
      {overlay === 'card' && <CardOverlay onClose={() => setOverlay(null)} />}
    </div>
  );
}
