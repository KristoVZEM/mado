import { describe, expect, it } from 'vitest';
import { render } from '@testing-library/svelte';
import EstadoDescarga from './EstadoDescarga.svelte';
import type { FilaDescarga } from '../descargas.ts';

const fila = (extra: Partial<FilaDescarga>): FilaDescarga => ({
  aid: 1, numero: 3, idioma: 'DUB', slug: 's', titulo: 'S', raiz: 'C:\\r', carpeta: 'S', archivo: 'S - 03 (DUB).mp4',
  estado: 'completa', motivo: null, orden: 1, servidor: null, hechos: 0, total: null, bytes: 97 * 1024 * 1024,
  creadaEn: 0, completadaEn: 1, falta: false, ...extra,
});
const icono = (c: HTMLElement) => c.querySelector<HTMLElement>('.estado-descarga');

describe('EstadoDescarga', () => {
  it('sin fila no pinta nada', () => {
    const { container } = render(EstadoDescarga, { fila: undefined });
    expect(icono(container)).toBeNull();
  });

  it('descargado: flecha con idioma y tamaño en el tooltip', () => {
    const { container } = render(EstadoDescarga, { fila: fila({}) });
    expect(icono(container)!.dataset.tipo).toBe('descargado');
    expect(icono(container)!.title).toBe('Descargado · DUB · 97 MB');
  });

  it('la activa: anillo con su porcentaje', () => {
    const { container } = render(EstadoDescarga, {
      fila: fila({ estado: 'descargando' }),
      activa: { aid: 1, numero: 3, hechos: 68, total: 100, bytes: 0, velocidad: 0 },
    });
    expect(icono(container)!.dataset.tipo).toBe('bajando');
    expect(icono(container)!.title).toBe('Descargando · 68 %');
  });

  it('en cola: reloj; con problema o sin archivo: triángulo con el motivo', () => {
    expect(icono(render(EstadoDescarga, { fila: fila({ estado: 'pendiente' }) }).container)!.dataset.tipo).toBe('cola');
    const error = icono(render(EstadoDescarga, { fila: fila({ estado: 'error', motivo: 'bloqueo' }) }).container)!;
    expect(error.dataset.tipo).toBe('problema');
    expect(error.title).toContain('proveedor');
    const falta = icono(render(EstadoDescarga, { fila: fila({ falta: true }) }).container)!;
    expect(falta.dataset.tipo).toBe('problema');
  });
});
