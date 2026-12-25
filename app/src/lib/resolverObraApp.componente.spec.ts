import { beforeEach, describe, expect, it } from 'vitest';
import { backendVacio } from '../pruebas/datos.ts';
import { llamadasA, reiniciarTauri } from '../pruebas/tauriFalso.ts';
import { depsResolver } from './resolverObraApp.ts';

// Está entre las pruebas de componentes porque el módulo importa Tauri y no carga en Node.
describe('depsResolver: la caché de episodios', () => {
  beforeEach(() => {
    reiniciarTauri();
    backendVacio();
  });

  it('de fondo (`baja`) no guarda la ficha en la caché', async () => {
    await depsResolver('baja').ficha('una-serie');
    expect(llamadasA('episodios_guardar')).toEqual([]);
  });

  it('a petición del usuario (`alta`) sí la guarda', async () => {
    await depsResolver('alta').ficha('una-serie');
    expect(llamadasA('episodios_guardar')).toEqual([expect.objectContaining({ slug: 'una-serie' })]);
  });
});
