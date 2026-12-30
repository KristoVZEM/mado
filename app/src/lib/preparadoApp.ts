import { fuentesFondo } from './fuentes.ts';
import { crearPreparado } from './preparado.ts';

/** El vídeo del episodio siguiente. Prioridad baja: nunca hace esperar a lo que el usuario pulse mientras tanto. */
export const preparado = crearPreparado({
  resolver: (slug, numero, idioma) => fuentesFondo.resolver(slug, numero, idioma),
});
