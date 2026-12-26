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

/** Lo que puede hacer Mado en cada sistema. Las pantallas preguntan por la función, nunca por el sistema. */
export interface Funciones {
  descargas: boolean;
  /** Avisos de episodios nuevos. */
  avisos: boolean;
  /** Conectar AniList con un botón: el navegador vuelve solo a Mado. */
  botonAnilist: boolean;
  /** Ventana propia: bandeja, cierre con la X e inicio con la sesión. */
  ventana: boolean;
  /** Las versiones nuevas las instala el sistema: pregunta antes, cierra Mado al terminar y no lo vuelve a abrir. */
  instalaElSistema: boolean;
  /** Elegir y abrir carpetas. En Android no hay rutas: se eligen archivos sueltos y los de la app no se ven desde fuera. */
  carpetas: boolean;
  /** Se maneja con el dedo: nada depende del ratón, zonas de toque grandes y, en un móvil, su propia distribución. */
  tactil: boolean;
  /** Volumen propio y botón de pantalla completa. En el móvil el volumen es el del sistema y el vídeo ya la ocupa entera. */
  controlesDeEscritorio: boolean;
  /** Al ver un vídeo se esconden las barras del sistema (`mpv.pantallaDeVideo`). */
  pantallaDeVideo: boolean;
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

const ANDROID: TextosDeSistema = {
  de: 'del móvil',
  llavero: 'el almacén de claves de Android',
  // Android no tiene bandeja ni inicio con la sesión: estos ajustes no se enseñan.
  abrirAlIniciar: '',
  conLaSesion: '',
  bandeja: '',
};

/** El WebView de Android también dice «Linux»: hay que mirar «Android» antes. */
const esAndroid = (userAgent: string) => userAgent.includes('Android');

/** Los textos para el sistema que declara el navegador incrustado: WebView2 lleva «Windows NT»; WebKitGTK, «Linux». */
export function textosDeSistema(userAgent: string): TextosDeSistema {
  if (esAndroid(userAgent)) return ANDROID;
  return userAgent.includes('Windows') ? WINDOWS : OTROS;
}

export function funcionesDe(userAgent: string): Funciones {
  const escritorio = !esAndroid(userAgent);
  return {
    descargas: escritorio, avisos: escritorio, botonAnilist: escritorio, ventana: escritorio, carpetas: escritorio,
    controlesDeEscritorio: escritorio, instalaElSistema: !escritorio, pantallaDeVideo: !escritorio, tactil: !escritorio,
  };
}

const AGENTE = globalThis.navigator?.userAgent ?? '';

export const sistema: TextosDeSistema = textosDeSistema(AGENTE);
export const funciones: Funciones = funcionesDe(AGENTE);
