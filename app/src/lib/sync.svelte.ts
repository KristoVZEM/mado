import { untrack } from 'svelte';
import { entradaDe, guardarEntradas, listaUsuario, obtenerUsuario } from '../../../core/src/index.ts';
import type { Plan } from '../../../core/src/index.ts';
import { clienteCuenta, olvidarTokenEnMemoria } from './anilistCliente.ts';
import {
  aplicarBajadas,
  borrarCuenta,
  borrarTokenAnilist,
  estadoDatos,
  fijarVinculo,
  guardarAjuste,
  leerAjuste,
  guardarCuenta,
  guardarTokenAnilist,
  leerCuenta,
  marcarSincronizada,
  seriesParaSync,
  vinculosAuto,
  type Cuenta,
} from './datos.ts';
import { textoDeError } from './errores.ts';
import { crearSincronizador, type ResumenSync } from './sincronizacion.ts';
import { repasarSiHaceFalta } from './repaso.ts';

export const sync = $state<{
  cuenta: Cuenta | null;
  fase: 'reposo' | 'trabajando' | 'vista-previa' | 'error';
  mensaje: string;
  plan: Plan | null;
  /** Sube cada vez que AniList cambia algo en la base: las pantallas abiertas lo miran para volver a leerla. */
  bajadas: number;
}>({ cuenta: null, fase: 'reposo', mensaje: '', plan: null, bajadas: 0 });

async function desconectarPorToken() {
  await borrarTokenAnilist().catch(() => {});
  olvidarTokenEnMemoria();
  await borrarCuenta().catch(() => {});
  sync.cuenta = null;
}

const sincronizador = crearSincronizador({
  cuenta: leerCuenta,
  locales: (aid) => seriesParaSync(aid),
  remotos: (userId) => listaUsuario(clienteCuenta, userId),
  remotoDe: (anilistId) => entradaDe(clienteCuenta, anilistId),
  subir: (cambios) => guardarEntradas(clienteCuenta, cambios),
  bajar: async (bajadas) => {
    const n = await aplicarBajadas(bajadas);
    sync.bajadas++;
    return n;
  },
  marcarSincronizada,
  alDesautorizar: desconectarPorToken,
  ahora: () => Date.now(),
});

export const urlDeAutorizacion = (clientId: number) =>
  `https://anilist.co/api/v2/oauth/authorize?client_id=${clientId}&response_type=token`;

export async function cargarCuenta() {
  try {
    sync.cuenta = await leerCuenta();
  } catch (e) {
    console.error(e);
    sync.cuenta = null;
  }
}

function textoResumen(r: ResumenSync): string {
  const base = `${r.subidas} subidas, ${r.bajadas} bajadas, ${r.conflictos} conflictos`;
  return r.fallos > 0 ? `${base}; ${r.fallos} series fallaron y se reintentarán` : base;
}

function fallo(e: unknown, accion = 'sincronizar') {
  console.error(e instanceof Error ? e.name : e);
  sync.fase = 'error';
  sync.mensaje =
    e instanceof Error && e.name === 'NoAutorizado'
      ? 'AniList rechazó el token. Vuelve a conectar la cuenta.'
      : `No se pudo ${accion}: ${textoDeError(e)}`;
}

/** Conecta la cuenta con el token pegado. Si algo falla, no queda nada guardado. */
export async function conectar(token: string) {
  sync.fase = 'trabajando';
  sync.mensaje = 'Comprobando el token…';
  try {
    await guardarTokenAnilist(token);
    olvidarTokenEnMemoria();
    const usuario = await obtenerUsuario(clienteCuenta);
    await guardarCuenta(usuario.id, usuario.nombre);
    sync.cuenta = await leerCuenta();
    sync.fase = 'reposo';
    sync.mensaje = `Conectado como ${usuario.nombre}.`;
  } catch (e) {
    await borrarTokenAnilist().catch(() => {});
    olvidarTokenEnMemoria();
    fallo(e, 'conectar');
  }
}

export async function desconectar() {
  await desconectarPorToken();
  sync.fase = 'reposo';
  sync.mensaje = 'Cuenta desconectada. Tus datos locales no cambiaron.';
}

/** Botón «Sincronizar ahora». La primera vez muestra la vista previa en lugar de aplicar. */
export async function sincronizarAhora() {
  sync.fase = 'trabajando';
  sync.mensaje = 'Sincronizando…';
  try {
    const r = await sincronizador.sincronizar();
    if (r === 'sin-cuenta') {
      sync.fase = 'reposo';
      sync.mensaje = 'Conecta tu cuenta primero.';
    } else if (r === 'primera') {
      sync.plan = await sincronizador.previsualizar();
      sync.fase = 'vista-previa';
      sync.mensaje = '';
    } else {
      sync.cuenta = await leerCuenta();
      sync.fase = 'reposo';
      sync.mensaje = textoResumen(r);
    }
  } catch (e) {
    fallo(e);
  }
}

export async function confirmarVistaPrevia() {
  if (!sync.plan) return;
  sync.fase = 'trabajando';
  sync.mensaje = 'Sincronizando…';
  try {
    const r = await sincronizador.aplicar(sync.plan);
    sync.plan = null;
    sync.cuenta = await leerCuenta();
    sync.fase = 'reposo';
    sync.mensaje = textoResumen(r);
  } catch (e) {
    fallo(e);
  }
}

export function cancelarVistaPrevia() {
  sync.plan = null;
  sync.fase = 'reposo';
  sync.mensaje = 'No se cambió nada.';
}

/**
 * Repasa los vínculos automáticos (una vez por versión de reglas). Va antes de sincronizar: un vínculo
 * que ya no es firme no debe escribir en AniList. Nunca lanza.
 */
export async function repasarVinculosAlAbrir() {
  try {
    if (await estadoDatos()) return;
    const rebajas = await repasarSiHaceFalta({
      vinculos: vinculosAuto,
      rebajar: async (serie, anilistId, confianza) => void (await fijarVinculo(serie, anilistId, confianza, 'auto')),
      version: async () => Number((await leerAjuste('anilist_repaso_version')) ?? 0) || 0,
      guardarVersion: (n) => guardarAjuste('anilist_repaso_version', String(n)),
    });
    if (rebajas && rebajas.length > 0) console.info(`repaso de vínculos: ${rebajas.length} pasaron a dudosos`);
  } catch (e) {
    console.error('repaso de vínculos:', e instanceof Error ? e.name : e);
  }
}

/** Refleja en Ajustes el resultado de una sincronización que nadie pidió a mano. */
async function anotarResultado(r: ResumenSync | 'primera' | 'sin-cuenta') {
  if (typeof r !== 'object') return;
  sync.cuenta = await leerCuenta().catch(() => sync.cuenta);
  if (sync.fase === 'error') sync.fase = 'reposo';
  sync.mensaje = textoResumen(r);
}

/** Al abrir la app: solo si hay cuenta y ya hubo una primera sincronización confirmada. Nunca lanza. */
export async function sincronizarAlAbrir() {
  try {
    if (await estadoDatos()) return;
    await cargarCuenta();
    if (!sync.cuenta || sync.cuenta.ultimaSync === null) return;
    // Si falla (sin red, AniList caído), se reintenta a los 30 s, 2 min, 10 min y 30 min.
    await sincronizador.sincronizarConReintentos(anotarResultado);
  } catch (e) {
    console.error(e instanceof Error ? e.name : e);
  }
}

/**
 * Mientras la app siga abierta, al volver a ella (visibilidad o foco) baja lo que cambió en otro equipo: un móvil puede
 * pasar días sin cerrarla. Dura lo que la app; devuelve cómo dejar de escuchar.
 */
export function sincronizarAlVolver(): () => void {
  const alVolver = () => {
    if (document.visibilityState === 'hidden') return;
    sincronizador.sincronizarAlVolver(anotarResultado).catch((e) => console.error(e instanceof Error ? e.name : e));
  };
  document.addEventListener('visibilitychange', alVolver);
  window.addEventListener('focus', alVolver);
  return () => {
    document.removeEventListener('visibilitychange', alVolver);
    window.removeEventListener('focus', alVolver);
  };
}

/**
 * Llama a `leer` cada vez que una sincronización cambia la base mientras la pantalla está abierta (no al montarla).
 * Se usa al crear el componente, como un `$effect`.
 */
export function alBajarCambios(leer: () => unknown) {
  let vistas = sync.bajadas;
  $effect(() => {
    if (sync.bajadas === vistas) return;
    vistas = sync.bajadas;
    untrack(leer);
  });
}

/** Avisa de que una serie cambió (estado o episodio visto). Nunca lanza ni espera. */
export function avisarCambio(aid: number) {
  try {
    sincronizador.avisarCambio(aid);
  } catch (e) {
    console.error(e);
  }
}
