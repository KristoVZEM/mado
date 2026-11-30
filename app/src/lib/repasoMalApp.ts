import { CONFIANZA_CONFIRMADA, obrasPorMal } from '../../../core/src/index.ts';
import { clienteAnilist } from './anilistCliente.ts';
import { estadoDatos, fijarVinculo, guardarAjuste, guardarMedia, leerAjuste, vinculosAuto } from './datos.ts';
import { malIdDeSerie } from './malIdApp.ts';
import { accionRepasoMal, malIdsAPreguntar, VERSION_REPASO_MAL, type SerieRepasoMal } from './repasoMal.ts';
import { anadirCorregidos, leerCorregidos, type VinculoCorregido } from './vinculosCorregidos.ts';

/**
 * Una vez por versión: revisa los vínculos `auto` con el malId de animeav1. Confirma los que coinciden (confianza 1) y
 * corrige los que apuntan a otra obra, anotándolos en `vinculos_corregidos`. Si algo falla (también si la fuente no
 * respondió para alguna serie) no guarda la versión y se repite al abrir: es idempotente. Nunca lanza.
 */
export async function repasarPorMalAlAbrir(): Promise<void> {
  try {
    if (await estadoDatos()) return;
    if ((Number(await leerAjuste('anilist_repaso_mal')) || 0) >= VERSION_REPASO_MAL) return;
    const series: SerieRepasoMal[] = [];
    let fallos = 0;
    for (const v of await vinculosAuto()) {
      const malId = await malIdDeSerie(v.slug);
      if (malId === undefined) fallos++; // la fuente falló: esta serie queda para el próximo arranque
      series.push({ ...v, malId: malId ?? null });
    }
    const obras = await obrasPorMal(clienteAnilist, malIdsAPreguntar(series));
    const corregidos: VinculoCorregido[] = [];
    for (const s of series) {
      const a = accionRepasoMal(s, s.malId !== null ? obras.get(s.malId) : undefined);
      if (a.tipo === 'sin-cambios') continue;
      try {
        const serie = { aid: s.aid, slug: s.slug, titulo: s.titulo };
        if (a.tipo === 'confirmar') {
          await fijarVinculo(serie, s.media.anilistId, CONFIANZA_CONFIRMADA, 'auto');
          continue;
        }
        await guardarMedia(a.despues);
        await fijarVinculo(serie, a.despues.anilistId, CONFIANZA_CONFIRMADA, 'auto');
        corregidos.push({
          aid: s.aid,
          titulo: s.titulo,
          antes: { anilistId: s.media.anilistId, titulo: s.media.tituloRomaji },
          despues: { anilistId: a.despues.anilistId, titulo: a.despues.tituloRomaji },
          en: Date.now(),
        });
      } catch (e) {
        fallos++;
        console.error('repaso por malId:', e instanceof Error ? e.name : e);
      }
    }
    if (corregidos.length > 0) {
      const previos = leerCorregidos(await leerAjuste('vinculos_corregidos'));
      await guardarAjuste('vinculos_corregidos', JSON.stringify(anadirCorregidos(previos, corregidos)));
      console.info(`repaso por malId: ${corregidos.length} vínculos corregidos`);
    }
    if (fallos === 0) await guardarAjuste('anilist_repaso_mal', String(VERSION_REPASO_MAL));
  } catch (e) {
    console.error('repaso por malId:', e instanceof Error ? e.name : e);
  }
}
