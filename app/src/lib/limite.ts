/** Rechaza si `p` no responde en `ms`; el temporizador se limpia siempre. */
export function conLimite<T>(p: Promise<T>, ms: number): Promise<T> {
  let temporizador: ReturnType<typeof setTimeout>;
  const limite = new Promise<never>((_, rechazar) => {
    temporizador = setTimeout(() => rechazar(new Error('no respondió a tiempo')), ms);
  });
  return Promise.race([p, limite]).finally(() => clearTimeout(temporizador));
}
