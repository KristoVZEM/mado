# Cambios

Lo que cambia en cada versión, de la más nueva a la más antigua. Cada versión es una etiqueta de git (`v0.10.0`).

## Cómo se numera

`MAYOR.MENOR.PARCHE`. Mientras el primer número sea 0, la app está en desarrollo.

- **Parche** (`0.9.0` a `0.9.1`): solo arreglos.
- **Menor** (`0.9.1` a `0.10.0`): algo nuevo o un cambio visible. Después de `0.9` viene `0.10`, no `1.0`: los
  números no son decimales.

## 0.27.0 — 2027-01-01

Tu lista de AniList llega sola a Mado, en cualquier equipo donde conectes tu cuenta.

### Nuevo

- **Mado añade las series de tu lista de AniList que no están en el equipo,** con su estado y sus episodios vistos. Las
  busca en segundo plano después de sincronizar. Con una lista larga, la primera vez puede tardar más de media hora; si
  cierras Mado, sigue más tarde. Si ya tenías la cuenta conectada, empieza al actualizar.
- **Ajustes, en Cuentas, enseña cómo va la búsqueda** y cuántas series se añadieron. Mado solo añade una serie si está
  seguro de haber encontrado la correcta. Las demás salen en «Ver cuáles»: al pulsar una, se busca en el Catálogo para
  que la añadas a mano.

### Cambia

- **Si sigues la segunda parte de una serie, la primera se completa sola.** Pasa con las series que juntan varias partes
  en una sola ficha: si la primera está en Considerando, o en Viendo sin ningún episodio visto, se completa en Mado y en
  AniList cuando ves el segundo episodio de la parte siguiente.
- **Las series que llegan de tu lista se sincronizan como las demás.** Por ejemplo, si una está Completada en AniList con
  menos episodios vistos que el total, Mado marca todos como vistos también allí.

## 0.26.0 — 2026-12-31

Mado carga antes en casi todas partes y tiene un reproductor nuevo en el móvil y la tablet.

### Nuevo

- **Reproductor nuevo en el móvil y la tablet.** El título va arriba, la pausa y los saltos en el centro, y abajo quedan
  la barra, el tiempo que falta y una fila de botones que dicen lo que hacen.
- **Panel de episodios dentro del reproductor,** en el móvil y la tablet. Enseña la imagen de cada episodio y si
  ya lo viste, y permite cambiar de uno a otro sin salir del vídeo. Sustituye al botón de episodio anterior.
- **Mientras carga el episodio se ve el logo de Mado,** en lugar de un texto sobre fondo negro. Sale en todos los
  sistemas.

### Cambia

- **Los episodios se abren antes.** Mado encuentra el vídeo en menos tiempo y, cerca del final, deja preparado el
  episodio siguiente.
- **Emisión enseña las primeras series mucho antes.** Se prepara al abrir Mado, sin esperar a que entres.
- **El Catálogo y las fichas ya visitadas enseñan enseguida lo que tenían guardado,** y se actualizan después.
- **En el móvil y la tablet, el idioma y el servidor se eligen juntos, en un solo panel.**
- **Mado ocupa un poco menos de espacio.**

## 0.25.1 — 2026-12-29

El escritorio ya no se ve a través de la ventana de Mado.

### Arreglado

- **Al agrandar la ventana ya no se transparentan los bordes.** Pasaba en Windows y en Linux: por un instante se veía
  el escritorio, o lo que hubiera detrás, por los bordes derecho e inferior.
- **En Linux, la ventana ya no aparece transparente al abrir Mado.** Por un instante se veía así la ventana entera.

## 0.25.0 — 2026-12-27

Mado sincroniza bien con AniList las series que juntan dos partes en una página, y las que quitas de tu lista ya no vuelven.

### Nuevo

- **Cada parte se sincroniza con su propia ficha de AniList.** Algunas series, como Spy x Family, están en una sola página,
  pero AniList las separa en dos. Mado solo actualizaba la primera y daba la serie por completada a la mitad. Ahora reconoce
  las partes, apunta cada episodio en la que le toca y completa la serie al terminar la última.

### Cambia

- **La Biblioteca y los avisos cuentan los episodios de todas las partes,** no solo los de la primera.
- **Al actualizar, Mado repasa una vez las series que ya tenías.** Si conectaste AniList, las segundas partes que ya viste se
  añaden a tu lista de allí, y las que tenías vistas allí se marcan en Mado.

### Arreglado

- **Las series que quitas ya no vuelven solas.** Si seguían en tu lista de AniList, la sincronización las ponía otra vez.
  Quitar una serie solo afecta al equipo en el que lo haces: en AniList y en los demás no cambia nada.

## 0.24.1 — 2026-12-27

Un arreglo al abrir Mado en Android. En Windows y Linux no hay novedades.

### Arreglado

- **En Android, Mado ya no se abre sin leer tus ajustes.** A veces los pedía antes de tiempo y usaba los valores de fábrica.
  Lo vimos en el primer arranque después de instalar, cuando todavía no hay nada guardado. No se perdía ningún dato.

## 0.24.0 — 2026-12-26

Conectar la cuenta de AniList ya es solo pulsar un botón, en Windows, Linux y Android.

### Nuevo

- **Botón «Conectar con AniList».** Está en Ajustes: autorizas en el navegador y vuelves a Mado. Ya no hace falta registrar
  una app ni copiar un token. Antes de sincronizar por primera vez, Mado te enseña qué va a cambiar.
- **La lista de AniList se actualiza al volver a Mado.** Antes solo se bajaba al abrir la app; ahora también al volver, como
  mucho cada 5 minutos. Así, lo que marcas en el PC aparece en el móvil, y al revés, si conectas los dos a la misma cuenta.

### Cambia

- **Conectar con un token sigue disponible,** plegado debajo del botón, por si el navegador no vuelve a Mado. Si ya tenías la
  cuenta conectada, no tienes que hacer nada.
- **La sección de TMDB muestra su logotipo.**

## 0.23.0 — 2026-12-26

Ajustes es más sencillo en Android. En Windows y Linux no hay novedades.

### Cambia

- **Ajustes de Android en una sola página.** Lo que más se cambia está a la vista, con su valor actual, y las opciones se
  eligen en un panel que sale desde abajo. Es igual en el móvil y en la tablet.
- **Lo que se cambia poco está en «Más ajustes»,** y las copias de seguridad y la importación de Ukiku, en «Copias e
  importar». No se ha quitado ningún ajuste y se conserva lo que ya tenías elegido.
- **Los segundos que salta el reproductor se eligen en una lista,** de 5 en 5, en vez de escribirlos.

### Arreglado

- **El botón Atrás de Android ya no cierra Mado después de cambiar el tamaño de letra o de pantalla del sistema.** Pasaba si
  lo cambiabas con la app abierta.

## 0.22.0 — 2026-12-26

Mado llega a Android, en versión beta. En Windows y Linux solo se arregla un botón.

### Nuevo

- **Mado para Android (beta).** Puedes buscar series, ver episodios, seguir por donde ibas y sincronizar con AniList desde
  el móvil o la tablet. Necesita Android 10 o posterior y un procesador ARM de 64 bits. De momento casi todas las
  pruebas se han hecho en emuladores: si algo falla, cuéntalo en una incidencia. Los pasos para instalarlo están en el README.
- **Ventana flotante en Android.** El episodio sigue en una ventana pequeña mientras usas otras apps.
- **Tus datos, también en Android.** Puedes restaurar una copia hecha en Windows o Linux, o importar la de Ukiku, en
  Ajustes → Datos y red. Si desinstalas Mado, se borran tus datos: exporta antes una copia.
- **Actualizaciones desde la app en Android.** Mado descarga la versión nueva y Android te pide permiso para instalarla.

En Android todavía no se pueden descargar episodios ni recibir avisos de los nuevos.

### Arreglado

- **El aviso de «No se pudo actualizar» ya se puede cerrar.** El botón «Cerrar» no hacía nada.

## 0.21.0 — 2026-12-25

Mado llega a Linux, en versión beta. En Windows, restaurar una copia es más rápido.

### Nuevo

- **Mado para Linux (beta).** Es un solo archivo AppImage: lo descargas, le das permiso de ejecución y lo abres. Funciona en
  Ubuntu 24.04, Debian 13, Fedora 40 y versiones posteriores, y se actualiza desde la propia app. De momento solo se ha
  probado en máquinas virtuales y contenedores: si algo falla, cuéntalo en una incidencia. Los pasos están en el README.

### Arreglado

- **Restaurar una copia ya no tarda diez segundos de más.**

## 0.20.0 — 2026-12-25

Emisión solo muestra las series que puedes ver en Mado, y las obras relacionadas abren la serie correcta.

### Cambia

- **Emisión solo muestra las series que están en la web de episodios.** Antes salían también las que no se podían ver.
  La primera vez, Mado tarda unos minutos en comprobarlas y las series van apareciendo; después salen al momento. Si la
  web no responde, un aviso dice que puede faltar alguna.
- **«Nuevo» tiene en cuenta los episodios de la web,** además de los que anuncia AniList. Dice «disponible» si el episodio ya
  está en la web y «emitido» si solo consta en AniList.

### Arreglado

- **Las obras relacionadas y las recomendaciones de la ficha abren la serie correcta.** Antes se buscaban por el nombre
  y a veces se abría otra. Si la obra forma parte de la serie que ya tienes abierta, Mado te lo dice.
- **«Próximo» ya no anuncia un episodio que ya está en la lista.** Pasaba en series que AniList y la web numeran distinto,
  como Steel Ball Run.
- **Abrir una serie desde Emisión ya no cambia con qué obra de AniList está vinculada.**
- **«Sigues» y «Solo lo que sigo» de Emisión** ahora incluyen las series que AniList divide en varias partes.

### Por dentro

- La primera vez que abras Mado tras actualizar, la app ajusta la base de datos y antes guarda una copia de seguridad.

## 0.19.1 — 2026-12-20

Las series con un nombre muy largo ya se pueden descargar y abrir sin conexión.

### Arreglado

- **Algunas series con un nombre muy largo no se podían descargar,** y su ficha no se guardaba para abrirla sin
  conexión. Pasaba con muy pocas, como Tsuihou sareta Cheat Fuyo Majutsushi. Ahora funcionan como las demás.

### Por dentro

- **Nueva versión de SQLite,** el motor de la base de datos donde Mado guarda tu progreso y tus descargas. La primera
  vez que abras Mado tras actualizar, la app ajusta la base y antes guarda una copia de seguridad.

## 0.19.0 — 2026-12-19

Ya puedes descargar episodios y verlos sin conexión.

### Nuevo

- **Descargas.** En la ficha de una serie, «Descargar» pone en la cola todos los episodios que faltan o los que van
  desde uno concreto, en SUB o DUB. Cada episodio tiene además su propio botón para descargarlo. Se descargan una a una
  y se guardan como vídeos normales (`Serie - 03.mp4`) en la carpeta Vídeos\Mado, que puedes cambiar en Ajustes →
  Descargas. Se pausan mientras ves algo en streaming y siguen solas después, también con Mado en la bandeja.
- **Ver sin conexión.** Si el episodio está descargado en el idioma que eliges, Mado reproduce el archivo y no necesita
  la web de episodios: funciona sin internet y durante los bloqueos del proveedor. Si el streaming falla y tienes el
  episodio descargado en el otro idioma, Mado te ofrece verlo.
- **Pestaña Descargas.** Muestra lo que se está descargando, lo que espera en la cola y lo que ya está descargado,
  agrupado por serie y con el espacio ocupado y el libre. Desde ahí puedes pausar, cancelar, abrir la carpeta, borrar o
  ver un episodio.
- **Iconos en los episodios de la ficha:** descargado, descargando, en cola o con problema. En «Continuar viendo» se marcan
  los episodios que tienes descargados.
- **En la Biblioteca,** el filtro «Descargadas» y, en el menú de cada serie, «Descargar todo» y «Borrar descargas».
- **Avisos de descargas:** una tarjeta cuando terminan, con una notificación de Windows si Mado está en la bandeja, y
  otra si se paran por un bloqueo, por falta de espacio o porque no se encuentra la carpeta.

## 0.18.0 — 2026-12-13

Mado avisa en unos segundos si tu proveedor de internet bloquea la web de episodios, y los avisos salen en tarjetas
flotantes.

### Nuevo

- **Aviso de bloqueo del proveedor.** Si la web de episodios no contesta pero el resto de internet sí, Mado lo dice en
  unos segundos: «Posible bloqueo de tu proveedor». En España pasa durante los partidos de fútbol y se levanta al
  terminar. Antes solo decía que la web no respondía, y tardaba casi un minuto en decirlo.

### Cambia

- **Los avisos salen en tarjetas flotantes** en la esquina inferior derecha, más cortas, y ya no empujan la pantalla
  hacia abajo. Si hay dos a la vez, se apilan. Nunca aparecen durante un episodio.
- **El aviso de versión nueva también es una tarjeta,** con «Novedades», «Más tarde» y «Actualizar». Las novedades se
  abren dentro de la tarjeta, y la descarga muestra una barra de progreso.
- **Si no se puede conectar con la web de episodios, Mado deja de esperar mucho antes:** unos 17 segundos en vez de casi
  un minuto.

## 0.17.0 — 2026-11-30

Mado reconoce mucho mejor qué serie de AniList corresponde a cada una de la web de episodios.

### Cambia

- **Las series se emparejan con AniList por su número de MyAnimeList,** que la web de episodios trae en cada ficha, y
  solo si falta se compara el título. Muchas series que antes se quedaban sin portada, notas ni datos de AniList
  (por ejemplo, Gotoubun no Hanayome o Isekai Ojisan, que AniList escribe con guion) ahora los tienen.
- **Al abrir Mado por primera vez tras actualizar, se revisan una sola vez las series que ya tenías emparejadas,** y se
  corrigen las que apuntaban a otra obra (otra temporada o una serie con un nombre parecido). La revisión va en segundo
  plano y puede tardar unos minutos.
- **Si sincronizas con AniList, una serie mal emparejada pudo subir tu progreso a otra obra.** Cada corrección queda
  anotada en el registro de Mado, para que puedas revisarla en AniList.

## 0.16.3 — 2026-11-30

Recomendaciones en cada Ficha y varios arreglos en Inicio y en la Biblioteca.

### Nuevo

- **«Si te gustó esta…» en la Ficha:** hasta ocho series que recomienda la comunidad de AniList, con su póster. Pulsa
  una para abrirla. No hace falta tener cuenta de AniList.

### Arreglado

- **Una serie relacionada que en realidad es la misma ya no parece no hacer nada.** AniList divide algunas series en
  varias partes que la web de episodios junta en una sola (por ejemplo, Steel Ball Run). Al pulsar esa parte, Mado
  avisa de que ya estás en ella.
- **El carrusel de Inicio muestra al instante la sinopsis y los géneros** de las series que ya habías abierto, y ya no
  retrasa las series y los episodios que abres tú.
- **Sin conexión, el menú «⋯» de la Biblioteca vuelve a ofrecer el episodio para continuar,** con la última lista de
  episodios guardada.
- **Abrir y cerrar una Ficha mientras se prepara un episodio ya no abre el reproductor por sorpresa.**
- **Mientras se abre una serie desde la Biblioteca,** la opción de reproducir de las demás se ve desactivada.
- **Mejor con lector de pantalla y teclado en la Biblioteca:** el aviso «Abriendo…» se anuncia, y el teclado ya no
  pierde su sitio en el menú si no se puede calcular el episodio.

## 0.16.2 — 2026-11-30

Mado avisa cuando la web de la que saca los episodios cambia y hace falta una versión nueva.

### Arreglado

- **Si la fuente cambia de formato, ahora Mado lo dice.** Antes, cada serie fallaba con su propio error y no se sabía
  por qué. Cuando fallan varias series seguidas, aparece un aviso arriba con el botón «Buscar versión nueva». Una sola
  serie rota no basta para que salga, y se quita solo en cuanto la fuente vuelve a responder bien.
- **Los avisos de arriba ya no dejan ver lo que hay detrás de la ventana.** Al aparecer uno, se veía una franja
  transparente por encima.

## 0.16.1 — 2026-11-29

El reproductor vuelve a funcionar después de esconder Mado en la bandeja, y por dentro deja de depender de piezas sin
mantenimiento.

### Arreglado

- **Con «Cerrar a la bandeja» activado, el siguiente episodio fallaba al volver a abrir Mado** con «Error inesperado». Al
  cerrar la ventana con la X, el reproductor se apagaba del todo aunque Mado siguiera en la bandeja. Ahora solo se apaga
  cuando sales de verdad de la app.

### Por dentro

- **Mado habla con el reproductor (mpv) con código propio,** en lugar de dos piezas de terceros que llevaban un año sin
  actualizarse. La instalación lleva una DLL menos, y al actualizar se borra la que ya no se usa.
- **La ventana solo puede pedirle al reproductor lo que Mado necesita:** cargar un vídeo, pausar, saltar, cambiar el
  volumen, la velocidad o la imagen. Cualquier otra orden se rechaza. Es una capa más de seguridad.

## 0.16.0 — 2026-11-26

Una Biblioteca nueva: busca, filtra, ordena y actúa sobre cada serie sin abrir su Ficha.

### Nuevo

- **Busca dentro de tu biblioteca.** Escribe parte del título, sin preocuparte por tildes ni mayúsculas. Ctrl+F lleva al
  buscador y Esc lo vacía.
- **Ordena como prefieras:** por lo último que viste, por cuánto te falta, por la nota de AniList o por título. Mado
  recuerda el orden que elijas.
- **Filtra por favoritos, por episodios nuevos y por género.** Los filtros se combinan con la pestaña de estado, así que
  puedes ver, por ejemplo, tus favoritas que estás viendo.
- **Un menú en cada serie.** El botón «⋯» del póster, o el clic derecho, deja continuar con el siguiente episodio, cambiar
  el estado, marcarla como favorita o quitarla de la biblioteca sin entrar en su Ficha.
- **Más información en cada póster:** una barra con lo que llevas visto, una estrella en las favoritas y cuándo la viste
  por última vez.
- **Un resumen arriba,** con cuántas series tienes, cuántas estás viendo y cuántas tienen episodios nuevos. Pulsa el número
  de nuevos para verlas.

### Cambia

- **Favoritos pasa a ser un filtro** en lugar de una pestaña, y la pestaña «Todas» incluye también las favoritas sin
  estado.
- **«Nuevo» solo aparece en series que se están emitiendo,** también en Inicio. Antes salía en series terminadas en las que
  ibas atrasado.
- **«Lo último que viste» solo tiene en cuenta lo que viste de verdad.** Marcar muchos episodios de golpe como vistos, o
  traerlos de AniList o de una copia de Ukiku, ya no sube esa serie al principio.
- **Las pestañas de estado se recorren con las flechas del teclado.**
- **Continuar desde Inicio arranca antes,** porque aprovecha la lista de episodios guardada si es reciente.

## 0.15.1 — 2026-11-25

Las series populares de Inicio ya salen al momento de verdad.

### Arreglado

- **Mado no conseguía guardar la lista de series populares de Inicio**, así que cada vez que abrías Inicio la volvía a
  preparar desde cero y la cabecera tardaba unos 20 segundos en mostrarlas. Pasaba desde que existe el carrusel. Por eso la
  mejora de la 0.15.0 no se notaba: ahora la lista se guarda y, desde la segunda vez, sale al instante.

## 0.15.0 — 2026-11-25

La Ficha y el reproductor, más despejados, y las series populares de Inicio salen al momento.

### Cambia

- **«Hasta aquí» pasa a llamarse «Visto».** Sigue marcando como vistos ese episodio y todos los anteriores, pero con un
  solo clic, sin confirmación. En los episodios que ya has visto solo aparece la «×», para desmarcarlos.
- **Una Ficha más sencilla.** Desaparecen el campo «Ir al episodio» y los botones SUB/DUB. Las páginas de 24 episodios
  siguen igual, y el idioma se cambia en el reproductor, que lo recuerda para cada serie.
- **Miniaturas menos difuminadas.** Las capturas de los episodios sin ver se difuminan bastante menos: siguen sin revelar
  la trama, pero se distingue lo que hay.
- **Un símbolo para el salto largo.** El botón «+85 s» del reproductor pasa a ser un icono. Salta lo que tengas puesto en
  Ajustes → Reproducción.
- **Las series populares de Inicio salen al momento.** Al abrir Inicio, Mado enseña la última lista guardada y la renueva
  en segundo plano. Además recuerda dónde encontró cada serie, así que no vuelve a buscarla: rehacer la lista bajó de unos
  20 segundos a menos de medio segundo.

### Arreglado

- La cabecera de Inicio ya no se queda en blanco cuando cambia la lista de series, y sigue en la serie que estabas viendo.

## 0.14.1 — 2026-11-22

Abrir una serie ya no hace esperar.

### Cambia

- **La Ficha sale al instante en las series que ya has visto.** Mado guarda la última lista de episodios de cada serie
  (hasta 500) y la muestra de inmediato mientras pide la actualizada en segundo plano. Si no consigue actualizarla, se queda
  con la guardada y te lo dice.
- **Lo que abres tú pasa antes que lo que Mado hace por su cuenta.** Hasta ahora las tareas de fondo, como buscar las series
  populares de Inicio o los avisos de episodios nuevos, hacían cola delante de lo que abrías y una serie podía tardar varios
  segundos en cargar. Ahora esas tareas esperan su turno detrás. En una prueba, el peor caso bajó de 9 a 1,6 segundos.
- **Inicio se prepara antes y se actualiza solo.** Descarga por adelantado las imágenes de lo primero que se ve, aunque la
  app arranque oculta con Windows, y vuelve a pedir sus datos al mostrar la ventana si pasaron más de 10 minutos o si la carga
  anterior falló.
- La base de datos pasa a la versión 10, con la caché de episodios. La migración es automática y guarda una copia antes.

## 0.14.0 — 2026-11-22

Mado puede saltar el opening, maneja mejor las series largas y te cuenta qué cambia al actualizar.

### Nuevo

- **Botón «Saltar intro».** Mientras suena el opening de un episodio aparece un botón que salta hasta su final. Es opcional
  y viene apagado: se activa en Ajustes → Reproducción. Con él activado, Mado pide a AniSkip, un servicio comunitario de
  tiempos, el tramo del opening y le envía el id de la serie, el episodio, la duración del vídeo y tu dirección IP; apagado,
  no envía nada. Los tiempos los aporta la comunidad y a veces fallan, sobre todo en algunos primeros episodios: si el botón no
  aparece, el salto de +85 s sigue donde estaba.
- **Series largas en la Ficha.** Los episodios se muestran de 24 en 24, con flechas y un desplegable de rangos para saltar a
  cualquier tramo. Un campo «Ir al episodio» lleva directo al número que pidas, y el botón «Hasta aquí» de cada episodio marca
  como vistos ese y todos los anteriores (pide confirmación).
- **Miniaturas difuminadas.** Las capturas de los episodios sin ver se difuminan para no revelar la trama; se aclaran al
  pasar el ratón. El siguiente por ver y los que ya empezaste se ven con nitidez. Se apaga en Ajustes → Apariencia.
- **Novedades al actualizar.** El aviso de versión nueva tiene un botón «Novedades» que despliega lo que cambia. Lo verás a
  partir de la actualización que siga a esta.

### Cambia

- La base de datos pasa a la versión 9, con una caché de los tiempos de intro. La migración es automática y guarda una copia
  antes.
- AniSkip, opcional, es el quinto servidor con el que Mado puede hablar; ya está recogido en el README y en `NOTICE.md`.

## 0.13.0 — 2026-11-16

Mado tiene logo propio.

### Cambia

- **Nuevo logo e iconos.** Sustituye al icono por defecto de Tauri: una ventana shoji de papel con ojos que miran desde
  detrás, inspirada en el yokai *mokumokuren* («mado» significa ventana). Se ve en el instalador, la barra de tareas, la
  bandeja y el README. A 48 px o menos se usa una versión simplificada, de cuatro ojos grandes, que se sigue leyendo a
  16 px. Los archivos del logo y cómo regenerar los iconos están en `docs/logo/`.
- Las capturas del README ya no llevan la barra de desplazamiento, y el repositorio tiene imagen de vista previa propia.

## 0.12.1 — 2026-11-15

Sin cambios de funciones: se publica para comprobar la actualización automática de la 0.12.0 a una versión
posterior, de punta a punta.

## 0.12.0 — 2026-11-15

Mado se actualiza sola.

### Nuevo

- **Actualizaciones.** Al abrir (una vez al día como mucho) la app comprueba en GitHub si hay una versión nueva y, si la
  hay, avisa con «Actualizar» y «Más tarde». La descarga muestra su avance y la firma se verifica antes de instalar.
  Nunca se instala sola ni durante un episodio: si empieza uno mientras se descarga, la instalación espera.
- En Ajustes, «Datos y red»: la versión instalada con «Buscar ahora», y el interruptor «Comprobar al abrir»
  (activado por defecto).
- Es la única conexión nueva de la app: `github.com`, para leer el archivo de versiones y bajar el instalador.

La primera versión con actualizador se instala a mano; las siguientes se actualizan desde la propia app.

## 0.11.0 — 2026-11-15

El proyecto pasa a llamarse Mado.

### Cambia

- **La app pasa a llamarse Mado** (antes ukiku-pc). Es un cambio de nombre, no de funciones: el proyecto no es un
  fork de Ukiku y solo conserva el crédito y la importación de su copia de seguridad.
- Al primer arranque, la app mueve sola los datos de la versión anterior (base, copias, ajustes de la ventana y tema)
  y pasa el token de AniList y la clave de TMDB al nombre nuevo. Hay que cerrar antes la app antigua. El instalador
  nuevo se instala aparte: la anterior se desinstala a mano, y «Iniciar con Windows» se vuelve a activar en Ajustes.
- La base se llama `mado.db` y los respaldos automáticos `mado-AAAA-MM-DD.db`; los `ukiku-*` que ya había se siguen
  podando.
- Los avisos de la fuente sugieren cambiar de red, y los textos de la interfaz hablan de «la fuente» y no de un sitio
  concreto.
- Se retira un resolutor de servidor que la app no usaba, con sus pruebas.

## 0.10.0 — 2026-11-15

Dos mejoras de uso diario y una base de pruebas que antes no existía.

### Nuevo

- **Volver recuerda dónde estabas**: al volver a una ficha o a una sección (Alt+←, el botón atrás del ratón o
  «Volver») la página queda en el mismo punto en que la dejaste, y lo mismo al cerrar el Reproductor y volver a la
  ficha. Con series muy largas ya no hay que bajar de nuevo.
- **Nuevos episodios** de Inicio incluye también las series en Considerando (las de «Pendientes»), después de las que
  estás viendo.

### Arreglado

- Abrir una serie relacionada desde una ficha muy larga bajada del todo ya no la deja abierta abajo: empieza arriba.

### Por dentro

- Pruebas de componentes Svelte (vitest) que montan cada pantalla con una base vacía y con datos de ejemplo, y fallan
  si escriben errores en la consola. Corren en el CI junto al resto de pruebas.
- El selector de servidor del Reproductor es un componente propio, con pruebas.

## 0.9.1 — 2026-11-14

### Arreglado

- **Reproductor**: el botón del servidor rotaba en un solo sentido, y tras pasar de HLS a MP4Upload no se podía
  volver («ningún servidor resoluble»). Ahora es un desplegable junto a SUB/DUB con los servidores del episodio, y se
  puede elegir cualquiera, también el anterior.

### Por dentro

- `plugin-http` 2.9.0, `plugin-notification` 2.8.1 y `vite` 8.3.8, con los crates de Rust a juego.

## 0.9.0 — 2026-11-13

Primera versión numerada: hasta aquí todo fue `0.1.0`.

### Nuevo

- **Reproductor**: si el vídeo falla, cambia solo al siguiente servidor desde el mismo segundo, y el botón del
  servidor permite cambiarlo a mano. Rueda de espera cuando se queda sin datos y tramo descargado en la barra. Atajos
  N y P (episodio siguiente y anterior), 0-9 (saltar a esa décima) y doble clic para pantalla completa.
- **Bandeja del sistema** (opcional): al cerrar, la app puede quedarse junto al reloj y seguir avisando de episodios
  nuevos. También puede abrirse al iniciar Windows.
- **Navegación**: «Volver» regresa a la ficha anterior; también con Alt+← y el botón atrás del ratón.
- **Ventana**: recuerda tamaño, posición y maximizado. Abrir la app dos veces enfoca la que ya está.
- **Registro de errores** en un archivo, con acceso desde Ajustes > Datos y red.
- **Ajustes** muestra la versión y el commit instalados.

### Arreglado

- El servidor «de la última vez» se recuerda cuando el vídeo ya abrió, no antes: un servidor roto ya no queda como
  preferido.
- La captura de MP4Upload prueba todas las direcciones candidatas en vez de rendirse si la primera no valía.
- Los mensajes de error ya no mandan a una consola que la app instalada no tiene.

### Por dentro

- CI en cada PR: pruebas, `svelte-check`, compilación, clippy y `cargo test`.
- `Ficha.svelte` partida en componentes.

## 0.1.0 — del 2026-11-05 al 2026-11-10

Todo lo construido antes de numerar versiones:

- Buscar, ficha y reproducción con libmpv, con una cadena de servidores de reproducción.
- Datos locales en SQLite: progreso, historial, biblioteca con estados y favoritos.
- Importación de la copia de Ukiku desde una carpeta.
- AniList: datos de cada serie, agenda de emisión y sincronización de la lista en los dos sentidos.
- Avisos de episodios nuevos con notificación de Windows.
- Imágenes de TMDB, Inicio con carrusel, Catálogo con filas y búsqueda.
- Ajustes con cinco pestañas, tema claro y oscuro, copias de seguridad con restauración.
- Sin conexión con la fuente, lo local sigue funcionando, y no se intenta evadir Cloudflare.
- Instalador NSIS.
