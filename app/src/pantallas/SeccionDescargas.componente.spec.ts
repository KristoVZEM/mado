import { beforeEach, describe, expect, it } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';
import SeccionDescargas from './SeccionDescargas.svelte';
import { backendVacio } from '../pruebas/datos.ts';
import { llamadasA, reiniciarTauri, responder } from '../pruebas/tauriFalso.ts';
import { asentar } from '../pruebas/vigilar.ts';

const GB = 1024 ** 3;

describe('SeccionDescargas', () => {
  beforeEach(() => {
    reiniciarTauri();
    backendVacio();
    responder('descargas_carpeta', { ruta: 'D:\\Anime', libre: 212 * GB });
  });

  it('enseña la carpeta y el espacio libre; «Cambiar…» la elige Rust y nunca se guarda desde la ventana', async () => {
    responder('elegir_carpeta_descargas', { ruta: 'E:\\Series', libre: 3 * GB });
    render(SeccionDescargas);
    await asentar();
    expect(document.body.textContent).toContain('D:\\Anime · 212,0 GB libres');
    await fireEvent.click(screen.getByRole('button', { name: 'Cambiar…' }));
    await asentar();
    expect(llamadasA('elegir_carpeta_descargas')).toHaveLength(1);
    expect(llamadasA('guardar_ajuste')).toHaveLength(0);
    expect(document.body.textContent).toContain('E:\\Series · 3,0 GB libres');
  });

  it('«Abrir» abre la carpeta raíz', async () => {
    render(SeccionDescargas);
    await asentar();
    await fireEvent.click(screen.getByRole('button', { name: 'Abrir la carpeta de descargas' }));
    expect(llamadasA('abrir_carpeta_descargas')).toEqual([{ aid: null }]);
  });

  it('dentro de OneDrive avisa de que los vídeos se subirán a la nube', async () => {
    responder('descargas_carpeta', { ruta: 'C:\\Users\\k\\OneDrive\\Vídeos\\Mado', libre: null });
    render(SeccionDescargas);
    await asentar();
    expect(document.body.textContent).toContain('Está dentro de OneDrive');
  });
});
