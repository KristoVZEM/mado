import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { fireEvent, render } from '@testing-library/svelte';
import Descargas from './Descargas.svelte';
import type { FilaDescarga } from '../lib/descargas.ts';
import { colaDescargas } from '../lib/descargas.svelte.ts';
import { nav } from '../lib/navegacion.svelte.ts';
import { backendVacio } from '../pruebas/datos.ts';
import { llamadasA, reiniciarTauri, responder } from '../pruebas/tauriFalso.ts';
import { asentar, reiniciarNavegacion, vigilarConsola } from '../pruebas/vigilar.ts';

const MB = 1024 * 1024;
const fila = (extra: Partial<FilaDescarga>): FilaDescarga => ({
  aid: 7, numero: 1, idioma: 'SUB', slug: 'frieren', titulo: 'Frieren', raiz: 'C:\\r', carpeta: 'Frieren',
  archivo: 'Frieren - 01.mp4', estado: 'completa', motivo: null, orden: 1, servidor: 'HLS', hechos: 0, total: null,
  bytes: 0, creadaEn: 0, completadaEn: 1, falta: false, ...extra,
});

const FILAS = [
  fila({ aid: 3, slug: 'spy', titulo: 'Spy x Family', numero: 4, estado: 'descargando', orden: 1, hechos: 68, total: 100 }),
  fila({ aid: 3, slug: 'spy', titulo: 'Spy x Family', numero: 5, estado: 'error', motivo: 'sin_red', orden: 2 }),
  fila({ aid: 3, slug: 'spy', titulo: 'Spy x Family', numero: 6, estado: 'pendiente', orden: 3 }),
  fila({ numero: 1, bytes: 100 * MB, orden: 4 }),
  fila({ numero: 2, bytes: 90 * MB, orden: 5, idioma: 'DUB' }),
];

const boton = (c: HTMLElement, texto: string) =>
  [...c.querySelectorAll('button')].find((b) => b.textContent?.trim() === texto || b.getAttribute('aria-label') === texto)!;

describe('Descargas', () => {
  let consola: ReturnType<typeof vigilarConsola>;
  beforeEach(() => {
    reiniciarTauri();
    reiniciarNavegacion();
    backendVacio();
    responder('descargas_listar', FILAS);
    responder('descargas_carpeta', { ruta: 'C:\\r', libre: 212 * 1024 ** 3 });
    responder('descargas_borrar', 2);
    colaDescargas.estado = { activa: { aid: 3, numero: 4, hechos: 68, total: 100, bytes: 50 * MB, velocidad: 1.8 * MB }, pausada: false, motivoCola: null, streaming: false, cambio: 1 };
    consola = vigilarConsola();
  });
  afterEach(() => {
    consola.parar();
    colaDescargas.estado = { activa: null, pausada: false, motivoCola: null, streaming: false, cambio: -1 };
  });

  it('enseña la activa con su progreso, el problema, la cola y lo descargado', async () => {
    const { container } = render(Descargas);
    await asentar();
    const texto = container.textContent!.replace(/\s+/g, ' ');
    expect(texto).toContain('190 MB · 212,0 GB libres');
    expect(texto).toContain('En curso');
    expect(texto).toContain('Spy x Family · Ep 4');
    expect(texto).toContain('68 % · 1,8 MB/s');
    expect(texto).toContain('Sin red');
    expect(texto).toContain('1 en cola');
    expect(texto).toContain('Descargadas');
    expect(texto).toContain('2 ep · 190 MB');
    expect(consola.mensajes()).toEqual([]);
  });

  it('borrar la serie pide una segunda pulsación y borra todos sus episodios', async () => {
    const { container } = render(Descargas);
    await asentar();
    await fireEvent.click(boton(container, 'Borrar las descargas de Frieren'));
    await asentar();
    expect(llamadasA('descargas_borrar')).toHaveLength(0);
    await fireEvent.click(boton(container, 'Pulsa otra vez para borrar Frieren'));
    await asentar();
    expect(llamadasA('descargas_borrar')).toEqual([{ aid: 7, numeros: null }]);
  });

  it('al desplegar una serie, ▶ abre el Reproductor con la descarga y los episodios descargados', async () => {
    const { container } = render(Descargas);
    await asentar();
    await fireEvent.click(container.querySelector('li[data-aid="7"] .desplegar')!);
    await asentar();
    expect(container.textContent).toContain('DUB');
    await fireEvent.click(boton(container, 'Reproducir el episodio 2'));
    expect(nav.superior).toMatchObject({ tipo: 'reproducir', numero: 2, numeros: [1, 2], idioma: 'DUB', origen: 'local' });
  });

  it('las acciones de la cola llaman a Rust: reintentar, quitar y pausar todo', async () => {
    const { container } = render(Descargas);
    await asentar();
    await fireEvent.click(boton(container, 'Reintentar'));
    await fireEvent.click(boton(container, 'Quitar Spy x Family · Ep 5'));
    await fireEvent.click(boton(container, 'Pausar todo'));
    await asentar();
    expect(llamadasA('descargas_reanudar')).toEqual([{ aid: 3, numero: 5 }]);
    expect(llamadasA('descargas_cancelar')).toEqual([{ aid: 3, numero: 5 }]);
    expect(llamadasA('descargas_pausar_todo')).toEqual([{ pausar: true }]);
  });

  it('con la cola en pausa por bloqueo lo dice arriba', async () => {
    colaDescargas.estado = { ...colaDescargas.estado, motivoCola: 'bloqueo' };
    const { container } = render(Descargas);
    await asentar();
    expect(container.querySelector('.aviso-cola')?.textContent).toContain('Bloqueo');
  });

  it('sin descargas, un estado vacío que lleva a la Biblioteca', async () => {
    responder('descargas_listar', []);
    colaDescargas.estado = { activa: null, pausada: false, motivoCola: null, streaming: false, cambio: 2 };
    const { container } = render(Descargas);
    await asentar();
    expect(container.textContent).toContain('No hay descargas');
  });
});
