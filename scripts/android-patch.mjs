// Adjusts the Android project `tauri android init` generates (src-tauri/gen/android,
// not kept in git) for Melody:
// - JitPack, where NewPipeExtractor is published;
// - Java library desugaring, which NewPipeExtractor needs below Android 13;
// - plain-HTTP access to 127.0.0.1, where Melody's own media server runs;
// - release signing from ANDROID_KEYSTORE_* (see .github/workflows), or the debug key.
import { readFileSync, writeFileSync, existsSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..', 'src-tauri', 'gen', 'android');

function patch(file, fn) {
  const path = join(root, file);
  if (!existsSync(path)) return;
  const before = readFileSync(path, 'utf8');
  const after = fn(before);
  if (after !== before) {
    writeFileSync(path, after);
    console.log(`patched ${file}`);
  }
}

const jitpack = (s, kts) =>
  s.includes('jitpack.io')
    ? s
    : s.replace(
        /mavenCentral\(\)/g,
        kts
          ? 'mavenCentral()\n        maven("https://jitpack.io")'
          : "mavenCentral()\n        maven { url 'https://jitpack.io' }",
      );

patch('build.gradle.kts', (s) => jitpack(s, true));
patch('settings.gradle', (s) => jitpack(s, false));
patch('settings.gradle.kts', (s) => jitpack(s, true));

patch('app/build.gradle.kts', (s) => {
  if (s.includes('melody-patched')) return s;
  // Media from Melody's local server (http://127.0.0.1) in release builds too.
  s = s.replace(
    /manifestPlaceholders\["usesCleartextTraffic"\]\s*=\s*"false"/g,
    'manifestPlaceholders["usesCleartextTraffic"] = "true"',
  );
  const signing = `
    // melody-patched
    signingConfigs {
        create("release") {
            val ks = System.getenv("ANDROID_KEYSTORE_FILE")
            if (ks != null && file(ks).exists()) {
                storeFile = file(ks)
                storePassword = System.getenv("ANDROID_KEYSTORE_PASSWORD")
                keyAlias = System.getenv("ANDROID_KEY_ALIAS")
                keyPassword = System.getenv("ANDROID_KEY_PASSWORD")
            } else {
                val debug = getByName("debug")
                storeFile = debug.storeFile
                storePassword = debug.storePassword
                keyAlias = debug.keyAlias
                keyPassword = debug.keyPassword
            }
        }
    }
    compileOptions {
        isCoreLibraryDesugaringEnabled = true
    }
`;
  s = s.replace(/android\s*\{/, (m) => `${m}${signing}`);
  s = s.replace(
    /getByName\("release"\)\s*\{/,
    (m) => `${m}\n            signingConfig = signingConfigs.getByName("release")`,
  );
  s = s.replace(
    /dependencies\s*\{/,
    (m) => `${m}\n    coreLibraryDesugaring("com.android.tools:desugar_jdk_libs_nio:2.1.5")`,
  );
  return s;
});
