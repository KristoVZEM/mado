import assert from 'node:assert/strict';
import { test } from 'node:test';
import { VIGENCIA_ENCONTRADA_MS, VIGENCIA_NO_ESTA_MS, vigente } from './fuenteObra.ts';

const serie = { aid: 1, slug: 's', titulo: 'S' };

test('lo encontrado vale 30 días; lo que no está, 3; nada guardado no vale', () => {
  assert.equal(vigente(null, 1000), false);
  assert.equal(vigente({ serie, comprobadoEn: 0 }, VIGENCIA_ENCONTRADA_MS - 1), true);
  assert.equal(vigente({ serie, comprobadoEn: 0 }, VIGENCIA_ENCONTRADA_MS), false);
  assert.equal(vigente({ serie: null, comprobadoEn: 0 }, VIGENCIA_NO_ESTA_MS - 1), true);
  assert.equal(vigente({ serie: null, comprobadoEn: 0 }, VIGENCIA_NO_ESTA_MS), false);
});
