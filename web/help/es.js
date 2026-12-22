// Las guías de la ayuda en español (docs/concept-help.md). Same guides and steps as en.js.
// Draft until someone from the trade has reviewed it (docs/concept-languages.md).

export default {
  find: {
    title: "Encontrar los dispositivos",
    intro: "BACnetIO envía un Who-Is y además pregunta a las direcciones de la red una por una, así encuentra también los dispositivos que no responden a un Who-Is.",
    steps: [
      "Conecte este dispositivo a la red de la instalación.",
      "Abra {btn:side.searchSettings} en el panel de navegación y elija el {btn:adapter.title} que lleva a la instalación.",
      "Pulse {btn:searchWithSettings}. Los dispositivos aparecen en la lista a medida que responden. Sus listas de objetos se leen al abrir un dispositivo, o para todos los dispositivos con {btn:lists.read}; hasta entonces la columna indica «no leída».",
      "Elija un dispositivo: sus datos aparecen junto a la lista. {btn:dev.openPoints} lee sus puntos de datos.",
    ],
    causes: [
      "No se encontró ningún dispositivo: compruebe el adaptador de red. Un portátil con Wi-Fi y cable tiene dos. Si la subred o el BBMD de la instalación se alcanza por otro, BACnetIO lo indica, con el botón {btn:route.switch}.",
      "Un cortafuegos en este dispositivo puede bloquear BACnet (puerto UDP 47808). Permita BACnetIO cuando el sistema lo pregunte en el primer inicio.",
      "La instalación usa otro puerto: introdúzcalo en {btn:port}.",
      "La instalación está en otra subred: vea {guide:vpn}.",
      "Falta un solo dispositivo: {btn:locate.short} lo abre por su dirección.",
    ],
  },
  filters: {
    title: "Encontrar un dispositivo en una lista larga",
    intro: "La lista de dispositivos se puede reducir a lo que busca. Los filtros solo ocultan filas; no envían nada a la instalación.",
    steps: [
      "Escriba una palabra en {btn:filter.devices}: encuentra nombre, fabricante, modelo, ID de dispositivo y dirección.",
      "Pulse {btn:dfilter.button} y marque lo que quiera: red o router, fabricante o modelo, dirección IP o rango, rango de ID de dispositivo, estado (responde o no, objetos leídos o no, con alarma o fallo) y última búsqueda. Cada filtro aparece como chip sobre la lista; el chip lo quita. Una línea indica cuántos dispositivos se muestran.",
      "Tras una búsqueda limitada a redes, una dirección o un rango de ID, la lista muestra {btn:dfilter.onlyLast}; {btn:dfilter.all} muestra toda la instalación. Los dispositivos nuevos de esa búsqueda están marcados.",
      "Las exportaciones y {btn:lists.read} toman solo los dispositivos mostrados: en el menú de {btn:export} la casilla {btn:dfilter.exportShown} está marcada; sin marcar, exporta todo. {btn:lists.read} ofrece primero {btn:lists.shown}.",
      "{btn:dfilter.reset} borra los filtros y el texto de búsqueda.",
    ],
    causes: [
      "Falta un dispositivo: un filtro, el texto de búsqueda o el selector de la última búsqueda lo oculta. {btn:dfilter.reset} vuelve a mostrar todo.",
      "Las marcas dentro de un mismo filtro valen «o»; filtros distintos y el campo de búsqueda valen «y».",
      "{btn:dfilter.alarm} no puede coincidir con dispositivos cuyos puntos aún no están leídos; el panel dice cuántos son.",
      "El filtro de dirección IP no vale para dispositivos en MS/TP o BACnet/SC.",
      "Una página recargada u otra instalación empieza sin filtros.",
    ],
  },
  vpn: {
    title: "Llegar a una instalación detrás de una VPN",
    intro: "Una VPN no transmite los broadcasts, así que un Who-Is no llega a la instalación. BACnetIO pregunta entonces directamente a cada dirección de la subred de la instalación, o se registra en el BBMD de la instalación.",
    steps: [
      "Conecte la VPN.",
      "Abra {btn:side.searchSettings} y elija el adaptador de la VPN como {btn:adapter.title}. Si está elegido un adaptador distinto del que alcanza la instalación, una línea lo indica; {btn:route.switch} elige el correcto.",
      "Introduzca la subred de la instalación en {btn:subnet}, por ejemplo 192.168.10.0/24. Si la instalación tiene un BBMD, introduzca en su lugar su dirección en {btn:bbmd}.",
      "Pulse {btn:searchWithSettings}.",
    ],
    causes: [
      "No se encuentra nada: puede que la VPN solo deje pasar algunos puertos. BACnet necesita UDP 47808, o el puerto de la instalación indicado en {btn:port}.",
      "La subred a introducir es la de la instalación, no la de la VPN. Quien gestiona la red de la instalación la conoce.",
      "Una subred grande tarda: pregunte solo la parte donde están los controladores, por ejemplo una /24.",
      "Un solo dispositivo cuya dirección conoce: {btn:locate.short} lo abre directamente.",
    ],
  },
  write: {
    title: "Escribir y liberar un valor",
    intro: "Un valor escrito actúa de inmediato en la instalación en marcha. BACnetIO lista cada valor que usted mantiene en {btn:tab.log}, también después de reiniciar, para que pueda liberarlo antes de irse.",
    steps: [
      "Abra el dispositivo y elija el punto de datos.",
      "En sus detalles, pulse {btn:changeValue} y después {btn:unlock.allow}. BACnetIO lo pregunta una vez por sesión.",
      "Introduzca el valor y elija la {btn:priority}; 8 (operador manual) es la habitual. Pulse {btn:writeValue}.",
      "Cuando termine, libere el valor con el botón de liberar de su prioridad en los detalles, o con {btn:release} en {btn:tab.log}.",
      "Antes de dejar la instalación, {btn:leave} en el menú del campo de la instalación, en el panel de navegación, junto a {btn:side.allSites}, ofrece liberar todo lo que todavía mantiene.",
    ],
    causes: [
      "BACnetIO pregunta antes de escribir: una prioridad más alta mantiene otro valor, así que el suyo no actuaría. Las prioridades en los detalles muestran quién mantiene qué.",
      "Error del equipo: BACnetIO muestra el motivo, por ejemplo sin acceso de escritura o una contraseña incorrecta, y lo guarda en el registro.",
      "El valor vuelve atrás: otro sistema, como la gestión técnica del edificio, lo escribe de nuevo con la misma prioridad o una más alta.",
      "El punto está forzado: actúa un conmutador manual en campo, y las prioridades vuelven a actuar solo cuando se suelta.",
    ],
  },
  points: {
    title: "Leer los puntos de un dispositivo",
    intro: "Los puntos de datos de un dispositivo están en una lista, agrupados por parte de la instalación cuando los nombres son rutas, si no por tipo. El punto elegido aparece al lado con su valor en vivo, quién lo mantiene y todas sus propiedades.",
    steps: [
      "Elija el dispositivo en la lista y pulse {btn:dev.openPoints}. BACnetIO lee sus puntos y muestra cuánto lleva.",
      "Encuentre puntos con {btn:filter}, o muestre solo algunos con las vistas, como {btn:view.faults} o {btn:view.overridden}, o con {btn:filter.types}.{keys: Ctrl+F va a la búsqueda.}",
      "Elija un punto: su valor se actualiza en vivo, sus prioridades muestran quién lo mantiene, y en {btn:act.technical} están todas las propiedades del objeto.",
      "{btn:readAgain}, {btn:live.off}, {btn:compare.menu}, {btn:export} y {btn:dev.details} están en la barra de título. {btn:view.label} encima de la lista contiene la agrupación, {btn:groups.open}, {btn:groups.close}, {btn:many.select} y {btn:winners.read}.",
    ],
    causes: [
      "La lectura tarda: a un dispositivo sin ReadPropertyMultiple, o en MS/TP, se le pregunta un valor cada vez.",
      "Un punto muestra un error: el equipo respondió con un error para esa propiedad. Los detalles indican el motivo.",
      "Los grupos no encajan con la instalación: {btn:grouping.open} agrupa los puntos de la instalación según un patrón propio.",
    ],
  },
  bbmd: {
    title: "Un BBMD en otra subred",
    intro: "Un BBMD transmite los broadcasts entre subredes. BACnetIO se registra en él como dispositivo externo (foreign device), y el BBMD transmite el Who-Is a la instalación.",
    steps: [
      "Abra {btn:side.searchSettings}.",
      "Introduzca la dirección del BBMD en {btn:bbmd}, por ejemplo 10.20.0.10, con :puerto si no usa el 47808.",
      "Pulse {btn:searchWithSettings}.",
      "Para ver cómo están configurados los BBMD, abra los {btn:dev.details} de un BBMD (clic en él en el panel de navegación, o {btn:dev.details} en la barra de título) y pulse {btn:bbmd.read}. BACnetIO solo lee sus tablas y nunca las cambia.",
    ],
    causes: [
      "El BBMD rechazó el registro: puede que no acepte dispositivos externos, o que su tabla esté llena.",
      "El BBMD no responde: compruebe su dirección y su puerto, y que un cortafuegos deje pasar UDP.",
      "Solo responde una parte de la instalación: faltan los BBMD de las otras subredes en las tablas de los demás. {btn:bbmd.read} los muestra.",
    ],
  },
  mstp: {
    title: "MS/TP con un adaptador USB RS-485",
    intro: "Con un adaptador USB RS-485, BACnetIO trabaja directamente en un bus MS/TP (Windows y Linux). Primero escucha sin enviar nada y después entra en el anillo de testigo.",
    steps: [
      "Conecte el adaptador al bus (A con A, B con B) y enchúfelo a este ordenador.",
      "Abra {btn:side.searchSettings} y elija {btn:link.mstp} en {btn:link.title}. Elija el adaptador en {btn:mstp.port}.",
      "Deje {btn:mstp.speed} en {btn:mstp.findSpeed} y pulse {btn:mstp.listen}. BACnetIO encuentra la velocidad, las estaciones y una dirección libre para sí mismo.",
      "Pulse {btn:mstp.join}. Los dispositivos del bus se leen, se escriben y se registran como en IP.",
      "Cuando termine, pulse {btn:mstp.leave} en el panel de navegación: libera el puerto.",
    ],
    causes: [
      "No se encuentra ningún puerto: enchufe el adaptador y pulse {btn:mstp.lookAgain}. En Linux, su usuario debe estar una vez en el grupo dialout.",
      "No se oye nada: compruebe el cableado (A y B), la terminación y que el adaptador está en el bus.",
      "Solo tramas dañadas: puede que A y B estén invertidos, falte la terminación, o el bus funcione a una velocidad que BACnetIO no prueba.",
      "Ningún maestro acepta a BACnetIO en el anillo de testigo: quizá Max_Master está fijado demasiado bajo (de 1 a 127, como mínimo la propia estación de BACnetIO), de modo que los maestros nunca consultan su dirección. Escuche de nuevo y entre con la dirección y el Max_Master ofrecidos.",
    ],
  },
  sc: {
    title: "Abrir una instalación BACnet/SC",
    intro: "En BACnet/SC los dispositivos se comunican a través de un hub, con conexiones cifradas con TLS. BACnetIO necesita tres archivos del integrador: la CA de la instalación, un certificado para BACnetIO y su clave privada, a menudo todo en un archivo PKCS#12.",
    steps: [
      "Abra {btn:side.searchSettings} y elija {btn:link.sc} en {btn:link.title}. Introduzca la dirección del hub en {btn:sc.hub}.",
      "Para {btn:sc.line.ca}, {btn:sc.line.own} y {btn:sc.line.key}, pulse {btn:sc.choose} y elija el archivo. Un archivo PKCS#12 rellena las tres líneas de una vez.",
      "Si un archivo tiene contraseña, escríbala y pulse {btn:sc.open}. Cada línea dice lo que BACnetIO encontró: válido hasta, caducado, no es de esta CA, no corresponde.",
      "Pulse {btn:sc.connect}. Los dispositivos de la red SC se leen, se escriben y se registran como en IP.",
      "Cuando termine, pulse {btn:sc.leave} en el panel de navegación.",
    ],
    causes: [
      "Ningún hub responde: compruebe la dirección y que este dispositivo alcance el hub (VPN, cortafuegos, puerto).",
      "El certificado del hub no es de la CA de la instalación: el archivo CA no es el correcto, o la dirección no es el hub de esta instalación.",
      "El hub rechaza el certificado de BACnetIO: es de otra CA, ha caducado, o el hub aún no lo admite. Pregunte al integrador.",
      "La clave no corresponde: el archivo de clave pertenece a otro certificado.",
    ],
  },
  watch: {
    title: "Vigilar valores",
    intro: "La lista de seguimiento muestra juntos puntos de varios dispositivos, con sus valores en vivo.",
    steps: [
      "Elija un punto en {btn:tab.devices} y pulse {btn:act.watch}, o elija varios {pick} y pulse {btn:many.watchAll}.",
      "Abra {btn:tab.watch} en el panel de navegación: los valores se actualizan en vivo.",
      "Elija una fila para abrir el punto en su dispositivo.",
    ],
    causes: [
      "Un valor se queda viejo: el dispositivo no notifica los cambios (COV) y se le pregunta a intervalos.",
    ],
  },
  record: {
    title: "Registrar valores",
    intro: "Un registro mide los valores elegidos a intervalos o en cada cambio, como gráficos y como CSV o Excel. Se guarda cada minuto. Tras un reinicio sus valores se ofrecen de nuevo en la página del registro, para guardarlos como CSV o descartarlos; el registro no vuelve a empezar solo.",
    steps: [
      "Elija un punto y pulse {btn:act.record} en sus detalles, o elija varios {pick} y pulse {btn:many.recordAll}.",
      "Abra {btn:tab.recording}, elija el intervalo en {btn:rec.interval} y pulse {btn:rec.start}.",
      "Mire los gráficos, uno a uno o juntos, y amplíe un periodo.",
      "Guarde los valores con {btn:rec.export} o {btn:xlsx.recExport}.",
    ],
    causes: [
      "No se mide nada: el registro solo funciona después de {btn:rec.start}.",
      "Un punto se pregunta en lugar de notificarse en cada cambio: el dispositivo no lo notifica por sí mismo (COV rechazado).",
      "Huecos en el gráfico: el dispositivo no respondió en ese momento.",
    ],
  },
  reference: {
    title: "Ver qué cambió, comparar dos dispositivos",
    intro: "Una referencia recuerda todos los valores de un dispositivo, para ver más tarde qué cambió, por ejemplo antes y después de la puesta en marcha. Una comparación muestra dos dispositivos uno al lado del otro.",
    steps: [
      "Abra el dispositivo y pulse {btn:ref.save} en {btn:compare.menu}.",
      "Más tarde, la vista {btn:view.changed} muestra cada punto cuyo valor cambió desde entonces, con el valor que tenía.",
      "Para comparar con otro dispositivo, pulse {btn:compare.open} en {btn:compare.menu} y elíjalo. Los puntos se emparejan por nombre.",
    ],
    causes: [
      "Todo cuenta como cambiado: la referencia pertenece a otro estado de la instalación. Guarde una nueva.",
      "Una comparación muestra sobre todo «no está»: los dos dispositivos nombran sus puntos de forma distinta.",
    ],
  },
  exports: {
    title: "Excel, CSV, imprimir, EDE",
    intro: "Cada lista sale de BACnetIO como archivo: CSV y Excel, una página para imprimir o guardar como PDF, y archivos EDE para sistemas de gestión.",
    steps: [
      "La lista de dispositivos y toda la instalación: {btn:export} en la barra de título de la lista de dispositivos, con {btn:export.devices}, {btn:xlsx.devicesExport}, {btn:xlsx.site} y {btn:ede.site}. Los dispositivos aún no leídos se leen primero; con filtros, solo los mostrados, véase {guide:filters}.",
      "Los puntos de un dispositivo: {btn:export} en la barra de título de su lista de puntos, con Excel y CSV (también con las prioridades), EDE y sus textos de estado.",
      "Para imprimir: {btn:print.open} en {btn:export}, con el filtro de la lista. El diálogo de impresión ofrece también Guardar como PDF.",
      "Los valores mantenidos y el registro tienen su propio {btn:export} en la barra de título, con CSV y Excel.",
    ],
    causes: [
      "Al archivo EDE le faltan dispositivos: se omiten los que no se pudieron leer, y BACnetIO dice cuántos.",
      "Los archivos de la instalación llevan su nombre: dele primero un nombre en {btn:side.allSites}.",
    ],
  },
  capture: {
    title: "Captura para Wireshark",
    intro: "BACnetIO graba su propio tráfico BACnet en un archivo que abre Wireshark, sin instalar nada y sin derechos de administrador. En MS/TP contiene cada trama del bus.",
    steps: [
      "Abra {btn:tab.settings} y, en {btn:capture.title}, pulse {btn:capture.start}.",
      "Haga lo que quiera observar, por ejemplo leer un dispositivo.",
      "Pulse {btn:capture.stop}, después {btn:capture.save}, y abra el archivo en Wireshark.",
    ],
    causes: [
      "Falta el tráfico de otros programas: la captura solo contiene lo que BACnetIO envía y recibe.",
      "La captura estaba llena: se guardan como máximo 100 000 paquetes, los más antiguos se omiten.",
    ],
  },
  sites: {
    title: "Guardar y abrir instalaciones",
    intro: "Cada búsqueda guarda su instalación: los dispositivos, lo leído y la agrupación. La abre más tarde, también sin la instalación, o la pasa a otros como archivo.",
    steps: [
      "Abra {btn:side.allSites} bajo el nombre de la instalación en el panel de navegación.",
      "{btn:sites.rename} da a una instalación un nombre propio; sin él lleva el nombre de la red.",
      "{btn:sites.open} muestra de nuevo una instalación; {btn:sites.file} la guarda, {btn:sites.import} lee una.",
    ],
    causes: [
      "Los valores son viejos: una instalación abierta muestra lo que se leyó entonces. Busque de nuevo para leer la instalación ahora.",
    ],
  },
  ai: {
    title: "Dejar que un programa de IA lea la instalación",
    intro: "Un programa de IA en este ordenador (Claude Desktop, Claude Code y otros) puede leer lo que lee BACnetIO. Nunca escribe por sí mismo en la instalación. Lo que lee va al proveedor de la IA.",
    steps: [
      "Abra {btn:tab.settings} y, en {btn:ai.title}, pulse {btn:ai.allow}.",
      "Conecte el programa de IA con el comando o la dirección que se muestra; {btn:ai.copy} la copia.",
      "Pregunte a la IA por la instalación. {btn:ai.did} lista lo que ha leído; la barra de estado lo indica mientras lee.",
      "Para que la IA pueda proponer escribir o liberar un punto, pulse también {btn:ai.proposeAllow}. Una propuesta espera en la barra de estado: púlsela, lea el motivo de la IA, pulse {btn:unlock.allow} y luego {btn:ai.pr.write} o {btn:ai.pr.decline}. Antes no se escribe nada.",
      "Pulse {btn:ai.switchOff} cuando termine.",
    ],
    causes: [
      "La IA dice que no puede proponer escrituras: pulse {btn:ai.proposeAllow} en {btn:ai.title}. Una propuesta no decidida en 10 minutos caduca.",
      "La IA dice que el acceso de IA está desactivado: lo está hasta que pulse {btn:ai.allow}, y tras cada nueva instalación.",
      "La IA no encuentra dispositivos: busque primero la instalación en BACnetIO; con una conexión abierta, la IA también puede buscar.",
    ],
  },
  plugins: {
    title: "Extensiones",
    intro: "Una extensión añade una comprobación, un informe o una vista, un archivo cada una (….bacnetio-plugin o ….bacnetio-plugin.html). Lee lo que lee BACnetIO, pero nunca puede escribir en la instalación.",
    steps: [
      "Abra {btn:tab.settings} y, en {btn:plugins.title}, pulse {btn:plugins.install}. Elija el archivo.",
      "La extensión recibe una página en el panel de navegación y puede marcar dispositivos y puntos en las listas.",
      "Desactívela o elimínela en el mismo lugar.",
    ],
    causes: [
      "Instale solo extensiones de confianza: ven todo lo que lee BACnetIO.",
    ],
  },
  keys: {
    title: "Teclas",
    intro: "Las teclas funcionan en todas partes, salvo en un campo de entrada.",
  },
};
