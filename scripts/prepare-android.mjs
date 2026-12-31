// Copies the native Android additions (widgets, plugin, notification icon) into the generated
// Capacitor project and patches the manifest (permissions, 4 widget receivers, OAuth deep link,
// launch mode, version). Run after `npx cap add android` / `npx cap sync android`.
import { cpSync, existsSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const androidDir = join(root, 'android');
const nativeDir = join(root, 'native', 'android');
const VERSION_CODE = 2;

if (!existsSync(join(androidDir, 'app', 'src', 'main'))) {
  console.error('[prepare-android] android/ fehlt. Zuerst "npx cap add android" ausführen.');
  process.exit(1);
}

let versionName = '2.0.0';
try {
  const pkg = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8'));
  if (pkg.version) versionName = String(pkg.version);
} catch {
  // package.json unreadable: keep fallback version
}

// 1) Java sources (MainActivity, widget support, 4 widget providers, Capacitor plugin)
cpSync(join(nativeDir, 'java'), join(androidDir, 'app', 'src', 'main', 'java'), {
  recursive: true,
  force: true,
});

// 2) Resources (widget layouts, drawables, notification icon, strings, widget info XMLs)
cpSync(join(nativeDir, 'res'), join(androidDir, 'app', 'src', 'main', 'res'), {
  recursive: true,
  force: true,
});

// 3) Manifest: permissions + widget receivers + deep link + launch mode + version
const manifestPath = join(androidDir, 'app', 'src', 'main', 'AndroidManifest.xml');
let manifest = readFileSync(manifestPath, 'utf8');

if (!manifest.includes('</manifest>')) {
  console.error('[prepare-android] AndroidManifest.xml endet nicht mit </manifest>.');
  process.exit(1);
}

// 3a) Permissions and features
const permissions = [
  ['android.permission.CAMERA', true],
  ['android.permission.POST_NOTIFICATIONS', true],
  ['android.permission.SCHEDULE_EXACT_ALARM', true],
  ['android.permission.RECEIVE_BOOT_COMPLETED', true],
  ['android.permission.VIBRATE', true],
  ['android.hardware.camera', false],
  ['android.hardware.camera.autofocus', false],
];

let permissionBlock = '\n    <!-- Added by scripts/prepare-android.mjs -->\n';
const missing = [];
for (const [name, isPermission] of permissions) {
  if (manifest.includes(`"${name}"`)) continue;
  missing.push(name);
  permissionBlock += isPermission
    ? `    <uses-permission android:name="${name}" />\n`
    : `    <uses-feature android:name="${name}" android:required="false" />\n`;
}
if (missing.length) {
  manifest = manifest.replace('</manifest>', `${permissionBlock}</manifest>`);
}

// 3b) Four home screen widget receivers
const widgets = [
  { name: 'OpenPushUpWidgetProvider', label: 'widget_label_main', info: 'open_push_up_widget_info' },
  {
    name: 'OpenPushUpCompactWidgetProvider',
    label: 'widget_label_compact',
    info: 'open_push_up_compact_widget_info',
  },
  {
    name: 'OpenPushUpStreakWidgetProvider',
    label: 'widget_label_streak',
    info: 'open_push_up_streak_widget_info',
  },
  {
    name: 'OpenPushUpYearWidgetProvider',
    label: 'widget_label_year',
    info: 'open_push_up_year_widget_info',
  },
];

if (!manifest.includes('</application>')) {
  console.error('[prepare-android] AndroidManifest.xml enthält kein </application>.');
  process.exit(1);
}

const addedWidgets = [];
for (const widget of widgets) {
  const nameAttr = `android:name=".${widget.name}"`;
  const receiverRe = new RegExp(`<receiver\\b[^>]*${nameAttr.replace(/[.]/g, '\\.')}[^>]*>`);
  const existing = manifest.match(receiverRe);
  if (existing) {
    // Normalize the label of receivers created by older versions of this script.
    let tag = existing[0];
    if (/android:label="[^"]*"/.test(tag)) {
      tag = tag.replace(/android:label="[^"]*"/, `android:label="@string/${widget.label}"`);
    } else {
      tag = tag.replace(/>$/, `\n            android:label="@string/${widget.label}">`);
    }
    manifest = manifest.replace(existing[0], tag);
    continue;
  }
  const receiver = `
        <!-- Added by scripts/prepare-android.mjs -->
        <receiver
            ${nameAttr}
            android:label="@string/${widget.label}"
            android:exported="true">
            <intent-filter>
                <action android:name="android.appwidget.action.APPWIDGET_UPDATE" />
            </intent-filter>
            <meta-data
                android:name="android.appwidget.provider"
                android:resource="@xml/${widget.info}" />
        </receiver>
    `;
  manifest = manifest.replace('</application>', `${receiver}</application>`);
  addedWidgets.push(widget.name);
}

// 3c) MainActivity: singleTask + OAuth redirect deep link (de.openpushup.app://oauth-callback)
const activityRe = /<activity\b[^>]*android:name="\.MainActivity"[\s\S]*?<\/activity>/;
const activityMatch = manifest.match(activityRe);
if (activityMatch) {
  let block = activityMatch[0];
  if (/android:launchMode="/.test(block)) {
    block = block.replace(/android:launchMode="[^"]*"/, 'android:launchMode="singleTask"');
  } else {
    block = block.replace(/(android:name="\.MainActivity")/, '$1\n            android:launchMode="singleTask"');
  }
  if (!block.includes('de.openpushup.app')) {
    const deepLink = `
            <!-- Added by scripts/prepare-android.mjs: OAuth redirect deep link -->
            <intent-filter>
                <action android:name="android.intent.action.VIEW" />
                <category android:name="android.intent.category.DEFAULT" />
                <category android:name="android.intent.category.BROWSABLE" />
                <data android:scheme="de.openpushup.app" android:host="oauth-callback" />
            </intent-filter>
        `;
    block = block.replace('</activity>', `${deepLink}</activity>`);
  }
  manifest = manifest.replace(activityMatch[0], block);
} else {
  console.warn('[prepare-android] MainActivity nicht im Manifest gefunden; Deep-Link nicht ergänzt.');
}

// 3d) Version (versionName from package.json, monotonic versionCode)
const manifestOpen = manifest.match(/<manifest\b[^>]*>/);
if (manifestOpen) {
  const oldTag = manifestOpen[0];
  const clean = oldTag
    .replace(/\s+android:versionCode="[^"]*"/g, '')
    .replace(/\s+android:versionName="[^"]*"/g, '');
  const newTag = clean.replace(
    />$/,
    `\n    android:versionCode="${VERSION_CODE}"\n    android:versionName="${versionName}">`,
  );
  manifest = manifest.replace(oldTag, newTag);
}

writeFileSync(manifestPath, manifest);

// 3e) app/build.gradle: Capacitor keeps versionCode/versionName in defaultConfig, which wins
// over the manifest values at build time. Patch both so the APK reports the right version.
const gradlePath = join(androidDir, 'app', 'build.gradle');
if (existsSync(gradlePath)) {
  let gradle = readFileSync(gradlePath, 'utf8');
  const before = gradle;
  gradle = gradle
    .replace(/versionCode\s+\d+/, `versionCode ${VERSION_CODE}`)
    .replace(/versionName\s+"[^"]*"/, `versionName "${versionName}"`);
  if (gradle !== before) writeFileSync(gradlePath, gradle);
}

console.log(
  `[prepare-android] 4 Widgets, Plugin, Deep-Link und Version ${versionName} (${VERSION_CODE}) ergänzt` +
    `${addedWidgets.length ? ` (neue Receiver: ${addedWidgets.join(', ')})` : ''}` +
    `${missing.length ? ` (neue Rechte: ${missing.join(', ')})` : ''}.`,
);
