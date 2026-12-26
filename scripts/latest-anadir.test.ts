import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { conPlataforma, type Latest } from './latest-anadir.ts';

const URL_LINUX = 'https://api.github.com/repos/KristoVZEM/mado/releases/assets/2';
const windows = { signature: 'firma-w', url: 'https://api.github.com/repos/KristoVZEM/mado/releases/assets/1' };
const latest = (): Latest => ({
  version: '0.21.0',
  notes: 'Novedades',
  pub_date: '2026-12-25T16:14:01.177Z',
  platforms: { 'windows-x86_64': windows, 'windows-x86_64-nsis': windows },
});

const URL_ANDROID = 'https://api.github.com/repos/KristoVZEM/mado/releases/assets/3';

test('añade Linux y después Android, y deja lo demás como estaba', () => {
  const conLinux = conPlataforma(latest(), '0.21.0', 'linux-x86_64', 'firma-l\n', URL_LINUX);
  assert.deepEqual(conPlataforma(conLinux, '0.21.0', 'android-aarch64', 'firma-a', URL_ANDROID), {
    ...latest(),
    platforms: {
      ...latest().platforms,
      'linux-x86_64': { signature: 'firma-l', url: URL_LINUX },
      'android-aarch64': { signature: 'firma-a', url: URL_ANDROID },
    },
  });
});

test('no acepta otra versión, ni un latest.json sin Windows, ni un archivo sin firma o sin dirección, ni una plataforma mal escrita', () => {
  assert.throws(() => conPlataforma(latest(), '0.21.1', 'linux-x86_64', 'f', URL_LINUX), /es de la versión 0\.21\.0/);
  assert.throws(() => conPlataforma({ ...latest(), platforms: {} }, '0.21.0', 'linux-x86_64', 'f', URL_LINUX), /falta la entrada de Windows/);
  const sinFirma = { ...latest(), platforms: { 'windows-x86_64': { ...windows, signature: '' } } };
  assert.throws(() => conPlataforma(sinFirma, '0.21.0', 'linux-x86_64', 'f', URL_LINUX), /falta la entrada de Windows/);
  assert.throws(() => conPlataforma(latest(), '0.21.0', 'linux-x86_64', ' \n', URL_LINUX), /firma de linux-x86_64 está vacía/);
  assert.throws(() => conPlataforma(latest(), '0.21.0', 'linux-x86_64', 'f', ''), /falta la dirección/);
  assert.throws(() => conPlataforma(latest(), '0.21.0', 'android-arm64', 'f', URL_ANDROID), /android-arm64 no es ninguna/);
});

test('como programa cambia el archivo, y si falla no lo toca', () => {
  const carpeta = mkdtempSync(join(tmpdir(), 'mado-latest-'));
  try {
    const [archivo, firma] = [join(carpeta, 'latest.json'), join(carpeta, 'Mado.AppImage.sig')];
    writeFileSync(archivo, JSON.stringify(latest()));
    writeFileSync(firma, 'firma-l');
    const programa = fileURLToPath(new URL('./latest-anadir.ts', import.meta.url));
    const ejecutar = (etiqueta: string) => spawnSync(process.execPath, [programa, archivo, etiqueta, 'linux-x86_64', firma, URL_LINUX], { encoding: 'utf8' });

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
