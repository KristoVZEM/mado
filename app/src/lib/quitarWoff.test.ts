import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { quitarWoff } from '../../quitarWoff.ts';

const id = new URL('../../node_modules/@fontsource/zen-kaku-gothic-new/latin-400.css', import.meta.url);

test('del CSS real de la fuente solo queda el woff2', () => {
  const css = readFileSync(id, 'utf8');
  assert.match(css, /\.woff\)/, 'si el paquete deja de traer .woff, este plugin sobra');
  const { code } = quitarWoff().transform(css, id.pathname)!;
  assert.doesNotMatch(code, /\.woff\)/);
  assert.match(code, /src: url\([^)]+\.woff2\) format\('woff2'\);/);
});

test('no toca otro CSS', () => {
  assert.equal(quitarWoff().transform('a{}', '/x/app.css'), null);
});
