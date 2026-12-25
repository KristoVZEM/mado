import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { enviarAviso } from './avisosApp.ts';
import { avisoTerminadas } from './avisosDescargas.ts';

/** Episodios de la última racha terminada, hasta que se cierre su tarjeta. */
export const terminadas = $state<{ n: number | null }>({ n: null });

/**
 * Escucha `descargas://terminadas` (Rust lo emite al vaciarse la cola). Tarjeta siempre; con la ventana en la bandeja,
 * además una notificación del sistema. `isVisible`, no `document.hidden`: en la bandeja WebView2 no lo cambia.
 */
export function montarAvisosDescargas(): Promise<() => void> {
  return listen<number>('descargas://terminadas', async ({ payload }) => {
    terminadas.n = payload;
    const visible = await getCurrentWindow().isVisible().catch(() => true);
    if (visible) return;
    const texto = avisoTerminadas(payload);
    await enviarAviso({ titulo: texto.titulo, cuerpo: texto.detalle }).catch((e) => console.error('aviso de descargas:', e));
  });
}
