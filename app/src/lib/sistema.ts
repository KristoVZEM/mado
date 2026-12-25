/** Los nombres que cambian en los textos según el sistema donde está instalada la app. */
export interface TextosDeSistema {
  /** «…el modo claro u oscuro {de}», «las notificaciones {de}». */
  de: string;
  /** Dónde se guardan el token y las claves. */
  llavero: string;
  /** Título del ajuste que abre la app con la sesión. */
  abrirAlIniciar: string;
  /** «No se pudo cambiar el inicio {conLaSesion}». */
  conLaSesion: string;
  /** Lo que hay que saber de la bandeja además de lo común, o vacío. */
  bandeja: string;
}

const WINDOWS: TextosDeSistema = {
  de: 'de Windows',
  llavero: 'el almacén de credenciales de Windows',
  abrirAlIniciar: 'Abrir al iniciar Windows',
  conLaSesion: 'con Windows',
  bandeja: '',
};

const OTROS: TextosDeSistema = {
  de: 'del sistema',
  llavero: 'el llavero del sistema',
  abrirAlIniciar: 'Abrir al iniciar sesión',
  conLaSesion: 'con la sesión',
  // Algunos escritorios (GNOME en Fedora) no enseñan iconos en la bandeja si no se añade una extensión.
  bandeja: ' Si tu escritorio no muestra el icono, abre Mado otra vez para recuperar la ventana.',
};

/** Los textos para el sistema que declara el navegador incrustado: WebView2 lleva «Windows NT»; WebKitGTK, «Linux». */
export function textosDeSistema(userAgent: string): TextosDeSistema {
  return userAgent.includes('Windows') ? WINDOWS : OTROS;
}

export const sistema: TextosDeSistema = textosDeSistema(globalThis.navigator?.userAgent ?? '');
