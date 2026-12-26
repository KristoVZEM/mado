import { funciones } from './sistema.ts';

export type CategoriaAjuste = 'reproduccion' | 'apariencia' | 'avisos' | 'descargas' | 'datos' | 'cuentas';

export interface Categoria {
  id: CategoriaAjuste;
  nombre: string;
}

/** Orden de las pestañas de Ajustes. Una categoría sin ajustes no debe existir. */
const TODAS: readonly Categoria[] = [
  { id: 'reproduccion', nombre: 'Reproducción' },
  { id: 'apariencia', nombre: 'Apariencia' },
  { id: 'avisos', nombre: 'Avisos' },
  { id: 'descargas', nombre: 'Descargas' },
  { id: 'datos', nombre: 'Datos y red' },
  { id: 'cuentas', nombre: 'Cuentas' },
];

export const CATEGORIAS = TODAS.filter((c) => (c.id !== 'avisos' && c.id !== 'descargas') || funciones[c.id]);

export function categoriaPorDefecto(): CategoriaAjuste {
  return CATEGORIAS[0].id;
}

// Texto de la compilación abierta: la versión y, si se conoce, el commit del que salió.
export function textoDeVersion(version: string, commit: string): string {
  const c = commit.trim();
  return c ? `${version} · ${c}` : version;
}
