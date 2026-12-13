import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';
import { createRawSnippet } from 'svelte';
import { check } from '@tauri-apps/plugin-updater';
import Armazon from './Armazon.svelte';
import { actualizacion } from './lib/actualizacion.svelte.ts';
import { fuente } from './lib/fuente.svelte.ts';
import { asentar } from './pruebas/vigilar.ts';

const vacio = createRawSnippet(() => ({ render: () => '<div class="pantalla"></div>' }));

beforeEach(() => {
  Object.assign(fuente, { causa: null, descartado: false, probando: false });
  Object.assign(actualizacion, { estado: 'inactivo', version: '', porcentaje: null, descartado: false, mensaje: '', notas: null });
  vi.mocked(check).mockClear();
});

describe('aviso de la fuente en el armazón', () => {
  it('con la fuente cambiada pide una versión nueva y no ofrece reintentar', async () => {
    fuente.causa = 'cambio';
    render(Armazon, { props: { children: vacio } });
    const aviso = screen.getByRole('alert');
    expect(aviso.textContent).toMatch(/La fuente cambió/);
    expect(aviso.textContent).toMatch(/Esta versión de Mado ya no la entiende/);
    expect(screen.queryByRole('button', { name: 'Reintentar' })).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: 'Buscar versión nueva' }));
    await asentar();
    expect(vi.mocked(check)).toHaveBeenCalledTimes(1);
  });

  it('si aún no hay versión nueva lo dice en el propio aviso', async () => {
    fuente.causa = 'cambio';
    render(Armazon, { props: { children: vacio } });
    await fireEvent.click(screen.getByRole('button', { name: 'Buscar versión nueva' }));
    await asentar();
    expect(screen.getByRole('alert').textContent).toMatch(/Aún no hay versión nueva/);
  });

  it('sin red sigue ofreciendo reintentar y no busca versión nueva', () => {
    fuente.causa = 'red';
    render(Armazon, { props: { children: vacio } });
    expect(screen.getByRole('alert').textContent).toMatch(/no responde/);
    expect(screen.getByRole('button', { name: 'Reintentar' })).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Buscar versión nueva' })).toBeNull();
  });

  it('con un bloqueo del proveedor lo dice y ofrece reintentar', () => {
    fuente.causa = 'bloqueo';
    render(Armazon, { props: { children: vacio } });
    expect(screen.getByRole('alert').textContent).toMatch(/Posible bloqueo de tu proveedor/);
    expect(screen.getByRole('button', { name: 'Reintentar' })).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Buscar versión nueva' })).toBeNull();
  });

  it('la × cierra el aviso', async () => {
    fuente.causa = 'cambio';
    render(Armazon, { props: { children: vacio } });
    await fireEvent.click(screen.getByRole('button', { name: 'Cerrar el aviso' }));
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('con versión nueva y la fuente caída, las dos tarjetas van juntas en la pila flotante, fuera del contenido', () => {
    Object.assign(actualizacion, { estado: 'disponible', version: '0.18.0', descartado: false, notas: null });
    fuente.causa = 'bloqueo';
    const { container } = render(Armazon, { props: { children: vacio } });
    const pila = container.querySelector('.pila-avisos')!;
    expect(pila.querySelectorAll('.tarjeta-aviso')).toHaveLength(2);
    expect(pila.textContent).toContain('Mado 0.18.0 está lista');
    expect(pila.textContent).toContain('Posible bloqueo de tu proveedor');
    expect(container.querySelector('.contenido .tarjeta-aviso')).toBeNull();
  });
});
