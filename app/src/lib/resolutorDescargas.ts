import type { Playable } from '../../../core/src/index.ts';
import type { MotivoDescarga } from './descargas.ts';

// Parte pura del resolutor: solo tipos importados, para poder probarla con `node --test` (lo que toca Tauri está en
// `resolutorDescargasApp.ts`).

export interface PeticionResolver {
  id: number;
  aid: number;
  numero: number;
  idioma: 'SUB' | 'DUB';
  slug: string;
  preferido: string | null;
}

export interface Respuesta {
  id: number;
  url?: string;
  servidor?: string;
  userAgent?: string;
  error?: MotivoDescarga;
}

interface Deps {
  resolver: (slug: string, n: number, idioma: 'SUB' | 'DUB', preferido?: string) => Promise<Playable>;
  hayInternet: () => Promise<boolean>;
}

const nombreDe = (e: unknown) => (e instanceof Error ? e.name : '');
const esDeRed = (e: unknown) => nombreDe(e) === 'SinRed' || nombreDe(e) === 'SinConexion';

/**
 * Un fallo de red. Sin internet, `sin_red`. Con internet: si no llegó respuesta (`SinConexion`), lo más probable es un
 * bloqueo del proveedor; si el servidor contestó mal (5xx, `SinRed` a secas), es el servidor.
 */
async function deRed(e: unknown, deps: Deps): Promise<MotivoDescarga> {
  if (!(await deps.hayInternet())) return 'sin_red';
  return nombreDe(e) === 'SinConexion' ? 'bloqueo' : 'servidor';
}

/** Resuelve un episodio que pide el motor de descargas y clasifica el fallo para que Rust sepa qué hacer. */
export async function responder(p: PeticionResolver, deps: Deps): Promise<Respuesta> {
  try {
    const r = await deps.resolver(p.slug, p.numero, p.idioma, p.preferido ?? undefined);
    return { id: p.id, url: r.url, servidor: r.servidor, userAgent: r.userAgent };
  } catch (e) {
    const nombre = nombreDe(e);
    if (nombre === 'Desafio') return { id: p.id, error: 'bloqueo' };
    if (nombre === 'SinServidor') {
      // Si todos los servidores fallaron por la red, el problema es la red, no que falten servidores.
      const causas: unknown[] = (e as { causas?: unknown[] }).causas ?? [];
      if (causas.length > 0 && causas.every(esDeRed)) {
        const sinRespuesta = causas.find((c) => nombreDe(c) === 'SinConexion');
        return { id: p.id, error: await deRed(sinRespuesta ?? causas[0], deps) };
      }
      return { id: p.id, error: 'sin_servidor' };
    }
    if (esDeRed(e)) return { id: p.id, error: await deRed(e, deps) };
    return { id: p.id, error: 'fuente_cambio' };
  }
}
