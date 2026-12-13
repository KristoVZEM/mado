import { Desafio, FuenteCambio, SinConexion, SinRed, SinServidor } from '../../../core/src/errors.ts';
import type { CausaFuente } from './fuente.ts';

/**
 * Mensaje legible para el usuario. No incluye el texto interno del error: puede llevar rutas o
 * tokens. El detalle va al registro de la app (donde se anota el error original).
 * `causaFuente` es la del aviso de la fuente: con un bloqueo del proveedor ya detectado, un fallo de conexión no
 * sugiere revisar la conexión, que está bien (lo contrario de lo que dice la tarjeta).
 */
export function mensajeDeError(e: unknown, causaFuente?: CausaFuente | null): string {
  if (e instanceof SinConexion && causaFuente === 'bloqueo') {
    return 'Sin respuesta de la fuente: posible bloqueo de tu proveedor.';
  }
  if (e instanceof SinRed) {
    return 'Sin respuesta de la fuente. Revisa la conexión o prueba con otra red.';
  }
  if (e instanceof Desafio) {
    return 'La fuente pidió un desafío de Cloudflare y no se puede continuar ahora. Prueba a cambiar de red y reintenta.';
  }
  if (e instanceof FuenteCambio) {
    return 'La fuente cambió su formato. Hay que actualizar el cliente.';
  }
  if (e instanceof SinServidor) {
    if (e.causas.length === 0) {
      return 'Este episodio no tiene servidores disponibles en el idioma elegido.';
    }
    return `Ningún servidor pudo reproducir este episodio (${e.causas.length} intentos fallidos).`;
  }
  return 'Error inesperado. El detalle está en el registro (Ajustes > Datos y red).';
}

/** Los rechazos de `invoke` llegan como texto; el resto de errores pasan por `mensajeDeError`. */
export const textoDeError = (e: unknown) => (typeof e === 'string' ? e : mensajeDeError(e));
