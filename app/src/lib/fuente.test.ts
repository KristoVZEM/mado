import assert from 'node:assert/strict';
import { test } from 'node:test';
import { Desafio, FuenteCambio, SinRed, SinServidor } from '../../../core/src/errors.ts';
import {
  SERIES_PARA_AVISO_CAMBIO,
  causaDeFalloDeFuente,
  esCambioDeFormato,
  registrarFallo,
  textoAvisoFuente,
} from './fuente.ts';

/** Aplica una serie de fallos desde cero y devuelve la última causa y las claves acumuladas. */
function aplicar(fallos: [unknown, string | undefined][]) {
  let claves: readonly string[] = [];
  let causa = null as ReturnType<typeof registrarFallo>['causa'];
  for (const [e, clave] of fallos) ({ causa, claves } = registrarFallo(claves, e, clave));
  return { causa, claves };
}

const formato = () => new FuenteCambio('ficha: "media" no trae "episodes"');

test('el aviso de cambio salta con tres series distintas rotas por formato, no antes', () => {
  assert.equal(SERIES_PARA_AVISO_CAMBIO, 3);
  assert.equal(aplicar([[formato(), 'a'], [formato(), 'b']]).causa, null);
  const r = aplicar([[formato(), 'a'], [formato(), 'b'], [formato(), 'c']]);
  assert.equal(r.causa, 'cambio');
  assert.deepEqual(r.claves, ['a', 'b', 'c']);
});

test('la misma serie rota varias veces cuenta una sola vez (una serie borrada de la web no basta)', () => {
  const r = aplicar([[formato(), 'a'], [formato(), 'a'], [formato(), 'a'], [formato(), 'a']]);
  assert.equal(r.causa, null);
  assert.deepEqual(r.claves, ['a']);
});

test('búsqueda y catálogo cuentan como claves propias junto a las series', () => {
  assert.equal(aplicar([[formato(), 'busqueda'], [formato(), 'catalogo'], [formato(), 'death-note']]).causa, 'cambio');
});

test('sin clave no se cuenta: solo los fallos de la fuente traen una', () => {
  assert.equal(aplicar([[formato(), undefined], [formato(), undefined], [formato(), undefined]]).causa, null);
});

test('la red y el desafío siguen saliendo al momento y no tocan la cuenta', () => {
  const previas = ['a', 'b'];
  assert.deepEqual(registrarFallo(previas, new SinRed('x'), 'c'), { causa: 'red', claves: previas });
  assert.deepEqual(registrarFallo(previas, new Desafio('x'), 'c'), { causa: 'desafio', claves: previas });
  assert.deepEqual(registrarFallo(previas, new Error('fallo de la app'), 'c'), { causa: null, claves: previas });
});

test('un SinServidor solo es cambio de formato si todos sus servidores fallaron por formato', () => {
  assert.equal(esCambioDeFormato(new FuenteCambio('x')), true);
  assert.equal(esCambioDeFormato(new SinServidor('x', [new FuenteCambio('zilla'), new FuenteCambio('mp4upload')])), true);
  assert.equal(esCambioDeFormato(new SinServidor('x', [new FuenteCambio('zilla'), new SinRed('mp4upload')])), false);
  assert.equal(esCambioDeFormato(new SinServidor('x', [])), false);
  for (const otro of [new SinRed('x'), new Desafio('x'), new Error('x'), 'texto', null]) {
    assert.equal(esCambioDeFormato(otro), false);
  }
});

test('el texto del cambio dice qué pasó, qué sigue funcionando y que hace falta otra versión', () => {
  const t = textoAvisoFuente('cambio');
  assert.match(t, /cambió/);
  assert.match(t, /Biblioteca, Historial y Emisión siguen funcionando/);
  assert.match(t, /versión/);
  assert.notEqual(t, textoAvisoFuente('red'));
});

test('un desafío y una falta de respuesta son bloqueos de la fuente; lo demás no', () => {
  assert.equal(causaDeFalloDeFuente(new Desafio('x')), 'desafio');
  assert.equal(causaDeFalloDeFuente(new SinRed('x')), 'red');
  for (const otro of [new FuenteCambio('x'), new SinServidor('x', []), new Error('x'), 'texto', null, undefined]) {
    assert.equal(causaDeFalloDeFuente(otro), null);
  }
});

test('cada causa tiene su texto, que dice qué sigue funcionando y qué probar', () => {
  const red = textoAvisoFuente('red');
  const desafio = textoAvisoFuente('desafio');
  assert.notEqual(red, desafio);
  for (const t of [red, desafio]) {
    assert.match(t, /Biblioteca, Historial y Emisión siguen funcionando/);
    assert.match(t, /de red|otra red/);
  }
  assert.match(desafio, /Cloudflare/);
});
