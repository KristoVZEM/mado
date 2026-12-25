// Descarga la libmpv fijada en deps/libmpv.json para un sistema y comprueba su SHA-256.
// Uso (desde la raíz del repo): node scripts/descargar-libmpv.ts [--sistema=windows|linux] [carpeta-de-destino]
// Sin opciones, la del sistema en marcha en app/src-tauri/lib. Sin dependencias: Node 24 ejecuta .ts directamente.
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { gunzipSync } from 'node:zlib';

export interface Archivo {
  /** Nombre del archivo ya descomprimido, p. ej. `libmpv-2.dll`. */
  nombre: string;
  /** SHA-256 en hexadecimal del archivo descomprimido. */
  sha256: string;
  /** Dirección del `.gz` en la release de dependencias. */
  url: string;
}

const SISTEMAS = ['windows', 'linux'] as const;
export type Sistema = (typeof SISTEMAS)[number];

/** `deps/libmpv.json`: una sección por sistema. */
export type Manifiesto = Partial<Record<Sistema, { archivos: Archivo[] }>>;

export function archivosDe(manifiesto: Manifiesto, sistema: Sistema): Archivo[] {
  const archivos = manifiesto[sistema]?.archivos ?? [];
  if (archivos.length === 0) throw new Error(`deps/libmpv.json no fija ninguna libmpv para ${sistema}`);
  return archivos;
}

/** Lee los argumentos. `plataforma` es `process.platform`; sin `--sistema`, manda ella. */
export function leerOpciones(argumentos: string[], plataforma: string): { sistema: Sistema; carpeta: string | undefined } {
  let pedido = plataforma === 'win32' ? 'windows' : plataforma;
  const carpetas: string[] = [];
  for (const a of argumentos) {
    if (a.startsWith('--sistema=')) pedido = a.slice('--sistema='.length);
    else if (a.startsWith('-')) throw new Error(`opción desconocida: ${a}`);
    else carpetas.push(a);
  }
  if (carpetas.length > 1) throw new Error('se admite una sola carpeta de destino');
  const sistema = SISTEMAS.find((s) => s === pedido);
  if (!sistema) throw new Error(`no hay libmpv para ${pedido} (${SISTEMAS.join(' o ')})`);
  return { sistema, carpeta: carpetas[0] };
}

export function sha256(datos: Uint8Array): string {
  return createHash('sha256').update(datos).digest('hex');
}

/**
 * Deja `nombre` en `carpeta` con el contenido que coincide con `sha256`. Si ya está así no descarga nada. Un hash
 * distinto, un gzip roto o un error del servidor lanzan sin tocar el archivo que hubiera: se escribe a un temporal y
 * solo se renombra tras verificar.
 */
export async function descargar(
  archivo: Archivo,
  carpeta: string,
  pedir: typeof fetch = fetch,
): Promise<'omitido' | 'descargado'> {
  const destino = join(carpeta, archivo.nombre);
  if (existsSync(destino) && sha256(readFileSync(destino)) === archivo.sha256) return 'omitido';

  const respuesta = await pedir(archivo.url);
  if (!respuesta.ok) throw new Error(`${archivo.nombre}: el servidor respondió ${respuesta.status}`);

  let datos: Buffer;
  try {
    datos = gunzipSync(Buffer.from(await respuesta.arrayBuffer()));
  } catch {
    throw new Error(`${archivo.nombre}: lo descargado no es un gzip válido`);
  }

  const obtenido = sha256(datos);
  if (obtenido !== archivo.sha256) {
    throw new Error(`${archivo.nombre}: el SHA-256 no coincide (esperado ${archivo.sha256}, obtenido ${obtenido})`);
  }

  mkdirSync(carpeta, { recursive: true });
  const temporal = `${destino}.tmp`;
  try {
    writeFileSync(temporal, datos);
    renameSync(temporal, destino);
  } catch (e) {
    rmSync(temporal, { force: true });
    throw e;
  }
  return 'descargado';
}

async function principal(): Promise<void> {
  const raiz = resolve(dirname(fileURLToPath(import.meta.url)), '..');
  const opciones = leerOpciones(process.argv.slice(2), process.platform);
  const manifiesto = JSON.parse(readFileSync(join(raiz, 'deps', 'libmpv.json'), 'utf8')) as Manifiesto;
  const carpeta = resolve(opciones.carpeta ?? join(raiz, 'app', 'src-tauri', 'lib'));
  for (const archivo of archivosDe(manifiesto, opciones.sistema)) {
    const resultado = await descargar(archivo, carpeta);
    console.log(`${archivo.nombre}: ${resultado === 'omitido' ? 'ya estaba, hash correcto' : 'descargado y verificado'}`);
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  principal().catch((e: unknown) => {
    console.error(e instanceof Error ? e.message : e);
    process.exit(1);
  });
}
