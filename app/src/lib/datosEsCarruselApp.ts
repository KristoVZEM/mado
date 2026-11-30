import { episodiosGuardar, episodiosLeer } from './datos.ts';
import { datosEsCarrusel, type DatosEs } from './datosEsCarrusel.ts';
import { fuentesFondo } from './fuentes.ts';

/**
 * Sinopsis y géneros del carrusel de Inicio: de la caché de episodios si está la serie; si no, de la fuente con prioridad
 * baja, para que el carrusel nunca haga esperar a lo que el usuario abre (ver `datosEsCarrusel`).
 */
export const datosEsDelCarrusel = (slug: string): Promise<DatosEs | 'fallo'> =>
  datosEsCarrusel(
    {
      leerCache: async (s) => (await episodiosLeer(s))?.datos ?? null,
      guardarCache: episodiosGuardar,
      pedir: (s) => fuentesFondo.episodios(s),
    },
    slug,
  );
