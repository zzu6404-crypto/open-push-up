// Copies the native Android additions (widget, plugin, notification icon) into the generated
// Capacitor project and patches the manifest. Run after `npx cap add android` / `npx cap sync android`.
import { cpSync, existsSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const androidDir = join(root, 'android');
const nativeDir = join(root, 'native', 'android');

if (!existsSync(join(androidDir, 'app', 'src', 'main'))) {
  console.error('[prepare-android] android/ fehlt. Zuerst "npx cap add android" ausführen.');
  process.exit(1);
}

// 1) Java sources (MainActivity, widget provider, Capacitor plugin)
cpSync(join(nativeDir, 'java'), join(androidDir, 'app', 'src', 'main', 'java'), {
  recursive: true,
  force: true,
});

// 2) Resources (widget layout, drawables, notification icon, strings)
cpSync(join(nativeDir, 'res'), join(androidDir, 'app', 'src', 'main', 'res'), {
  recursive: true,
  force: true,
});

// 3) Manifest: permissions + widget receiver
const manifestPath = join(androidDir, 'app', 'src', 'main', 'AndroidManifest.xml');
let manifest = readFileSync(manifestPath, 'utf8');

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
  if (!manifest.includes('</manifest>')) {
    console.error('[prepare-android] AndroidManifest.xml endet nicht mit </manifest>.');
    process.exit(1);
  }
  manifest = manifest.replace('</manifest>', `${permissionBlock}</manifest>`);
}

const receiver = `
        <!-- Added by scripts/prepare-android.mjs -->
        <receiver
            android:name=".OpenPushUpWidgetProvider"
            android:label="@string/app_name"
            android:exported="true">
            <intent-filter>
                <action android:name="android.appwidget.action.APPWIDGET_UPDATE" />
            </intent-filter>
            <meta-data
                android:name="android.appwidget.provider"
                android:resource="@xml/open_push_up_widget_info" />
        </receiver>
    `;

if (!manifest.includes('OpenPushUpWidgetProvider')) {
  if (!manifest.includes('</application>')) {
    console.error('[prepare-android] AndroidManifest.xml enthält kein </application>.');
    process.exit(1);
  }
  manifest = manifest.replace('</application>', `${receiver}</application>`);
}

writeFileSync(manifestPath, manifest);
console.log(
  `[prepare-android] Widget, Plugin und Manifest ergänzt${missing.length ? ` (neu: ${missing.join(', ')})` : ''}.`,
);
