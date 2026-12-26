export type CategoriaAjuste = 'reproduccion' | 'apariencia' | 'avisos' | 'descargas' | 'datos' | 'cuentas';

export interface Categoria {
  id: CategoriaAjuste;
  nombre: string;
}

/** Las pestañas de Ajustes en Windows y Linux, en orden. Una categoría sin ajustes no debe existir. */
export const CATEGORIAS: readonly Categoria[] = [
  { id: 'reproduccion', nombre: 'Reproducción' },
  { id: 'apariencia', nombre: 'Apariencia' },
  { id: 'avisos', nombre: 'Avisos' },
  { id: 'descargas', nombre: 'Descargas' },
  { id: 'datos', nombre: 'Datos y red' },
  { id: 'cuentas', nombre: 'Cuentas' },
];

export function categoriaPorDefecto(): CategoriaAjuste {
  return CATEGORIAS[0].id;
}

// Texto de la compilación abierta: la versión y, si se conoce, el commit del que salió.
export function textoDeVersion(version: string, commit: string): string {
  const c = commit.trim();
  return c ? `${version} · ${c}` : version;
}
