import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render } from '@testing-library/svelte';
import MenuSerie from './MenuSerie.svelte';
import { asentar } from '../../pruebas/vigilar.ts';

function montar(extra: Record<string, unknown> = {}) {
  const props = {
    titulo: 'Dandadan', estado: 1, favorito: false, abierto: true,
    alAbrir: vi.fn(), alCerrar: vi.fn(), alReproducir: vi.fn(), alCambiarEstado: vi.fn(), alAlternarFavorito: vi.fn(), alQuitar: vi.fn(),
    cargarPrincipal: vi.fn(async () => ({ tipo: 'continuar' as const, numero: 6 })),
    ...extra,
  };
  return { ...render(MenuSerie, props), props };
}

describe('MenuSerie', () => {
  it('ofrece continuar con el episodio calculado y marca el estado actual', async () => {
    const { container, props } = montar();
    await asentar();
    const botones = [...container.querySelectorAll('[role="menu"] button')];
    expect(botones[0].textContent).toContain('Continuar Ep. 6');
    const viendo = botones.find((b) => b.textContent?.includes('Viendo'))!;
    expect(viendo.getAttribute('aria-checked')).toBe('true');
    await fireEvent.click(botones[0]);
    expect(props.alReproducir).toHaveBeenCalledWith(6);
  });

  it('«Quitar de la biblioteca» pide un segundo clic', async () => {
    const { container, props } = montar();
    await asentar();
    const quitar = () => [...container.querySelectorAll('button')].find((b) => /Quitar de la biblioteca|¿Quitar\?/.test(b.textContent ?? ''))!;
    await fireEvent.click(quitar());
    expect(props.alQuitar).not.toHaveBeenCalled();
    expect(quitar().textContent).toContain('¿Quitar? Pulsa otra vez');
    await fireEvent.click(quitar());
    expect(props.alQuitar).toHaveBeenCalledTimes(1);
  });

  it('sin estado no ofrece quitar; si falla el cálculo, no ofrece continuar', async () => {
    const { container } = montar({ estado: null, cargarPrincipal: vi.fn(async () => { throw new Error('red'); }) });
    const errores = vi.spyOn(console, 'error').mockImplementation(() => {});
    await asentar();
    expect(container.textContent).not.toContain('Quitar de la biblioteca');
    expect(container.textContent).not.toContain('Continuar');
    errores.mockRestore();
  });

  it('mientras calcula el episodio, «Continuar» no actúa pero tiene el foco', async () => {
    let resolver!: (p: { tipo: 'continuar'; numero: number }) => void;
    const { container, props } = montar({ cargarPrincipal: vi.fn(() => new Promise((r) => (resolver = r))) });
    await asentar();
    const continuar = container.querySelector<HTMLElement>('[role="menu"] button')!;
    expect(continuar.textContent).toContain('Continuar');
    expect(continuar.getAttribute('aria-disabled')).toBe('true');
    expect(continuar.hasAttribute('disabled')).toBe(false);
    expect(document.activeElement).toBe(continuar);
    await fireEvent.click(continuar);
    expect(props.alReproducir).not.toHaveBeenCalled();
    resolver({ tipo: 'continuar', numero: 6 });
    await asentar();
    expect(container.querySelector('[role="menu"] button')!.getAttribute('aria-disabled')).toBe('false');
    expect(document.activeElement).toBe(continuar);
  });

  it('ocupado: todas las acciones quedan inertes pero enfocables', async () => {
    const { container, props } = montar({ ocupado: true });
    await asentar();
    const botones = [...container.querySelectorAll<HTMLElement>('[role="menu"] button')];
    expect(botones.every((b) => b.getAttribute('aria-disabled') === 'true' && !b.hasAttribute('disabled'))).toBe(true);
    expect(document.activeElement).toBe(botones[0]);
    for (const b of botones) await fireEvent.click(b);
    expect(props.alReproducir).not.toHaveBeenCalled();
    expect(props.alCambiarEstado).not.toHaveBeenCalled();
    expect(props.alAlternarFavorito).not.toHaveBeenCalled();
    expect(props.alQuitar).not.toHaveBeenCalled();
  });

  it('si el cálculo falla con el foco en «Continuar», el foco pasa al primer ítem que queda (no a body)', async () => {
    let rechazar!: (e: Error) => void;
    const errores = vi.spyOn(console, 'error').mockImplementation(() => {});
    const { container } = montar({ cargarPrincipal: vi.fn(() => new Promise((_, r) => (rechazar = r))) });
    await asentar();
    expect(document.activeElement?.textContent).toContain('Continuar');
    rechazar(new Error('red'));
    await asentar();
    expect(container.textContent).not.toContain('Continuar');
    expect(document.activeElement?.getAttribute('role')).toBe('menuitemradio');
    expect(document.activeElement?.textContent?.trim()).toBe('Viendo');
    errores.mockRestore();
  });

  it('si no hay episodio que ofrecer con el foco en «Continuar», también pasa al primer ítem', async () => {
    let resolver!: (p: null) => void;
    montar({ cargarPrincipal: vi.fn(() => new Promise((r) => (resolver = r))) });
    await asentar();
    resolver(null);
    await asentar();
    expect(document.activeElement?.getAttribute('role')).toBe('menuitemradio');
    expect(document.activeElement?.textContent?.trim()).toBe('Viendo');
  });

  it('con otra serie abriéndose, solo «Continuar» queda inerte; el resto responde', async () => {
    const { container, props } = montar({ otraAbriendose: true });
    await asentar();
    const botones = [...container.querySelectorAll<HTMLElement>('[role="menu"] button')];
    expect(botones[0].textContent).toContain('Continuar Ep. 6');
    expect(botones[0].getAttribute('aria-disabled')).toBe('true');
    await fireEvent.click(botones[0]);
    expect(props.alReproducir).not.toHaveBeenCalled();
    const considerando = botones.find((b) => b.textContent?.includes('Considerando'))!;
    expect(considerando.getAttribute('aria-disabled')).toBe('false');
    await fireEvent.click(considerando);
    expect(props.alCambiarEstado).toHaveBeenCalledWith(2);
  });
  describe('descargas', () => {
    const boton = (c: HTMLElement, re: RegExp) => [...c.querySelectorAll('button')].find((b) => re.test(b.textContent ?? ''))!;
    const descargas = (extra: Record<string, unknown> = {}) => ({
      faltan: vi.fn(async () => 3), tiene: true, alDescargarTodo: vi.fn(), alBorrar: vi.fn(), ...extra,
    });

    it('«Descargar todo» dice cuántos faltan y avisa', async () => {
      const d = descargas();
      const { container } = montar({ descargas: d });
      await asentar();
      const b = boton(container, /Descargar todo/);
      expect(b.textContent).toContain('(3 ep)');
      await fireEvent.click(b);
      expect(d.alDescargarTodo).toHaveBeenCalledTimes(1);
    });

    it('sin la lista guardada, «Descargar todo» queda inerte y explica por qué', async () => {
      const d = descargas({ faltan: vi.fn(async () => null) });
      const { container } = montar({ descargas: d });
      await asentar();
      const b = boton(container, /Descargar todo/);
      expect(b.getAttribute('aria-disabled')).toBe('true');
      expect(b.title).toBe('Abre la serie para cargar sus episodios');
      await fireEvent.click(b);
      expect(d.alDescargarTodo).not.toHaveBeenCalled();
    });

    it('«Borrar descargas» solo si la serie tiene alguna, y con un segundo clic', async () => {
      const d = descargas();
      const { container } = montar({ descargas: d });
      await asentar();
      await fireEvent.click(boton(container, /Borrar descargas/));
      expect(d.alBorrar).not.toHaveBeenCalled();
      await fireEvent.click(boton(container, /¿Borrar\? Pulsa otra vez/));
      expect(d.alBorrar).toHaveBeenCalledTimes(1);
      const { container: sin } = montar({ descargas: descargas({ tiene: false }) });
      await asentar();
      expect(sin.textContent).not.toContain('Borrar descargas');
    });

    it('sin la prop no aparecen las acciones de descarga', async () => {
      const { container } = montar();
      await asentar();
      expect(container.textContent).not.toContain('Descargar todo');
    });
  });
});
