import assert from 'node:assert/strict';
import { test } from 'node:test';
import { aplicarEvento, type EstadoReproductor, type EventoMpv } from './eventosMpv.ts';

function estado(): EstadoReproductor {
  return {
    pausa: false, posicion: 0, duracion: 0, terminado: false, falloCarga: false, sinDecodificador: false, flotante: false, volumen: 100, velocidad: 1,
    silencio: false, pausadoPorCache: false, saltando: false, almacenadoHasta: null,
  };
}

const prop = (nombre: Extract<EventoMpv, { tipo: 'propiedad' }>['nombre'], valor: boolean | number | null): EventoMpv =>
  ({ tipo: 'propiedad', nombre, valor });

test('cada propiedad observada llega a su campo', () => {
  const e = estado();
  aplicarEvento(e, prop('pause', true));
  aplicarEvento(e, prop('time-pos', 12.5));
  aplicarEvento(e, prop('duration', 1440));
  aplicarEvento(e, prop('eof-reached', true));
  aplicarEvento(e, prop('volume', 40));
  aplicarEvento(e, prop('mute', true));
  aplicarEvento(e, prop('speed', 1.5));
  aplicarEvento(e, prop('paused-for-cache', true));
  aplicarEvento(e, prop('seeking', true));
  aplicarEvento(e, prop('demuxer-cache-time', 90));
  assert.deepEqual(e, {
    pausa: true, posicion: 12.5, duracion: 1440, terminado: true, falloCarga: false, sinDecodificador: false, flotante: false, volumen: 40, velocidad: 1.5,
    silencio: true, pausadoPorCache: true, saltando: true, almacenadoHasta: 90,
  });
});

test('null: la posición, el volumen y la velocidad se conservan; la duración pasa a 0; lo almacenado a null', () => {
  const e = estado();
  e.posicion = 30;
  e.duracion = 1400;
  e.almacenadoHasta = 50;
  aplicarEvento(e, prop('time-pos', null));
  aplicarEvento(e, prop('volume', null));
  aplicarEvento(e, prop('speed', null));
  aplicarEvento(e, prop('duration', null));
  aplicarEvento(e, prop('demuxer-cache-time', null));
  assert.equal(e.posicion, 30);
  assert.equal(e.volumen, 100);
  assert.equal(e.velocidad, 1);
  assert.equal(e.duracion, 0);
  assert.equal(e.almacenadoHasta, null);
});

test('solo un fin con motivo error es un fallo de carga', () => {
  for (const motivo of ['eof', 'stop', 'quit', 'redirect', 'otro'] as const) {
    const e = estado();
    aplicarEvento(e, { tipo: 'fin', motivo });
    assert.equal(e.falloCarga, false, motivo);
  }
  const e = estado();
  aplicarEvento(e, { tipo: 'fin', motivo: 'error' });
  assert.equal(e.falloCarga, true);
});
