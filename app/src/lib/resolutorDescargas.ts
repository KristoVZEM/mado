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

/** Resuelve un episodio que pide el motor de descargas y clasifica el fallo para que Rust sepa qué hacer. */
export async function responder(p: PeticionResolver, deps: Deps): Promise<Respuesta> {
  try {
    const r = await deps.resolver(p.slug, p.numero, p.idioma, p.preferido ?? undefined);
    return { id: p.id, url: r.url, servidor: r.servidor, userAgent: r.userAgent };
  } catch (e) {
    const nombre = e instanceof Error ? e.name : '';
    if (nombre === 'Desafio') return { id: p.id, error: 'bloqueo' };
    if (nombre === 'SinServidor') return { id: p.id, error: 'sin_servidor' };
    if (nombre === 'SinRed' || nombre === 'SinConexion') {
      return { id: p.id, error: (await deps.hayInternet()) ? 'bloqueo' : 'sin_red' };
    }
    return { id: p.id, error: 'fuente_cambio' };
  }
}
