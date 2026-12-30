/**
 * Deja solo el `.woff2` en el CSS de @fontsource. Todos los WebView en los que corre Mado lo entienden, y el `.woff`
 * de reserva eran 3,9 MB que se empaquetaban sin usarse nunca.
 */
export function quitarWoff() {
  return {
    name: 'mado:quitar-woff',
    enforce: 'pre' as const,
    transform(codigo: string, id: string) {
      if (!/@fontsource[\\/].*\.css$/.test(id.split('?')[0])) return null;
      return { code: codigo.replace(/,\s*url\([^)]*\.woff\)\s*format\('woff'\)/g, ''), map: null };
    },
  };
}
