import { beforeEach, describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import { backendVacio } from '../pruebas/datos.ts';
import { reiniciarTauri, responder } from '../pruebas/tauriFalso.ts';
import { asentar } from '../pruebas/vigilar.ts';
import SeccionTmdb from './SeccionTmdb.svelte';

// Las condiciones de la API de TMDB piden las dos cosas, con clave o sin ella: su logotipo y el aviso.
describe('TMDB: atribución', () => {
  beforeEach(() => {
    reiniciarTauri();
    backendVacio();
  });

  for (const [caso, clave] of [['sin clave', null], ['con clave', 'a'.repeat(32)]] as const) {
    it(`${caso}, enseña el logotipo y el aviso`, async () => {
      responder('leer_clave_tmdb', clave);
      render(SeccionTmdb);
      await asentar();
      expect(screen.getByRole('img', { name: 'TMDB' })).toBeTruthy();
      expect(screen.getByText(/no está avalado, certificado ni aprobado/)).toBeTruthy();
    });
  }
});
