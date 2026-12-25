import assert from 'node:assert/strict';
import { test } from 'node:test';
import { textosDeSistema } from './sistema.ts';

const WEBVIEW2 = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36 Edg/143.0.0.0';
const WEBKITGTK = 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15';

test('en Windows los textos nombran a Windows', () => {
  const s = textosDeSistema(WEBVIEW2);
  assert.equal(s.llavero, 'el almacén de credenciales de Windows');
  assert.equal(s.abrirAlIniciar, 'Abrir al iniciar Windows');
  assert.equal(s.bandeja, '');
});

test('en Linux ningún texto nombra a Windows y se explica qué hacer si no hay bandeja', () => {
  const s = textosDeSistema(WEBKITGTK);
  assert.doesNotMatch(Object.values(s).join(' '), /Windows/);
  assert.match(s.bandeja, /abre Mado otra vez/);
});
