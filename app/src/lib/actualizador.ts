import { Channel, invoke } from '@tauri-apps/api/core';
import { check, type DownloadEvent } from '@tauri-apps/plugin-updater';
import { funciones } from './sistema.ts';

/** Una versión más nueva que la instalada. */
export interface VersionNueva {
  version: string;
  /** Las novedades. Vienen de un archivo sin firmar. */
  body?: string | null;
  /** Descarga y comprueba la firma: si no es correcta, falla. */
  download(avisar: (e: DownloadEvent) => void): Promise<void>;
  /** En Windows cierra la app. En Android pregunta el sistema: `false` es que se canceló. */
  install(): Promise<boolean | void>;
}

/** Pregunta si hay una versión nueva. El complemento de Tauri no instala en Android; allí lo hace Mado. */
export async function buscarVersion(): Promise<VersionNueva | null> {
  if (!funciones.instalaElSistema) return check();
  const nueva = await invoke<{ version: string; body: string | null } | null>('actualizacion_buscar');
  return nueva && {
    ...nueva,
    download: (avisar) => {
      const avance = new Channel<DownloadEvent>();
      avance.onmessage = avisar;
      return invoke('actualizacion_descargar', { avance });
    },
    install: () => invoke<boolean>('actualizacion_instalar'),
  };
}
