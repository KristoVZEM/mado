import type { MotivoDescarga } from './descargas.ts';
import { textoMotivo } from './descargasVista.ts';

/** Motivos que paran la cola entera y no se arreglan solos pronto: se avisa con una tarjeta. `sin_red` sigue sola. */
const AVISAN: readonly MotivoDescarga[] = ['bloqueo', 'disco', 'sin_carpeta'];

export interface TextoAviso {
  titulo: string;
  detalle: string;
}

/** Tarjeta de la cola parada, o `null` si el motivo no merece aviso. */
export function avisoDeCola(m: MotivoDescarga | null): TextoAviso | null {
  if (m === null || !AVISAN.includes(m)) return null;
  return { titulo: `Descargas en pausa · ${textoMotivo(m).corto}`, detalle: textoMotivo(m).detalle };
}

/** Al vaciarse la cola. Nada por episodio. */
export function avisoTerminadas(n: number): TextoAviso {
  return { titulo: 'Descargas terminadas', detalle: n === 1 ? '1 episodio listo para ver sin conexión.' : `${n} episodios listos para ver sin conexión.` };
}
