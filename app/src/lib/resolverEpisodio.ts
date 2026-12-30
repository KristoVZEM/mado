import type { Idioma, Playable } from '../../../core/src/index.ts';
import { ajustes, asegurarAjustes, guardarAjusteSilencioso } from './ajustes.svelte.ts';
import { fuentes } from './fuentes.ts';
import { preparado } from './preparadoApp.ts';
import { servidorGuardable, servidorPreferido } from './reproduccion.ts';

/**
 * Resuelve un episodio a algo reproducible. Con «Recordar el último servidor» activo prueba antes el de la
 * última vez. `excluidos` son los servidores que ya resolvieron en esta pantalla pero no entregaron el vídeo.
 */
export async function resolverEpisodio(
  slug: string,
  numero: number,
  idioma: Idioma,
  excluidos: readonly string[] = [],
  /** Un servidor pedido a mano: manda sobre «Recordar el último servidor». */
  elegido?: string,
): Promise<Playable> {
  await asegurarAjustes();
  const preferido = elegido ?? servidorPreferido(ajustes.recordarServidor, ajustes.servidorUltimo);
  // Al pasar al episodio siguiente suele estar ya resuelto. Otro intento o un servidor elegido van a la fuente.
  if (excluidos.length === 0 && elegido === undefined) {
    const listo = await preparado.tomar(slug, numero, idioma, preferido);
    if (listo) return listo;
  }
  return fuentes.resolver(slug, numero, idioma, preferido, excluidos);
}

/**
 * Anota el servidor como el de la última vez. Se llama cuando el vídeo ya está sonando, no al resolver: un
 * servidor que resuelve pero luego no entrega el vídeo no debe quedar como preferido.
 */
export function recordarServidor(playable: Playable): void {
  if (!ajustes.recordarServidor || !servidorGuardable(playable.servidor)) return;
  if (playable.servidor === ajustes.servidorUltimo) return;
  ajustes.servidorUltimo = playable.servidor;
  guardarAjusteSilencioso('servidor_ultimo', playable.servidor);
}
