import { obraPorId, type Ficha, type MediaAnilist } from '../../../core/src/index.ts';
import { clienteAnilistFondo } from './anilistCliente.ts';
import { episodiosLeer, estadoDatos, guardarAjuste, guardarMedia, guardarPartes, leerAjuste, vinculosFirmes } from './datos.ts';
import { fichaDeCache } from './fichaCache.ts';
import { obraDeAnilist } from './obraAnilistApp.ts';
import { revisarPartes, type DepsPartes } from './partes.ts';

/** Sube cuando cambian las reglas de `detectarPartes`: obliga a repasar otra vez. */
const VERSION_REPASO_PARTES = 1;

const deps: DepsPartes = { obra: obraDeAnilist, guardarMedia, guardarPartes };
const depsFondo: DepsPartes = { ...deps, obra: (id) => obraPorId(clienteAnilistFondo, id) };

/** Con la ficha recién leída de la fuente. Devuelve si cambió el reparto. Nunca lanza. */
export async function revisarPartesDe(aid: number, media: MediaAnilist, ficha: Ficha): Promise<boolean> {
  try {
    return await revisarPartes(aid, media, ficha, deps);
  } catch (e) {
    console.error('partes de la serie:', e instanceof Error ? e.name : e);
    return false;
  }
}

/**
 * Una vez por versión: busca las series que animeav1 junta entre las que ya están vinculadas, con las fichas guardadas (no
 * pide nada a animeav1). Va antes de sincronizar. Si alguna falla no guarda la versión y se repite al abrir. Nunca lanza.
 */
export async function repasarPartesAlAbrir(): Promise<void> {
  try {
    if (await estadoDatos()) return;
    if ((Number(await leerAjuste('anilist_repaso_partes')) || 0) >= VERSION_REPASO_PARTES) return;
    let fallos = 0;
    for (const v of await vinculosFirmes()) {
      try {
        const ficha = fichaDeCache((await episodiosLeer(v.slug))?.datos ?? null);
        if (ficha) await revisarPartes(v.aid, v.media, ficha, depsFondo);
      } catch (e) {
        fallos++;
        console.error('repaso de partes:', e instanceof Error ? e.name : e);
      }
    }
    if (fallos === 0) await guardarAjuste('anilist_repaso_partes', String(VERSION_REPASO_PARTES));
  } catch (e) {
    console.error('repaso de partes:', e instanceof Error ? e.name : e);
  }
}
