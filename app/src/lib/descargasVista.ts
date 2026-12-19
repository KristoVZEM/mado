import type { Activa, FilaDescarga, MotivoDescarga } from './descargas.ts';

export interface GrupoSerie {
  aid: number;
  slug: string;
  titulo: string;
  /** Completas, por número. */
  episodios: FilaDescarga[];
  bytes: number;
  /** Completas cuyo archivo ya no está. */
  faltan: number;
  /** No se pudo saber si algún archivo está (raíz sin respuesta). */
  raizInaccesible: boolean;
}

export interface VistaDescargas {
  activa: FilaDescarga | null;
  problemas: FilaDescarga[];
  enCola: FilaDescarga[];
  /** La serie con la última descarga terminada, primero. */
  descargadas: GrupoSerie[];
}

const porOrden = (a: FilaDescarga, b: FilaDescarga) => a.orden - b.orden;

/** La fila es la que está bajando según el evento de la cola (la tabla puede ir por detrás). */
export const esLaActiva = (f: Pick<FilaDescarga, 'aid' | 'numero'>, activa: Pick<Activa, 'aid' | 'numero'> | null | undefined) =>
  activa != null && activa.aid === f.aid && activa.numero === f.numero;

/**
 * Reparte las filas de la tabla en lo que enseña la pantalla Descargas. `activa` es la del evento de la cola: el servicio
 * avisa al lanzar un episodio, pero la fila no pasa a `descargando` hasta resolverlo, así que la tabla leída en ese
 * momento aún dice `pendiente`.
 */
export function agrupar(filas: readonly FilaDescarga[], activa: Pick<Activa, 'aid' | 'numero'> | null = null): VistaDescargas {
  const ordenadas = [...filas].sort(porOrden);
  const laActiva =
    ordenadas.find((f) => esLaActiva(f, activa) && f.estado !== 'completa' && f.estado !== 'error') ??
    ordenadas.find((f) => f.estado === 'descargando') ??
    null;
  const grupos = new Map<number, GrupoSerie & { ultima: number }>();
  for (const f of ordenadas) {
    if (f.estado !== 'completa') continue;
    let g = grupos.get(f.aid);
    if (!g) {
      g = { aid: f.aid, slug: f.slug, titulo: f.titulo, episodios: [], bytes: 0, faltan: 0, raizInaccesible: false, ultima: 0 };
      grupos.set(f.aid, g);
    }
    g.episodios.push(f);
    g.bytes += f.bytes;
    if (f.falta === true) g.faltan++;
    if (f.falta === null) g.raizInaccesible = true;
    g.ultima = Math.max(g.ultima, f.completadaEn ?? 0);
  }
  const descargadas = [...grupos.values()]
    .sort((a, b) => b.ultima - a.ultima || a.titulo.localeCompare(b.titulo))
    .map(({ ultima: _, ...g }) => ({ ...g, episodios: g.episodios.sort((a, b) => a.numero - b.numero) }));
  return {
    activa: laActiva,
    problemas: ordenadas.filter((f) => f.estado === 'error'),
    enCola: ordenadas.filter((f) => f !== laActiva && (f.estado === 'pendiente' || f.estado === 'pausada')),
    descargadas,
  };
}

const MB = 1024 * 1024;
const GB = 1024 * MB;

/** `97 MB`, `1,4 GB`. Lo que no llega a 1 MB y no es cero cuenta como 1 MB. */
export function textoTamano(bytes: number): string {
  if (bytes >= GB) return `${(bytes / GB).toFixed(1).replace('.', ',')} GB`;
  const mb = Math.round(bytes / MB);
  return `${bytes > 0 ? Math.max(1, mb) : 0} MB`;
}

/** `1,8 MB/s`, `850 KB/s`. */
export function textoVelocidad(bytesPorSegundo: number): string {
  if (bytesPorSegundo >= MB) return `${(bytesPorSegundo / MB).toFixed(1).replace('.', ',')} MB/s`;
  return `${Math.round(bytesPorSegundo / 1024)} KB/s`;
}

/** Porcentaje entero de la activa, o `null` si no se sabe el total (MP4Upload antes de empezar). */
export function porcentaje(a: Pick<Activa, 'hechos' | 'total'>): number | null {
  if (!a.total) return null;
  return Math.min(100, Math.floor((a.hechos / a.total) * 100));
}

const MOTIVOS: Record<MotivoDescarga, { corto: string; detalle: string }> = {
  sin_red: { corto: 'Sin red', detalle: 'Sin conexión. Sigue sola cuando vuelva.' },
  bloqueo: { corto: 'Bloqueo', detalle: 'El proveedor bloquea la fuente. Se reintenta cada 5 min.' },
  fuente_cambio: { corto: 'Fuente cambiada', detalle: 'La fuente cambió su formato. Hay que actualizar Mado.' },
  servidor: { corto: 'Servidor caído', detalle: 'El servidor del vídeo no respondió. Prueba a reintentar más tarde.' },
  disco: { corto: 'Disco', detalle: 'No se pudo escribir en el disco: puede estar lleno o sin permiso.' },
  sin_carpeta: { corto: 'Sin carpeta', detalle: 'No se encuentra la carpeta de descargas.' },
  sin_servidor: { corto: 'Sin servidor', detalle: 'Ningún servidor deja descargar este episodio.' },
};

export function textoMotivo(m: MotivoDescarga): { corto: string; detalle: string } {
  return MOTIVOS[m];
}
