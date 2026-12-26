import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { resolveConfig } from 'vite';

const ruta = (r: string) => fileURLToPath(new URL(r, import.meta.url));

// Vite sube la versión de Chrome para la que compila en sus versiones mayores: el aviso de Android tiene que subir con ella.
test('el WebView mínimo de Android es el Chrome para el que compila Vite', async () => {
  const kotlin = readFileSync(ruta('../../src-tauri/gen/android/app/src/main/java/dev/kristovzem/mado/MainActivity.kt'), 'utf8');
  const minimo = /WEBVIEW_MINIMO = (\d+)/.exec(kotlin)?.[1];
  const { build } = await resolveConfig({ root: ruta('../..'), configFile: ruta('../../vite.config.ts') }, 'build');
  assert.ok([build.target].flat().includes(`chrome${minimo}`), `Vite compila para ${build.target}`);
});
