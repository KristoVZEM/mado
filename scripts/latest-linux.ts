// Añade el AppImage al `latest.json` que tauri-action deja en el borrador de la release. tauri-action solo conoce lo que compila
// en su máquina (el instalador de Windows); el AppImage llega hecho de otro trabajo.
//
// Uso (desde la raíz): node scripts/latest-linux.ts <latest.json> <etiqueta> <archivo.AppImage.sig> <url del AppImage>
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

const completa = (p: Plataforma | undefined): boolean => Boolean(p?.signature?.trim() && p.url?.startsWith('https://'));

export function conLinux(latest: Latest, version: string, firma: string, url: string): Latest {
  if (latest.version !== version) throw new Error(`latest.json es de la versión ${latest.version}, no de la ${version}`);
  if (!completa(latest.platforms?.['windows-x86_64'])) throw new Error('a latest.json le falta la entrada de Windows');
  const linux = { signature: firma.trim(), url };
  if (!linux.signature) throw new Error('la firma del AppImage está vacía');
  if (!completa(linux)) throw new Error('falta la dirección del AppImage');
  return { ...latest, platforms: { ...latest.platforms, 'linux-x86_64': linux } };
}

function principal(): void {
  const [archivo, etiqueta, firma, url] = process.argv.slice(2);
  if (!archivo || !etiqueta || !firma || !url) {
    console.error('Uso: node scripts/latest-linux.ts <latest.json> <etiqueta> <archivo.AppImage.sig> <url del AppImage>');
    process.exit(2);
  }
  try {
    const latest = JSON.parse(readFileSync(archivo, 'utf8')) as Latest;
    const nuevo = conLinux(latest, versionDeEtiqueta(etiqueta), readFileSync(firma, 'utf8'), url);
    writeFileSync(archivo, `${JSON.stringify(nuevo, null, 2)}\n`);
    console.log(`latest.json: ${Object.keys(nuevo.platforms).join(', ')}`);
  } catch (e) {
    console.error(`::error::${e instanceof Error ? e.message : e}`);
    process.exit(1);
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) principal();
