<p align="center"><img src="docs/banner.svg" width="100%" alt="Open Push-Up – Jeden Tag eins mehr."></p>

<h1 align="center">Open Push-Up</h1>

<p align="center">
  <strong>Jeden Tag eins mehr.</strong><br>
  Tag 1: 1 Liegestütz. Tag 2: 2. Bis Tag 365: 365. Eine Jahres-Challenge für Android – allein und offline oder mit Freunden.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Plattform-Android_8+-3DDC84?style=for-the-badge&logo=android&logoColor=white" alt="Plattform: Android 8+">
  <img src="https://img.shields.io/badge/Sprache-Deutsch-C8F560?style=for-the-badge" alt="Sprache: Deutsch">
  <img src="https://img.shields.io/badge/Lizenz-MIT-C8F560?style=for-the-badge" alt="Lizenz: MIT">
  <img src="https://img.shields.io/badge/Preis-Kostenlos-C8F560?style=for-the-badge" alt="Preis: kostenlos">
</p>

<p align="center">
  <a href="../../releases/latest"><img src="https://img.shields.io/badge/APK_herunterladen-Releases-C8F560?style=for-the-badge&logo=github&logoColor=black" alt="APK herunterladen"></a>
</p>

---

Open Push-Up ist eine schlanke Android-App für eine einfache Regel: Am Tag X machst du X Wiederholungen. Die App zählt mit, hält deine Serie und zeigt dir am Ende des Jahres, was du geschafft hast. Standardmäßig sind das Liegestütze; du kannst aber auch Knie-Liegestütze, Klimmzüge, Dips, Kniebeugen oder eine eigene Übung wählen.

Wer will, schaltet den **Video-Beweis mit KI** ein: Ein kurzer Clip von 4–15 Sekunden wird direkt auf dem Handy ausgewertet. Das Modell zählt die Wiederholungen, die App lehnt doppelte Videos ab und der Tag zählt erst nach bestandener Prüfung. Wer das nicht möchte, trainiert im **Vertrauensmodus** – ohne Kamera, ohne Clip.

Allein trainieren funktioniert komplett offline und ohne Konto. Für Bestenliste, Anstupser und die Prüfseite deiner Beweis-Karte meldest du dich an – mit **Google** oder **GitHub**. Die Anmeldung mit E-Mail und Passwort gibt es auch, sie ist aber hinter „Mit E-Mail anmelden“ versteckt. Open Push-Up ist Open Source, kostenlos, ohne Werbung, ohne Tracking und ohne Abos.

**Neu in Version 2.0:** Die App und der Server sind komplett in **Rust** geschrieben (Oberfläche als WebAssembly). Dazu kommen die Anmeldung mit Google und GitHub, Etappenziele, 20 Abzeichen, der Max-Test-Verlauf und drei neue Widgets.

**Neu in Version 2.2:** Mehr als das Tagesziel eintragen (die zusätzlichen Wiederholungen zählen zur Jahressumme; mit KI-Beweis per kurzem Zusatz-Video) und die Jahressumme zeigt alle wirklich gemachten Wiederholungen.

**Neu in Version 2.1:** Der Server läuft auch auf **Cloudflare Workers** mit D1-Datenbank (siehe „Server auf Cloudflare Workers (D1)“). Die App selbst bleibt unverändert.

## Funktionen

| | |
| --- | --- |
| **Jeden Tag eins mehr** | Tag X verlangt X Wiederholungen – von 1 bis 365. Mit Satzvorschlag, Pausen-Timer (60 s), Schnelleintrag (+1/+5/+10) und Rückgängig-Funktion. |
| **Anmeldung wie bei Profi-Apps** | Große Knöpfe für **Google** und **GitHub** (OAuth 2.0). Darunter steht nur „Mit E-Mail anmelden“ – erst nach Antippen erscheinen die Felder für E-Mail, @Name und Passwort. |
| **Video-Beweis mit KI** | MediaPipe Pose Landmarker Lite (Apache-2.0) läuft auf dem Gerät und zählt die Wiederholungen anhand von Ellbogen- bzw. Kniewinkel. Mindestens 3 Wiederholungen, Clip 4–15 s. Videos bleiben auf dem Handy. |
| **Doppelte Videos erkannt** | Jeder Clip wird über einen Hash und einen Fingerabdruck aus mehreren Bild-Frames geprüft. Exakte Kopien und ähnliche Videos werden abgelehnt – auf dem Server global, im lokalen Modus auf dem Gerät. |
| **Vertrauensmodus** | Der Videobeweis lässt sich im Profil jederzeit abschalten. Dann zählt der Tag ohne Clip, und die Beweis-Karte zeigt „Vertrauensmodus“. |
| **Joker & Nachholen** | Ein Joker pro Kalendermonat hält die Serie und überspringt das Tagesziel. Offene Wiederholungen verpasster Tage bleiben als Nachhol-Schuld bestehen und kommen zu den Folgetagen dazu. |
| **Etappenziele** | Auf der Heute-Ansicht zeigt eine Karte die nächste Etappe (Tag 7, 14, 30, 50, 100, 150, 200, 250, 300, 365) mit Fortschritt und einer Leiste aller Etappen. |
| **Jahreskarte** | Heatmap über alle Monate, Tage erledigt, längste und aktuelle Serie, Joker, offene Tage, bester Monat und Wiederholungen pro Monat. |
| **Abzeichen** | 20 Abzeichen für Serien, Wiederholungen, Beweise, Max-Tests und besondere Tage – erreichte sind farbig, offene zeigen ihren Fortschritt. |
| **Max-Test-Verlauf** | Trag an Tag 1, 100, 200 und 365 ein, wie viele Wiederholungen du am Stück schaffst. Eine Kurve zeigt alle Werte mit Zuwachs; der Rückblick vergleicht Anfang und Ende. |
| **Jahres-Rückblick** | Sechs Wrapped-artige Karten: Gesamtzahl, Serie, stärkster Monat, Max-Test-Vergleich, KI-Nachweis und Beweis-Karte. |
| **Beweis-Karte** | Als PNG (1080 × 680) zum Teilen. Mit Konto enthält sie einen QR-Code zur öffentlichen Prüfseite (`/c/<token>`), ohne Konto bleibt sie lokal. |
| **Freunde** | Bestenliste der Woche, Freundesanfragen, Anstupser (ein Anstupser pro Freund und Tag) und eine Detailansicht mit den letzten 14 Tagen. Ein Konto ist nur hierfür nötig. |
| **Vier Widgets** | Für den Android-Homescreen: **Tagesziel** (4×2) mit Ring und Fortschritt, **Kompakt** (2×1) mit Zahl und Serie, **Serie** (2×2) mit aktueller und längster Serie, **Jahr** (3×2) mit Gesamtzahl, erledigten Tagen und Joker-Tagen. Alle öffnen beim Tippen die App. |
| **Erinnerung** | Tägliche lokale Erinnerung zur Wunschzeit (Standard 19:00). |
| **Dunkles Glas-Design** | Graphit, Glas-Karten, Limette als Akzent, Manrope. Große Tagesring-Zahl als zentrales Element. |

## Screenshots

<table>
  <tr>
    <td align="center" width="33%"><img src="docs/01-heute.jpg" width="100%" alt="Heute-Ansicht mit Tagesring, Satzvorschlag und Videobeweis-Karte"></td>
    <td align="center" width="33%"><img src="docs/02-jahr.jpg" width="100%" alt="Jahreskarte mit Heatmap und Monatsbalken"></td>
    <td align="center" width="33%"><img src="docs/03-rueckblick.jpg" width="100%" alt="Jahres-Rückblick mit Max-Test-Vergleich"></td>
  </tr>
  <tr>
    <td align="center"><sub><strong>Heute</strong> – Tagesziel, Sätze, Videobeweis</sub></td>
    <td align="center"><sub><strong>Jahr</strong> – Jahreskarte und Statistik</sub></td>
    <td align="center"><sub><strong>Rückblick</strong> – Max-Test-Vergleich</sub></td>
  </tr>
</table>

## Download

Die App gibt es **nur unter [Releases](../../releases/latest)** – nicht im Play Store. Jede APK wird von GitHub Actions aus diesem Quellcode gebaut (Workflow `.github/workflows/release.yml`) und an das jeweilige Release gehängt.

1. Öffne das [neueste Release](../../releases/latest) und lade die Datei `OpenPushUp-*.apk` herunter.
2. Öffne die APK auf deinem Android-Handy (Android 8.0 oder neuer).
3. Erlaube die Installation aus dieser Quelle, falls Android danach fragt.
4. Starte Open Push-Up, trage deinen Namen ein und wähle Übung, Startdatum, Videobeweis und Erinnerung.

> Die APK ist mit dem Android-Debug-Schlüssel signiert, weil sie automatisch gebaut wird. Sie ist direkt installierbar, aber nicht für den Play Store gedacht. Updates installierst du dir einfach über die neue APK.

## Technik

- **Alles in Rust:** Ein Cargo-Workspace mit vier Crates:
  - `shared/` (`opu-core`) – die Regeln: Serie, Joker, Nachhol-Schuld, Beweis-Regeln, Wochenwerte, Abzeichen, Etappenziele, Max-Test-Reihen und Statistiken.
  - `server/` (`opu-server`) – axum 8 mit SQLite (rusqlite, eine Datei), HMAC-Tokens, scrypt-Passwörter, OAuth für Google und GitHub, liefert API, Prüfseite und gebaute Web-App aus (Self-Hosting).
  - `worker/` (`opu-worker`) – derselbe Server für **Cloudflare Workers** mit D1-Datenbank (workers-rs). Beantwortet `/api/*`; die gebaute Web-App liefert Cloudflare als statische Website aus `dist/` aus.
  - `frontend/` (`opu-web`) – die Oberfläche mit **Leptos 0.8** (CSR), kompiliert per **wasm-pack** nach WebAssembly.
- **Schmale JS-Brücke:** `web/main.ts` und `web/proof.ts` verbinden die Rust-Oberfläche mit Browser-Schnittstellen (localStorage, Aufnahme, MediaPipe, Capacitor, Teilen). Die Wiederholungen zählt Rust (`frontend/src/reps.rs`); MediaPipe Pose Landmarker Lite (Apache-2.0) liefert nur die Gelenkpunkte. WASM und Modell werden per `scripts/prepare-model.mjs` geladen und mit der App gebündelt. Kein Video verlässt das Gerät.
- **Android:** Capacitor 9 (`de.openpushup.app`, minSdk 26, targetSdk 37), Manrope als lokale Schrift. Widgets und OAuth-Rücksprung sind kleine Java-Ergänzungen in `native/android/`.
- **Tests:** `cargo test -p opu-core -p opu-server` prüft Regeln, API und den OAuth-Ablauf mit Mock-Anbietern.
- **Prüfung der Videos:** `frontend/src/reps.rs` zählt Wiederholungen mit Hysterese über Ellbogen- oder Kniewinkel und verwirft zu kurze/ruckartige Bewegungen. Der Server vergleicht neue Clips mit allen gespeicherten (Hamming-Distanz ≤ 8 Bit gilt als ähnlich).

### API

| Methode | Pfad | Zweck |
| --- | --- | --- |
| `GET` | `/api/auth/providers` | Welche Anmeldewege der Server anbietet (`google`, `github`, `email`) |
| `GET` | `/api/auth/oauth/{provider}/start` | Startet die Anmeldung bei Google oder GitHub |
| `GET` | `/api/auth/oauth/{provider}/callback` | Rücksprung vom Anbieter, leitet mit Code an die App zurück |
| `POST` | `/api/auth/oauth/exchange` | Tauscht den Code gegen Token und übernimmt den lokalen Fortschritt |
| `POST` | `/api/auth/register`, `/api/auth/login` | Konto mit E-Mail anlegen oder anmelden |
| `GET` | `/api/state` | Konto, Challenge, Einträge, Anstupser |
| `PUT` | `/api/challenge`, `/api/profile` | Einstellungen, Übung, Videobeweis, Erinnerung, Namen ändern |
| `PUT` | `/api/entries/{date}` | Wiederholungen, Sätze und Max-Test des Tages speichern |
| `POST` | `/api/proofs` | KI-Beweis speichern (prüft Hash und Fingerabdruck) |
| `GET/POST` | `/api/friends`, `/api/friends/request`, `/api/friends/respond`, `/api/friends/{id}`, `/api/friends/{id}/nudge`, `/api/nudges/seen` | Freunde, Anfragen, Bestenliste, Details, Anstupser |
| `POST` | `/api/card/publish` | Beweis-Karte veröffentlichen, liefert Snapshot und QR-Pfad |
| `GET` | `/api/public/card/{token}` | Öffentlicher Karten-Snapshot für die Prüfseite |
| `GET` | `/api/health` | Health-Check |

Die App schickt das lokale Datum als Header `X-Local-Date` mit (für Zeitreisen in der Vorschau). In der Android-App ist das echte Datum aktiv.

### Anmeldung mit Google und GitHub einrichten

Die Knöpfe sind immer sichtbar. Stehen die Zugangsdaten nicht in der Umgebung des Servers, meldet die App „Google ist auf diesem Server noch nicht eingerichtet“. Zum Aktivieren legst du zwei OAuth-Apps an und setzt diese Variablen:

| Variable | Bedeutung |
| --- | --- |
| `PUBLIC_URL` | Öffentliche Adresse des Servers, z. B. `https://pushup.example.com` (ohne Schrägstrich am Ende) |
| `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET` | OAuth-Client von Google Cloud |
| `GITHUB_CLIENT_ID`, `GITHUB_CLIENT_SECRET` | OAuth-App von GitHub |
| `ALLOWED_ORIGINS` | Optional: erlaubte Web-Quellen, mit Komma getrennt |
| `PORT`, `DATA_DIR`, `OPU_DIST_DIR` | Port (Standard 3001), Datenordner (Standard `server/data`), Ordner der Web-App (Standard `dist`) |

**Google:** In der Google Cloud Console → *APIs & Services* → *Credentials* → *OAuth-Client-ID erstellen* → Typ **Webanwendung**. Als autorisierte Weiterleitungs-URI eintragen: `{PUBLIC_URL}/api/auth/oauth/google/callback`. Die Client-ID und das Client-Secret in die beiden Variablen kopieren.

**GitHub:** GitHub → *Settings* → *Developer settings* → *OAuth Apps* → *New OAuth App*. Als **Authorization callback URL** eintragen: `{PUBLIC_URL}/api/auth/oauth/github/callback`. Danach eine Client-ID erzeugen, ein Client-Secret anlegen und beides setzen.

**Android-App:** Der Rücksprung nutzt das URL-Schema `de.openpushup.app://oauth-callback`. Das ist im Server bereits erlaubt und im Android-Manifest eingetragen; in der Android-App öffnet sich die Anmeldung in einem sicheren Browser-Tab (Custom Tab) und kehrt danach automatisch zur App zurück. Für die Web-Vorschau reicht die Adresse des Servers als Weiterleitung.

### Server auf Cloudflare Workers (D1)

Der Server läuft auch komplett auf **Cloudflare Workers**: `worker/` (`opu-worker`, Rust mit workers-rs) bietet dieselbe API wie `server/`, die Daten liegen in einer **D1**-Datenbank (SQLite). Cloudflare liefert außerdem die gebaute Web-App aus `dist/` als statische Website aus; nur `/api/*` landet beim Worker (siehe `wrangler.jsonc`). Wer selbst hosten will, kann `server/` (axum + SQLite-Datei) weiter nutzen.

Einmalig einrichten (für Cloudflare zusätzlich nötig: `cargo install worker-build --locked`):

1. `npm ci` und bei Cloudflare anmelden: `npx wrangler login`
2. Datenbank anlegen: `npx wrangler d1 create open-push-up` und die ausgegebene `database_id` in `wrangler.jsonc` eintragen.
3. Schema anwenden: `npm run cf:migrate`
4. Geheimnis setzen: `npx wrangler secret put AUTH_SECRET` (z. B. `openssl rand -hex 32`). Optional für Google/GitHub: `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET`, `GITHUB_CLIENT_ID`, `GITHUB_CLIENT_SECRET`.
5. Veröffentlichen: `npm run cf:deploy` (baut Web-App und Worker und lädt beides hoch).

Die Adresse ist danach `https://open-push-up.<deine-subdomain>.workers.dev`. Trage sie in `wrangler.jsonc` als `"vars": { "PUBLIC_URL": "https://…" }` ein – oder lasse `PUBLIC_URL` weg, dann nimmt der Worker die Adresse der jeweiligen Anfrage. Als Weiterleitungs-URI bei Google/GitHub trägst du `{PUBLIC_URL}/api/auth/oauth/google/callback` bzw. `…/github/callback` ein.

**Lokal testen:** `npm run build`, `npm run cf:migrate:local` (lokale D1 unter `.wrangler/state/`), optional `.dev.vars` mit `AUTH_SECRET=…` und OAuth-Zugangsdaten anlegen, dann `npm run cf:dev` starten → http://localhost:8787. Ohne `.dev.vars` nutzt der lokale Worker einen festen Entwicklungsschlüssel für Tokens.

**App:** Wird die Web-App vom Worker ausgeliefert, nutzt sie automatisch denselben Ursprung als Server. In der Android-App trägst du die Worker-Adresse unter **Profil → Server & App** ein. Für fest eingebaute APK-Releases lege in GitHub unter *Settings → Secrets and variables → Actions → Variables* die Variable `OPU_API_URL` mit der Worker-Adresse an; der Release-Workflow baut sie dann als Standard-Server ein.

> Hinweis: Das Passwort-Hashing (scrypt) braucht mehr CPU-Zeit als die 10 ms pro Aufruf im kostenlosen Workers-Tarif. Für Anmeldung und Registrierung ist deshalb der Tarif **Workers Paid** (5 US-Dollar/Monat) nötig; die D1-Datenbank ist in beiden Tarifen enthalten.

### Projektbaum

```text
open-push-up/
├── .github/workflows/release.yml   # baut die Debug-APK und hängt sie an Releases
├── assets/logo.svg                 # Quelle für App-Icon und Splashscreen
├── docs/                           # Banner und Screenshots für dieses README
├── frontend/                       # Rust-Oberfläche (Leptos, WebAssembly)
│   └── src/                        # app, auth, today, year, friends, profile, wrapped, proof, reps …
├── shared/src/lib.rs               # opu-core: Regeln, Ledger, Abzeichen, Etappenziele, Statistiken
├── server/
│   ├── src/                        # opu-server: API, SQLite, OAuth, Prüfseite, statische Auslieferung
│   └── tests/                      # API- und OAuth-Tests mit Mock-Anbietern
├── worker/                         # Cloudflare-Worker (opu-worker, workers-rs)
│   ├── src/                        # API für Cloudflare Workers + D1
│   └── migrations/                 # D1-Schema (0001_init.sql)
├── wrangler.jsonc                  # Cloudflare-Konfiguration (Worker, D1, Static Assets)
├── native/android/                 # Widgets (4), Plugin, Icons, Manifest-Ergänzungen, Deep-Link
├── public/icon.svg                 # Web-Icon; public/mediapipe/ wird per Skript geladen
├── scripts/
│   ├── prepare-model.mjs           # lädt WASM + pose_landmarker_lite.task
│   └── prepare-android.mjs         # ergänzt das Capacitor-Projekt um Widgets, Rechte & Deep-Link
├── web/                            # Startseite, Styles, schmale JS-Brücke (boot, main, proof)
├── Cargo.toml · Cargo.lock         # Cargo-Workspace (shared, server, frontend, worker)
├── capacitor.config.ts · vite.config.ts · package.json
```

### Selbst bauen

<details>
<summary>Web-App, Server und Tests</summary>

Voraussetzungen: Rust (stable) mit dem Ziel `wasm32-unknown-unknown`, [wasm-pack](https://rustwasm.github.io/wasm-pack/), Node 24.

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-pack          # oder: curl https://rustwasm.github.io/wasm-pack/installer/init.sh -sSf | sh
npm ci
npm run dev                      # Vorschau im Browser (baut WASM, lädt das Pose-Modell)
npm test                         # cargo test: Regeln, API und OAuth
npm run build                    # WASM + Web-App nach dist/
npm start                        # API + gebaute App auf http://localhost:3001 (PORT, DATA_DIR)
```

Der Solo-Modus läuft komplett im Browser bzw. in der WebView. Für Freunde startest du `npm start` (bzw. `cargo run --release -p opu-server`) und trägst in der App unter **Profil → Server & App** deine Server-Adresse ein.

</details>

<details>
<summary>Android-APK lokal bauen</summary>

Voraussetzungen: JDK 21, Android SDK mit `platforms;android-37.0` und `build-tools;37.0.0`, Node 24, Rust mit `wasm32-unknown-unknown` und wasm-pack.

```bash
npm ci
npm run build
npx cap add android          # nur beim ersten Mal; danach: npx cap sync android
npm run android:assets       # erzeugt Launcher-Icons und Splashscreens aus assets/logo.svg
npm run android:prepare      # kopiert Widgets, Plugin, Manifest-Ergänzungen und Deep-Link
cd android && ./gradlew assembleDebug
# APK: android/app/build/outputs/apk/debug/app-debug.apk
```

In der App sind Entwickler-Werkzeuge (Zeitreise, Demo-Daten) nur im Vorschau-Build (`npm run build:preview`) enthalten. Der normale Build und die APK kommen ohne sie.

</details>

## Hinweis

- **Kein Medizinprodukt:** Open Push-Up ist ein Trainings-Tracker. Höre auf deinen Körper und passe die Übung an, wenn etwas weh tut.
- **KI-Grenzen:** Die Pose-Erkennung braucht gutes Licht und freie Sicht auf Körper und Arme. Bei ungünstigen Winkeln kann sie Wiederholungen übersehen oder falsch zählen. Deshalb gibt es den Vertrauensmodus.
- **Video-Beweis:** Videos werden ausschließlich auf dem Gerät ausgewertet und nie hochgeladen. Nur Zählwert, Dauer, Hash und Fingerabdruck gehen an den Server (bzw. bleiben lokal). Wer den Server selbst betreibt, kann die Rohdaten in `server/data/` einsehen.
- **Server für Freunde:** Die App ist auf `https://dlbs8zsvda-3001.agent37.app` voreingestellt. Das ist ein Demo-Host und kein dauerhaftes Angebot. Für zuverlässige Nutzung betreibst du den Server selbst – auf **Cloudflare Workers** (siehe oben) oder mit `server/` – und änderst die Adresse unter **Profil → Server & App**.
- **Google und GitHub:** Ohne eigene Client-IDs bleiben die beiden Knöpfe sichtbar und erklären, dass der Anbieter auf dem Server noch nicht eingerichtet ist. Die E-Mail-Anmeldung funktioniert immer.
- **Kein Play Store, kein iOS:** Es gibt nur die Android-APK unter Releases.
- **Lizenz:** MIT. Der KI-Baustein MediaPipe Pose Landmarker Lite steht unter Apache-2.0, Manrope unter OFL-1.1. Es werden keine Marken Dritter verwendet.
