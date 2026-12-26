// Añade el AppImage o el APK al `latest.json` que tauri-action deja en el borrador de la release. tauri-action solo conoce lo que
// compila en su máquina (el instalador de Windows); los otros dos llegan hechos de otros trabajos.
//
// Uso (desde la raíz): node scripts/latest-anadir.ts <latest.json> <etiqueta> <plataforma> <archivo.sig> <url del archivo>
// Cambia el archivo en su sitio. Falla antes de tocarlo si algo no cuadra: con un `latest.json` a medias, un sistema se
// quedaría sin actualizaciones y nadie lo notaría.

import { readFileSync, writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { versionDeEtiqueta } from './notas-version.ts';

interface Plataforma {
  signature: string;
  url: string;
}

export interface Latest {
  version: string;
  platforms: Record<string, Plataforma>;
  [otros: string]: unknown;
}

/** Los nombres con los que busca cada app: el actualizador de Tauri en Linux y `actualizacion.rs` en Android. */
const PLATAFORMAS = ['linux-x86_64', 'android-aarch64'];

const completa = (p: Plataforma | undefined): boolean => Boolean(p?.signature?.trim() && p.url?.startsWith('https://'));

export function conPlataforma(latest: Latest, version: string, plataforma: string, firma: string, url: string): Latest {
  if (!PLATAFORMAS.includes(plataforma)) throw new Error(`la plataforma ${plataforma} no es ninguna de ${PLATAFORMAS.join(', ')}`);
  if (latest.version !== version) throw new Error(`latest.json es de la versión ${latest.version}, no de la ${version}`);
  if (!completa(latest.platforms?.['windows-x86_64'])) throw new Error('a latest.json le falta la entrada de Windows');
  const nueva = { signature: firma.trim(), url };
  if (!nueva.signature) throw new Error(`la firma de ${plataforma} está vacía`);
  if (!completa(nueva)) throw new Error(`falta la dirección de ${plataforma}`);
  return { ...latest, platforms: { ...latest.platforms, [plataforma]: nueva } };
}

function principal(): void {
  const [archivo, etiqueta, plataforma, firma, url] = process.argv.slice(2);
  if (!archivo || !etiqueta || !plataforma || !firma || !url) {
    console.error('Uso: node scripts/latest-anadir.ts <latest.json> <etiqueta> <plataforma> <archivo.sig> <url del archivo>');
    process.exit(2);
  }
  try {
    const latest = JSON.parse(readFileSync(archivo, 'utf8')) as Latest;
    const nuevo = conPlataforma(latest, versionDeEtiqueta(etiqueta), plataforma, readFileSync(firma, 'utf8'), url);
    writeFileSync(archivo, `${JSON.stringify(nuevo, null, 2)}\n`);
    console.log(`latest.json: ${Object.keys(nuevo.platforms).join(', ')}`);
  } catch (e) {
    console.error(`::error::${e instanceof Error ? e.message : e}`);
    process.exit(1);
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) principal();
