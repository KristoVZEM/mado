import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { conLinux, type Latest } from './latest-linux.ts';

const URL_LINUX = 'https://api.github.com/repos/KristoVZEM/mado/releases/assets/2';
const windows = { signature: 'firma-w', url: 'https://api.github.com/repos/KristoVZEM/mado/releases/assets/1' };
const latest = (): Latest => ({
  version: '0.21.0',
  notes: 'Novedades',
  pub_date: '2026-12-25T16:14:01.177Z',
  platforms: { 'windows-x86_64': windows, 'windows-x86_64-nsis': windows },
});

test('añade Linux y deja lo demás como estaba', () => {
  assert.deepEqual(conLinux(latest(), '0.21.0', 'firma-l\n', URL_LINUX), {
    ...latest(),
    platforms: { ...latest().platforms, 'linux-x86_64': { signature: 'firma-l', url: URL_LINUX } },
  });
});

test('no acepta otra versión, ni un latest.json sin Windows, ni un AppImage sin firma o sin dirección', () => {
  assert.throws(() => conLinux(latest(), '0.21.1', 'f', URL_LINUX), /es de la versión 0\.21\.0/);
  assert.throws(() => conLinux({ ...latest(), platforms: {} }, '0.21.0', 'f', URL_LINUX), /falta la entrada de Windows/);
  const sinFirma = { ...latest(), platforms: { 'windows-x86_64': { ...windows, signature: '' } } };
  assert.throws(() => conLinux(sinFirma, '0.21.0', 'f', URL_LINUX), /falta la entrada de Windows/);
  assert.throws(() => conLinux(latest(), '0.21.0', ' \n', URL_LINUX), /firma del AppImage está vacía/);
  assert.throws(() => conLinux(latest(), '0.21.0', 'f', ''), /falta la dirección/);
});

test('como programa cambia el archivo, y si falla no lo toca', () => {
  const carpeta = mkdtempSync(join(tmpdir(), 'mado-latest-'));
  try {
    const [archivo, firma] = [join(carpeta, 'latest.json'), join(carpeta, 'Mado.AppImage.sig')];
    writeFileSync(archivo, JSON.stringify(latest()));
    writeFileSync(firma, 'firma-l');
    const programa = fileURLToPath(new URL('./latest-linux.ts', import.meta.url));
    const ejecutar = (etiqueta: string) => spawnSync(process.execPath, [programa, archivo, etiqueta, firma, URL_LINUX], { encoding: 'utf8' });

    const mal = ejecutar('v0.22.0');
    assert.equal(mal.status, 1);
    assert.match(mal.stderr, /^::error::/);
    assert.deepEqual(JSON.parse(readFileSync(archivo, 'utf8')), latest());

    assert.equal(ejecutar('v0.21.0-prueba').status, 0);
    assert.equal(JSON.parse(readFileSync(archivo, 'utf8')).platforms['linux-x86_64'].signature, 'firma-l');
  } finally {
    rmSync(carpeta, { recursive: true, force: true });
  }
});
