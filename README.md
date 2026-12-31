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

Allein trainieren funktioniert komplett offline und ohne Konto. Für Bestenliste, Anstupser und die Prüfseite deiner Beweis-Karte legst du ein Konto an. Open Push-Up ist Open Source, kostenlos, ohne Werbung, ohne Tracking und ohne Abos.

## Funktionen

| | |
| --- | --- |
| **Jeden Tag eins mehr** | Tag X verlangt X Wiederholungen – von 1 bis 365. Mit Satzvorschlag, Pausen-Timer (60 s), Schnelleintrag (+1/+5/+10) und Rückgängig-Funktion. |
| **Video-Beweis mit KI** | MediaPipe Pose Landmarker Lite (Apache-2.0) läuft auf dem Gerät und zählt die Wiederholungen anhand von Ellbogen- bzw. Kniewinkel. Mindestens 3 Wiederholungen, Clip 4–15 s. Videos bleiben auf dem Handy. |
| **Doppelte Videos erkannt** | Jeder Clip wird über einen Hash und einen Fingerabdruck aus mehreren Bild-Frames geprüft. Exakte Kopien und ähnliche Videos werden abgelehnt – auf dem Server global, im lokalen Modus auf dem Gerät. |
| **Vertrauensmodus** | Der Videobeweis lässt sich im Profil jederzeit abschalten. Dann zählt der Tag ohne Clip, und die Beweis-Karte zeigt „Vertrauensmodus“. |
| **Joker & Nachholen** | Ein Joker pro Kalendermonat hält die Serie und überspringt das Tagesziel. Offene Wiederholungen verpasster Tage bleiben als Nachhol-Schuld bestehen und kommen zu den Folgetagen dazu. |
| **Jahreskarte** | Heatmap über alle Monate, Tage erledigt, längste und aktuelle Serie, Joker, offene Tage, bester Monat und Wiederholungen pro Monat. |
| **Jahres-Rückblick** | Sechs Wrapped-artige Karten: Gesamtzahl, Serie, stärkster Monat, Max-Test-Vergleich, KI-Nachweis und Beweis-Karte. |
| **Beweis-Karte** | Als PNG (1080 × 680) zum Teilen. Mit Konto enthält sie einen QR-Code zur öffentlichen Prüfseite (`/c/<token>`), ohne Konto bleibt sie lokal. |
| **Freunde** | Bestenliste der Woche, Freundesanfragen, Anstupser (ein Anstupser pro Freund und Tag) und eine Detailansicht mit den letzten 14 Tagen. Ein Konto ist nur hierfür nötig. |
| **Max-Test** | Trag an Tag 1, 100, 200 und 365 ein, wie viele Wiederholungen du am Stück schaffst. Der Rückblick vergleicht Anfang und Ende. |
| **Widget & Erinnerung** | Android-Widget mit Tagesziel, Fortschritt und Serie sowie eine tägliche lokale Erinnerung zur Wunschzeit. |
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

- **App:** Vite 8, React 19, TypeScript, Capacitor 9 (Android, `de.openpushup.app`, minSdk 26, targetSdk 37), Manrope als lokale Schrift.
- **KI:** [`@mediapipe/tasks-vision`](https://www.npmjs.com/package/@mediapipe/tasks-vision) mit Pose Landmarker Lite (Apache-2.0). WASM und Modell werden per `scripts/prepare-model.mjs` geladen und mit der App gebündelt. Die Analyse läuft in Echtzeit auf dem Gerät; es wird kein Video hochgeladen.
- **Server:** Express 5 mit `node:sqlite` (eine Datei), Tokens per HMAC, Passwörter per scrypt. Liefert die API, die öffentliche Prüfseite und die gebaute Web-App aus. Der Server ist nur für Freunde und die Prüfseite nötig.
- **Regeln an einer Stelle:** `src/shared/logic.ts` enthält Serie, Joker, Nachhol-Schuld, Beweis-Regeln, Wochenwerte, Max-Test und Statistiken. 25 Tests prüfen Logik und API (`npm test`).
- **Prüfung der Videos:** `src/lib/reps.ts` zählt Wiederholungen mit Hysterese über Ellbogen- oder Kniewinkel und verwirft zu kurze/ruckartige Bewegungen. `src/lib/proof.ts` extrahiert Hash und dHash-Fingerabdruck aus 6–12 Frames. Der Server vergleicht neue Clips mit allen gespeicherten (Hamming-Distanz ≤ 8 Bit gilt als ähnlich).

### API

| Methode | Pfad | Zweck |
| --- | --- | --- |
| `POST` | `/api/auth/register`, `/api/auth/login` | Konto anlegen (übernimmt den lokalen Fortschritt) oder anmelden |
| `GET` | `/api/state` | Konto, Challenge, Einträge, Anstupser |
| `PUT` | `/api/challenge`, `/api/profile` | Einstellungen, Übung, Videobeweis, Erinnerung, Namen ändern |
| `PUT` | `/api/entries/:date` | Wiederholungen, Sätze und Max-Test des Tages speichern |
| `POST` | `/api/proofs` | KI-Beweis speichern (prüft Hash und Fingerabdruck) |
| `GET/POST` | `/api/friends`, `/api/friends/request`, `/api/friends/respond`, `/api/friends/:id/nudge`, `/api/nudges/seen` | Freunde, Anfragen, Bestenliste, Anstupser |
| `POST` | `/api/card/publish` | Beweis-Karte veröffentlichen, liefert Snapshot und QR-Pfad |
| `GET` | `/api/public/card/:token` | Öffentlicher Karten-Snapshot für die Prüfseite |
| `GET` | `/api/health` | Health-Check |

Die App schickt das lokale Datum als Header `X-Local-Date` mit (für Zeitreisen in der Vorschau). In der Android-App ist das echte Datum aktiv.

### Projektbaum

```text
open-push-up/
├── .github/workflows/release.yml   # baut die Debug-APK und hängt sie an Releases
├── assets/logo.svg                 # Quelle für App-Icon und Splashscreen
├── docs/                           # Banner und Screenshots für dieses README
├── native/android/                 # Widget, Capacitor-Plugin, Notification-Icon, Manifest-Ergänzungen
├── public/icon.svg                 # Web-Icon; public/mediapipe/ wird per Skript geladen
├── scripts/
│   ├── prepare-model.mjs           # lädt WASM + pose_landmarker_lite.task
│   └── prepare-android.mjs         # ergänzt das Capacitor-Projekt um Widget & Rechte
├── server/index.ts                 # API, SQLite, Prüfseite, statische Auslieferung
├── src/
│   ├── components/                 # Beweis-Sheet, Beweis-Karte, Rückblick, Sheets, UI
│   ├── lib/                        # KI-Prüfung, Rep-Zähler, API, Teilen, Speicher, Widget-Brücke
│   ├── screens/                    # Onboarding, Heute, Jahr, Freunde, Profil
│   ├── shared/logic.ts             # Regeln, Ledger, Statistiken, Typen
│   ├── App.tsx · state.tsx · styles.css
├── tests/                          # Logik- und API-Tests
├── capacitor.config.ts · vite.config.ts · package.json
```

### Selbst bauen

<details>
<summary>Web-App, Server und Tests</summary>

```bash
npm ci
npm run dev        # Vorschau im Browser (lädt vorher das Pose-Modell)
npm test           # 25 Tests für Logik und API
npm run build      # Produktions-Build der Web-App nach dist/
npm start          # API + gebaute App auf http://localhost:3001 (PORT, DATA_DIR)
```

Der Solo-Modus läuft komplett im Browser bzw. in der WebView. Für Freunde startest du `npm start` und trägst in der App unter **Profil → Server & App** deine Server-Adresse ein (oder baust die APK mit `VITE_API_URL`).

</details>

<details>
<summary>Android-APK lokal bauen</summary>

Voraussetzungen: JDK 21, Android SDK mit `platforms;android-37.0` und `build-tools;37.0.0`, Node 24.

```bash
npm ci
npm run build
npx cap add android          # nur beim ersten Mal; danach: npx cap sync android
npm run android:assets       # erzeugt Launcher-Icons und Splashscreens aus assets/logo.svg
npm run android:prepare      # kopiert Widget, Plugin und Manifest-Ergänzungen
cd android && ./gradlew assembleDebug
# APK: android/app/build/outputs/apk/debug/app-debug.apk
```

In der App sind Entwickler-Werkzeuge (Zeitreise, Demo-Daten) nur im Vorschau-Build (`npm run build:preview`) enthalten. Der normale Build und die APK kommen ohne sie.

</details>

## Hinweis

- **Kein Medizinprodukt:** Open Push-Up ist ein Trainings-Tracker. Höre auf deinen Körper und passe die Übung an, wenn etwas weh tut.
- **KI-Grenzen:** Die Pose-Erkennung braucht gutes Licht und freie Sicht auf Körper und Arme. Bei ungünstigen Winkeln kann sie Wiederholungen übersehen oder falsch zählen. Deshalb gibt es den Vertrauensmodus.
- **Video-Beweis:** Videos werden ausschließlich auf dem Gerät ausgewertet und nie hochgeladen. Nur Zählwert, Dauer, Hash und Fingerabdruck gehen an den Server (bzw. bleiben lokal). Wer den Server selbst betreibt, kann die Rohdaten in `server/data/` einsehen.
- **Server für Freunde:** Die App ist auf `https://dlbs8zsvda-3001.agent37.app` voreingestellt. Das ist ein Demo-Host und kein dauerhaftes Angebot. Für zuverlässige Nutzung hostest du `server/index.ts` selbst und änderst die Adresse unter **Profil → Server & App**.
- **Kein Play Store, kein iOS:** Es gibt nur die Android-APK unter Releases.
- **Lizenz:** MIT. Der KI-Baustein MediaPipe Pose Landmarker Lite steht unter Apache-2.0, Manrope unter OFL-1.1. Es werden keine Marken Dritter verwendet.
