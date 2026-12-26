> La versión de referencia es la inglesa ([quick-guide.md](quick-guide.md)); esta traducción la sigue.

# Guía rápida

RV RSMF convierte exportaciones de chat (WhatsApp `.txt`/`.zip`, `result.json` de Telegram Desktop, archivos `.msg`
de Microsoft Teams de Purview y archivos CSV de herramientas forenses móviles) en archivos RSMF 2.0 para Relativity.
Lee cada exportación que se le entrega sin cambiarla, calcula el hash de cada archivo, convierte las horas locales a
UTC con la zona horaria que usted elige, escribe un `.rsmf` por conversación y por día, comprueba cada archivo contra
el esquema oficial RSMF 2.0 y reglas más estrictas, lo relee y escribe `trace.csv`, que lleva de cada mensaje a su
línea o id en la exportación. Escribe informes para el perito y para el cliente, y registra cada acción en un log de
auditoría encadenado por hashes. Sus hallazgos son **señales, no veredictos**: cada uno dice lo que muestra y lo que
no demuestra. La herramienta convierte, no autentica: una exportación es un archivo editable, el RSMF muestra lo que
contiene la exportación (no el teléfono), y los mensajes borrados o los archivos multimedia que no están en la
exportación no se recuperan. Esta página cubre las seis tareas habituales. La guía completa es
[usage.es.md](usage.es.md), y cada opción está en [usage-cli.md](usage-cli.md) (en inglés).

```mermaid
flowchart LR
    E[/"Exportaciones de chat<br/>archivo, carpeta o lista"/] --> P["1 · preview"]
    P -->|"zona horaria, orden de las fechas,<br/>correspondencia CSV"| C["2 · convert"]
    P --> CC["3 · convert --case-dir"]
    C --> O[("rakvor-out/<br/>logs + reports + rsmf")]
    CC --> K[("Carpeta del caso<br/>registro + log del caso + ejecuciones")]
    O --> V["4 · validate"]
    O --> VL["5 · verify-log"]
    K --> VC["5 · verify-case"]
    O -. "ejecución sin red" .-> TS["6 · timestamp"]
    TS --> VL
```

## Dos formas de usarla

| Modo | Programa | Cuándo usarlo |
| --- | --- | --- |
| Aplicación de escritorio (GUI) | `rv-rsmf-gui.exe` (menú Inicio: *RV RSMF*) | Windows 10/11. Agrega las exportaciones, indica cómo se leen, pulsa **Vista previa** para comprobar las fechas y luego **Iniciar revisión**. |
| Línea de comandos (CLI) | `rv-rsmf.exe` | Scripts, lotes, revisar primero una exportación (`preview`), comprobar cualquier archivo `.rsmf` (`validate`) y los comandos de verificación (`verify-log`, `verify-case`, `timestamp`). |

Las dos usan el mismo motor. Con las mismas exportaciones y opciones escriben los mismos archivos `.rsmf` (byte a
byte), los mismos hashes y los mismos hallazgos.

## Aplicación de escritorio: qué hace cada botón

No se escribe nada en el disco hasta que pulsa **Iniciar revisión**. Cada cambio que haga antes se guarda en memoria
y se escribe en el log de auditoría de la ejecución como una entrada `ui_*` cuando la ejecución empieza.

| Botón o casilla | Qué hace | Qué escribe |
| --- | --- | --- |
| **Agregar archivos…** | Abre el selector de archivos de Windows y agrega los archivos elegidos a la lista de evidencia. | `ui_input_added` (una por archivo) |
| **Agregar carpeta…** | Agrega una carpeta completa (indique la carpeta de la exportación, para que sus archivos multimedia vengan con ella). | `ui_input_added` |
| **Agregar ruta** | Agrega la ruta escrita en el cuadro de al lado (pulsar Enter hace lo mismo). | `ui_input_added` |
| Arrastrar y soltar | Los archivos o carpetas soltados en la ventana se agregan a la lista de evidencia, como con **Agregar archivos…**. | `ui_input_added` |
| **x** (junto a una entrada) | Quita esa entrada de la lista de evidencia. | `ui_input_removed` |
| **Incluir subcarpetas** | Activada por defecto: las carpetas se leen con sus subcarpetas. | `ui_recursive_changed` |
| **Examinar…** junto a **Carpeta del caso** | Elige la carpeta compartida del caso. La carpeta de salida pasa a ser `<case>/runs/rv-rsmf/<RUN-ID>` y ya no se puede editar. | `ui_case_dir_changed` |
| **Registrar primero la evidencia con RV HashInv** | Aparece cuando hay una carpeta del caso. Ejecuta rv-hashinv sobre la misma evidencia antes de la conversión, para que el caso tenga su registro de evidencias (Tarea 3). La línea de al lado muestra la versión de rv-hashinv encontrada o, en rojo, por qué no se puede usar ninguna. | `ui_intake_changed` |
| **Origen** (Exportación de chat) | *Detectar automáticamente* (por defecto), o fuerza el lector: WhatsApp, Telegram Desktop, Microsoft Teams (.msg) o CSV. | `ui_source_changed` |
| **Zona horaria del dispositivo** (Exportación de chat) | El nombre IANA de la zona que usaba el teléfono (`Europe/Paris`), escrito o elegido en **Zonas habituales**. Obligatoria para las exportaciones de WhatsApp y CSV. Un nombre desconocido se muestra en rojo y se rechaza. | `ui_timezone_changed` (`ui_timezone_rejected` para un nombre desconocido) |
| **Orden de las fechas** (Exportación de chat) | *Detectar en el archivo* (por defecto), o día/mes/año, mes/día/año, año/mes/día. Obligatorio cuando todas las fechas de la exportación pueden leerse de las dos maneras. | `ui_date_order_changed` |
| **Custodio (propietario del dispositivo)** (Exportación de chat) | El nombre o el número del propietario tal como lo escribe la exportación, escrito o elegido en **Participantes encontrados** (lo llena la vista previa). | `ui_custodian_changed` |
| **Perfil CSV** y **Archivo de correspondencia CSV (.toml)** con **Examinar…** (Exportación de chat) | Aparecen cuando una entrada es un archivo CSV: el perfil de columnas integrado, o su propia correspondencia TOML, que lo sustituye. | `ui_csv_profile_changed`, `ui_csv_map_changed` |
| **Nombre de la plataforma** (Exportación de chat) | El nombre de la plataforma que muestra Relativity (por defecto WhatsApp, Telegram, Microsoft Teams o Mobile export). | `ui_platform_name_changed` |
| **Vista previa** | Lee las exportaciones con estos ajustes sin escribir nada, y muestra los primeros mensajes con la hora tal como está escrita junto a la hora UTC. Un ajuste que la exportación necesita aparece enmarcado en ámbar y marcado como *obligatorio*. | `ui_preview_run` (se escribe con la ejecución) |
| Casillas de los algoritmos de hash (md5 … blake3) | Uno o dos algoritmos (por defecto sha256). Con dos marcados, los demás se desactivan. | `ui_hash_selection_changed` |
| **Idioma de los informes** | English, Español, Français o los tres. | `ui_language_changed` |
| **Examinar…** junto a **Carpeta de salida** | Elige dónde se escriben `logs/`, `reports/` y `rsmf/` (por defecto `rakvor-out`). | Nada hasta la ejecución: la carpeta usada se registra en `environment.json` |
| **Perito** e **ID del caso** (campos de texto) | El nombre del perito (por defecto, su usuario de Windows) y una referencia de caso opcional. | Nada hasta la ejecución: el perito se escribe en cada entrada de auditoría y en cada informe, el ID del caso en los informes |
| **Formato de custodia** | Colombia (Fiscalía) o Francia (scellés); siempre se agrega una copia en inglés. | `ui_jurisdiction_changed` |
| **Sello de tiempo confiable**: **Solicitarlo (envía solo un hash al servidor de abajo)** (casilla) y **Dirección de la TSA** | Activado por defecto. Pide a la autoridad RFC 3161 de esa dirección un sello de tiempo para el log de auditoría. | `ui_timestamp_changed` |
| **Examinar…** junto a **Certificado de firma (.p12/.pfx)** | Elige su certificado. Cada informe PDF se firma entonces con él. Escriba la **Contraseña del certificado** en el campo de debajo. La contraseña solo se guarda en memoria y nunca se registra. | `ui_signing_certificate_changed` (solo la ruta) |
| **Iniciar revisión** | Inicia la ejecución con los ajustes mostrados. Si no se hizo una vista previa con los ajustes actuales, primero lee las exportaciones como **Vista previa**; se niega a iniciar mientras falte una decisión. | `ui_start_clicked` (después de `ui_preview_run` cuando hizo la vista previa) y luego toda la ejecución (ver [Dónde van las salidas](#dónde-van-las-salidas)) |
| **Cancelar** | Se detiene tras el bloque, la exportación o el archivo en curso y escribe informes parciales. | `item_cancelled`, `run_cancelled` |
| **Abrir informe** | Abre el informe de estadísticas (`statistics.<LANG>.html`) de la ejecución terminada. | Nada |
| **Abrir carpeta de logs** | Abre la carpeta de logs de la ejecución. | Nada |
| **Abrir carpeta RSMF** | Abre la carpeta de los archivos `.rsmf` y de `trace.csv` de la ejecución. | Nada |
| **Abrir informe de hashes** | Tras una ejecución con **Registrar primero la evidencia con RV HashInv**: abre el informe de estadísticas de rv-hashinv. | Nada |
| **ID de evidencia** (panel de resultado) | Tras una ejecución en una carpeta del caso, lista el ID de evidencia de cada elemento (E0001…) y su control contra el registro. Solo lectura. | Nada |
| **Advertencias** (panel de resultado) | Lista los errores encontrados durante la ejecución. Solo lectura. | Nada aquí: la ejecución registra cada error como `item_error` |

El sello de tiempo solo es cualificado en el sentido de eIDAS si la dirección de la TSA es la de un prestador
cualificado de servicios de confianza (QTSP) inscrito en una lista de confianza de la UE; la dirección por defecto
(DigiCert) no lo es.

El selector **Idioma de la interfaz** (arriba a la derecha) cambia todas las etiquetas a la vez y se registra como
`ui_interface_language_changed`. Cuando RV Hub abre la aplicación sobre una carpeta del caso, el log empieza con
`ui_case_dir_from_launcher`.

## Ayuda integrada

Haga clic en **Cómo usar** en la barra superior para consultar el flujo de trabajo y la referencia de campos. Haga clic en **Cerrar** o pulse Esc para volver a la ventana. **Abrir la guía** abre la guía instalada si está disponible.

<!-- help:begin (generated from i18n help data: do not edit by hand) -->

### Revisar y convertir exportaciones de chat

RV RSMF lee exportaciones de chat y convierte las conversaciones a RSMF 2.0 para Relativity. Informa de cómo se interpretaron las exportaciones, qué archivos se escribieron y qué problemas se detectaron. Los resultados no permiten establecer la autenticidad o la exhaustividad de las exportaciones, ni si los mensajes describen fielmente lo ocurrido.

1. Agregue archivos, carpetas o rutas de exportación, o indique una carpeta de un caso existente para trabajar con su registro. Active el registro mediante RV HashInv para registrar los archivos seleccionados en el caso antes de convertirlos. Si usa solo el registro del caso, la aplicación omite la vista previa y puede que no avise de que faltan ajustes del analizador hasta la conversión. Agregue las rutas de las exportaciones si desea obtener una vista previa antes de convertirlas.
2. Ajuste las opciones de exportación de chat y obtenga una vista previa de las entradas seleccionadas. Compare las fechas y horas tal como aparecen en la fuente con sus valores en UTC. Indique la zona horaria, el orden de las fechas o la asignación CSV si el analizador lo solicita, y vuelva a generar la vista previa.
3. Elija los algoritmos de hash, los ajustes de los informes y, si corresponde, el sellado de tiempo o la firma de PDF. Inicie la revisión y preste atención a las advertencias y a los resultados parciales.
4. Abra los informes, los registros y la carpeta RSMF desde el área de resultados cuando estén disponibles. Revise las exportaciones que no se pudieron leer y los archivos RSMF no válidos, además de las conversiones correctas.

| Campo (como se ve) | Qué significa | ¿Obligatorio? | Qué escribir | No es válido si |
| --- | --- | --- | --- | --- |
| **Idioma de la interfaz** | Cambia el idioma de la ventana y de la ayuda. El idioma de los informes se elige por separado. | Opcional (por defecto: English) | Elija English, Español o Français. | - |
| **Abrir página de la versión** | Abre la página de la versión en el navegador cuando la comprobación al inicio detecta una versión más reciente. | Botón | Haga clic en el enlace cuando aparezca. | - |
| **1. Evidencia** | Archivos y carpetas de exportación que se revisarán. | Obligatorio | Agregue archivos, carpetas o rutas de exportación, o indique una carpeta de un caso existente para trabajar con su registro. Active el registro mediante RV HashInv para registrar los archivos seleccionados en el caso antes de convertirlos. | Una lista vacía desactiva el botón de inicio salvo si hay una carpeta de caso sin registro previo por RV HashInv. En ese caso el registro del caso proporciona las entradas. |
| **Agregar archivos…** | Agrega uno o varios archivos a la lista de entradas. También puede arrastrar archivos a la ventana. | Botón | En Windows, elija los archivos en el selector. | - |
| **Agregar carpeta…** | Agrega una carpeta a la lista de entradas. También puede arrastrar una carpeta a la ventana. | Botón | En Windows, elija una carpeta en el selector. | - |
| **…o escriba / pegue una ruta y presione Enter** | Permite agregar un archivo o una carpeta por su ruta. Agregue al menos una entrada, salvo si usa una carpeta del caso con el registro mediante RV HashInv desactivado. | Opcional (por defecto: Vacío) | Escriba o pegue la ruta y pulse Intro o haga clic en Agregar ruta. | - |
| **Agregar ruta** | Agrega a la lista de entradas la ruta del cuadro de texto. | Botón | Escriba una ruta y haga clic en el botón, o pulse Intro. | - |
| **x** | Quita la fila de la lista de entradas. El archivo o la carpeta permanece en el disco. | Botón | Haga clic en la x junto a la ruta que desea quitar. | - |
| **Incluir subcarpetas** | Incluye los archivos de las subcarpetas al recorrer las carpetas de entrada. | Opcional (por defecto: Activado) | Marque la casilla para incluir las subcarpetas. Desmárquela para revisar solo los archivos del primer nivel de cada carpeta de entrada. | - |
| **Carpeta del caso** | Vincula la ejecución a una carpeta del caso y fija la ubicación de las salidas. Con el registro desactivado, si la lista de entradas está vacía se usan los archivos registrados en el caso. | Opcional (por defecto: Vacío, salvo si se indica al iniciar) | Escriba la ruta de la carpeta. Para inicializar un caso nuevo, indique su identificador. | - |
| **Examinar…** | Rellena el campo de la carpeta del caso con la carpeta que elija. | Botón | En Windows, elija una carpeta en el selector. | - |
| **Registrar primero la evidencia con RV HashInv** | Ejecuta RV HashInv sobre las entradas seleccionadas antes de convertirlas para registrarlas en el caso. Aparece al indicar una carpeta del caso. | Opcional (por defecto: Desactivado) | Marque la casilla para activar el registro. Para iniciar se necesita al menos una entrada y que la aplicación pueda localizar el ejecutable de RV HashInv. | - |
| **Origen** | Determina cómo se identifica el formato de exportación del chat. Si elige un formato, se aplica su analizador a toda la ejecución. | Opcional (por defecto: Detectar automáticamente) | Elija una opción. Detectar automáticamente, WhatsApp (.txt / .zip), Telegram Desktop (JSON), Microsoft Teams (.msg), CSV (herramienta forense móvil). | - |
| **Zona horaria del dispositivo** | Permite interpretar horas locales sin desfase UTC. Es obligatorio si el analizador solicita una zona horaria. Si el nombre no se reconoce, se conserva el valor anterior. | Opcional (por defecto: Vacío) | Escriba la zona horaria IANA del dispositivo, por ejemplo Europe/Paris o America/Bogota. | Nombre IANA desconocido o campo vacío para WhatsApp, fechas locales de Telegram sin date_unixtime u horas locales de CSV sin desfase ni zona horaria. |
| **Zonas habituales** | Rellena la zona horaria del dispositivo a partir de una lista de nombres IANA habituales. | Opcional (por defecto: Sin selección) | Elija la zona horaria que usaba el dispositivo de origen. | - |
| **Orden de las fechas** | Determina cómo se leen las fechas numéricas. Elija un orden si el analizador señala fechas ambiguas. | Opcional (por defecto: Detectar en el archivo) | Elija una opción. Detectar en el archivo, Día / mes / año, Mes / día / año, Año / mes / día. | La detección automática no puede resolver fechas ambiguas. |
| **Custodio (propietario del dispositivo)** | Indica a quién identificar como custodio en los datos convertidos. | Opcional (por defecto: Vacío (sin custodio indicado)) | Escriba el nombre del participante o selecciónelo entre las sugerencias de la vista previa. | - |
| **Participantes encontrados** | Rellena el campo del custodio con un participante identificado en la vista previa. Aparece cuando se encuentran participantes. | Opcional (por defecto: Sin selección) | Elija un participante de la lista. | - |
| **Perfil CSV** | Selecciona el perfil de columnas para exportaciones CSV. Los perfiles de XRY y Cellebrite son preliminares. | Opcional (por defecto: Genérico) | Elija una opción. Genérico, XRY (borrador), Cellebrite (borrador). | - |
| **Archivo de correspondencia CSV (.toml)** | Proporciona una asignación de columnas personalizada para importar CSV. Indique una asignación si el analizador no puede asociar las columnas obligatorias. | Opcional (por defecto: Vacío (se usa la asignación del perfil)) | Escriba la ruta de un archivo TOML existente que use los nombres de columna de la exportación. | La ruta indicada no apunta a un archivo o no se pueden asignar las columnas obligatorias. |
| **Examinar…** | Rellena el campo de asignación CSV con el archivo que elija. | Botón | En Windows, elija un archivo .toml cuando se muestren las opciones CSV. | - |
| **Nombre de la plataforma** | Sustituye el nombre de la plataforma que se escribe en el RSMF. | Opcional (por defecto: Vacío (se usa la plataforma de la conversación analizada)) | Escriba el nombre de plataforma que desea usar en la salida. | - |
| **Vista previa** | Lee las exportaciones seleccionadas con los ajustes actuales y muestra una muestra de los datos interpretados sin escribir archivos de conversión. Se habilita si hay entradas y no hay una ejecución en curso. | Botón | Haga clic para revisar las horas, los remitentes y los mensajes de muestra antes de convertir. | - |
| **Vista previa** | Expande o contrae los resultados de la vista previa, con ejemplos de fechas y horas tal como aparecen en la fuente y en UTC. La vista previa muestra la interpretación del analizador y no permite establecer la autenticidad de la exportación. | Botón | Haga clic en el encabezado de la vista previa cuando aparezca. Se muestra expandido por defecto. | - |
| **2. Algoritmos de hash (elija 1 o 2)** | Define las huellas que se calculan para cada archivo. En un caso se puede agregar o sustituir un algoritmo para cotejar las huellas con el registro. | Obligatorio | Seleccione uno o dos. Al inicio está seleccionado sha256. | La última casilla marcada no se puede desmarcar. Si hay dos marcadas, las demás quedan desactivadas. |
| **md5** | Calcula la huella md5 de cada archivo. | Opcional (por defecto: Desmarcada) | Marque o desmarque la casilla respetando el límite de uno o dos algoritmos. | - |
| **sha1** | Calcula la huella sha1 de cada archivo. | Opcional (por defecto: Desmarcada) | Marque o desmarque la casilla respetando el límite de uno o dos algoritmos. | - |
| **sha256** | Calcula la huella sha256 de cada archivo. | Opcional (por defecto: Marcada) | Marque o desmarque la casilla respetando el límite de uno o dos algoritmos. | - |
| **sha512** | Calcula la huella sha512 de cada archivo. | Opcional (por defecto: Desmarcada) | Marque o desmarque la casilla respetando el límite de uno o dos algoritmos. | - |
| **sha3-256** | Calcula la huella sha3-256 de cada archivo. | Opcional (por defecto: Desmarcada) | Marque o desmarque la casilla respetando el límite de uno o dos algoritmos. | - |
| **blake3** | Calcula la huella blake3 de cada archivo. | Opcional (por defecto: Desmarcada) | Marque o desmarque la casilla respetando el límite de uno o dos algoritmos. | - |
| **Idioma de los informes** | Define el idioma de los informes generados independientemente del idioma de la interfaz. | Opcional (por defecto: El idioma de la interfaz) | Elija English, Español, Français o los tres idiomas. | - |
| **Carpeta de salida** | Define la carpeta base de las ejecuciones independientes. Si indica una carpeta del caso, esta determina la ruta de salida y bloquea el campo. | Obligatorio | Introduzca la ruta de una carpeta con permiso de escritura. El valor inicial es rakvor-out. | Sin una carpeta del caso, una ruta vacía desactiva Iniciar revisión. Una carpeta dentro de una carpeta de evidencia se rechaza antes de escribir nada. La ejecución falla si no se puede escribir en esa carpeta. |
| **Examinar…** | Rellena el campo de salida independiente con la carpeta que elija. | Botón | En Windows, elija una carpeta. El botón se oculta si hay una carpeta del caso. | - |
| **Perito** | Define el nombre del examinador que se registra en la ejecución y los informes. | Opcional (por defecto: Usuario actual del sistema operativo. Si deja el campo vacío, se usa el mismo valor.) | Escriba el nombre o identificador del examinador. | - |
| **ID del caso** | Identifica el caso en los informes. Es obligatorio para inicializar una carpeta del caso nueva. En un caso existente, el identificador que indique debe coincidir con el ya registrado. | Opcional (por defecto: Vacío) | Escriba el identificador del caso o deje el campo vacío para una ejecución independiente sin identificador o para usar el de un caso existente. | Falta en un caso nuevo o no coincide con el identificador del caso existente. |
| **Formato de custodia** | Elige la jurisdicción del formulario de cadena de custodia. Un caso existente usa su jurisdicción registrada. | Opcional (por defecto: Colombia (Fiscalía)) | Elija Colombia o Francia. | - |
| **Sello de tiempo confiable** | Contacta el servidor de la dirección de la TSA; solo se envía una huella. Solicita un sello de tiempo RFC 3161 para la última huella de la cadena de auditoría. El sello se aplica a la huella registrada y no permite establecer cuándo se enviaron los mensajes ni si son auténticos. | Opcional (por defecto: Activado) | Marque la casilla para solicitar un sello de tiempo. Desmárquela para trabajar sin conexión y sin enviar una solicitud a la autoridad de sellado de tiempo. Para evitar también la búsqueda de actualizaciones, defina RV_NO_UPDATE_CHECK=1 antes de iniciar la aplicación. | - |
| **Dirección de la TSA** | Define la dirección de la autoridad de sellado de tiempo. El campo se deshabilita al desactivar el sellado de tiempo. | Opcional (por defecto: http://timestamp.digicert.com) | Introduzca la dirección HTTP o HTTPS de una autoridad de sellado de tiempo. Con el sellado activado, una dirección vacía desactiva Iniciar revisión; un esquema no admitido deja el sello pendiente. El campo se puede editar cuando el sellado está activado. | - |
| **Certificado de firma (.p12/.pfx)** | Proporciona el archivo PKCS#12 que se usa para firmar los PDF generados. La firma se aplica al PDF y no permite establecer la veracidad de los hallazgos que contiene. El archivo debe contener una clave privada RSA. | Opcional (por defecto: Vacío (firma de PDF desactivada)) | Escriba la ruta de un archivo .p12 o .pfx existente. | La ruta indicada no apunta a un archivo. |
| **Examinar…** | Rellena el campo del certificado de firma con el archivo que elija. | Botón | En Windows, elija un archivo .p12 o .pfx. | - |
| **Contraseña del certificado** | Desbloquea el archivo de firma si tiene contraseña. El campo oculta la contraseña y la aplicación la conserva en memoria sin registrarla. | Opcional (por defecto: Vacío) | Escriba la contraseña del archivo PKCS#12 si hace falta. | - |
| **Iniciar revisión** | Inicia la revisión y la conversión. Se habilita si no hay una ejecución en curso, hay entradas o una carpeta del caso con el registro desactivado, se ha indicado una ubicación de salida y la vista previa no detecta problemas de configuración que impidan continuar. Al hacer clic se aplican comprobaciones adicionales que pueden rechazar los ajustes. | Botón | Complete los ajustes que solicite la vista previa y haga clic para iniciar. | - |
| **Cancelar** | Solicita detener una ejecución en curso. La ejecución puede dejar salidas parciales. | Botón | Haga clic durante la ejecución y espere a que se detenga el procesamiento. | - |
| **ID de evidencia** | Expande o contrae los identificadores de evidencia y sus estados en el registro, cuando están disponibles. Indican su relación con el registro del caso y no permiten establecer la autenticidad de las exportaciones. | Botón | Haga clic en el encabezado de los identificadores de evidencia cuando aparezca. Se muestra expandido por defecto. | - |
| **Abrir informe** | Abre el informe HTML de estadísticas cuando hay un resultado. Si se seleccionaron los tres idiomas, abre el informe en inglés. | Botón | Haga clic en el área de resultados. | - |
| **Abrir carpeta de logs** | Abre la carpeta de registros de la ejecución cuando hay un resultado. | Botón | Haga clic en el área de resultados para localizar audit.jsonl y los demás archivos de registro. | - |
| **Abrir carpeta RSMF** | Abre la carpeta de salida de la conversión cuando el resultado incluye un directorio RSMF. | Botón | Haga clic en el área de resultados cuando aparezca el botón. | - |
| **Abrir informe de hashes** | Abre el informe de estadísticas del registro de RV HashInv en el idioma de informe elegido (inglés si se eligieron todos los idiomas). Si no existe ese archivo HTML, abre la carpeta de informes del registro. | Botón | Haga clic en el área de resultados cuando haya una carpeta de informes del registro. | - |
| **Advertencias** | Expande o contrae las advertencias recopiladas durante el procesamiento. Las advertencias describen problemas que encontró la herramienta y no permiten establecer si el contenido del chat es verídico. | Botón | Haga clic en el encabezado de advertencias cuando aparezca. Se muestra desplegado por defecto. | - |

Qué escribe y muestra:

- En una ejecución independiente se escriben los registros en [salida]/logs/[RUN-ID], los informes en [salida]/reports/[RUN-ID] y los archivos de conversión en [salida]/rsmf/[RUN-ID].
- En una ejecución vinculada a un caso se escriben logs/, reports/ y rsmf/ en [caso]/runs/rv-rsmf/[RUN-ID] y se anota la ejecución en el registro del caso. Si se activa el registro mediante RV HashInv, este tiene su propia ejecución y sus propios informes en el caso.
- En rsmf, busque YYYY-MM-DD.rsmf o undated.rsmf dentro de cada exportación y conversación. Los días divididos usan sufijos como -part01. Las trazas de conversión son trace.csv, trace.json y conversions.json.
- Los informes incluyen statistics.json, statistics.[LANG].html y statistics.[LANG].pdf. Cada carpeta de elemento en items/ incluye technical.json, summary.json y custody.json.
- Los registros incluyen audit.jsonl, audit.log, hashes.csv y environment.json. La conversión no verifica el registro de auditoría final. Ejecute rv-rsmf verify-log por separado sobre audit.jsonl. Si la verificación de la cadena es satisfactoria, no se han detectado modificaciones, eliminaciones ni cambios de orden que rompan la cadena. Para detectar un truncamiento o una reescritura completa se necesita una referencia externa de confianza. No se puede demostrar que las entradas posteriores a la última referencia estén completas.

La evidencia nunca se modifica: las herramientas Rakvor solo la leen. Cada resultado es una señal, no un veredicto: dice lo que se observó, no lo que prueba.
<!-- help:end -->

## Tarea 1: Revisar una exportación antes de convertirla

1. Ejecute `preview` sobre la exportación. Lee la exportación exactamente como lo haría `convert`, y no escribe ni
   registra nada:

   ```powershell
   rv-rsmf preview -i evidence\whatsapp-ambiguous.txt --timezone Europe/Madrid
   ```

2. Lea la respuesta. Cuando la exportación no decide la zona horaria, el orden de las fechas o las columnas CSV,
   `preview` se detiene con el código de salida 2 y dice qué decisión le corresponde a usted. Aquí todos los días y
   meses de la muestra son 12 o menos (`preview` imprime la ruta completa de la exportación; abajo, la carpeta desde
   la que se ejecutaron los comandos se abrevia como `…`):

   ```text
   error: …\evidence\whatsapp-ambiguous.txt: the day/month order of the dates cannot be decided from the file (possible: dmy, mdy); give --date-order. Lines: line 1: 03/04/26, 9:05 AM - Carla Méndez: Buenos días | line 3: 05/04/26, 1:30 PM - Carla Méndez: Yes: 10 AM at the office
   ```

3. Decida a partir de la configuración de idioma y región del teléfono, del contenido ("see you on 05/06?") o de otro
   registro de la misma conversación, y vuelva a hacer la vista previa con su elección:

   ```powershell
   rv-rsmf preview -i evidence\whatsapp-ambiguous.txt --timezone Europe/Madrid --date-order dmy
   ```

   ```text
   …\evidence\whatsapp-ambiguous.txt [whatsapp]
     chat_file: whatsapp-ambiguous.txt
     date_order: dmy
     date_order_basis: examiner choice (--date-order): every day and month is 12 or less
     date_order_option: dmy
     date_order_option_used: yes
     lines_read: 4
     timezone: Europe/Madrid
     variant: android
     conversations: 1  participants: 2  events: 4
     finding: DATE_ORDER_CHOSEN (info)
     as written             UTC                    from                 text
     03/04/26, 9:05 AM      2026-04-03T07:05:00Z   Carla Méndez         Buenos días
     03/04/26, 9:06 AM      2026-04-03T07:06:00Z   Diego Torres         Hi Carla, see you on 05/06?
     05/04/26, 12:00 AM     2026-04-04T22:00:00Z   Diego Torres         Midnight test
     05/04/26, 1:30 PM      2026-04-05T11:30:00Z   Carla Méndez         Yes: 10 AM at the office
   ```

4. Compare algunas líneas con la exportación y con lo que dice el custodio. Luego use las mismas opciones con
   `convert` (Tarea 2).

**Qué escribe:** nada. Solo lee.

**Cómo leer el resultado:** el código de salida 0 significa que cada exportación se puede convertir con estas
opciones; 1, que una exportación no se puede leer (o que no se encontró ninguna exportación de chat); 2, que hace falta
una decisión. La columna `as written` es la hora en la exportación; `UTC`, la hora tras la conversión con su zona
horaria. Indique la zona del **teléfono**, con su nombre IANA, no un desfase fijo como `UTC+1` (no tiene en cuenta el
horario de verano).

Opciones de la vista previa (`convert` acepta las mismas opciones de chat):

| Opción | Qué fija |
| --- | --- |
| `--input` (`-i`) | Un archivo o una carpeta de exportación. Repítala para varios. |
| `--recursive` (`-r`) | Buscar también en las subcarpetas. |
| `--limit` | Mensajes mostrados por exportación (por defecto 20). |
| `--json` | Un objeto JSON por exportación, para scripts. |
| `--source` | Fuerza el lector: whatsapp, telegram, teams-msg o csv (para un archivo renombrado). |
| `--timezone` (`-z`) | La zona horaria IANA del dispositivo. Obligatoria para las exportaciones de WhatsApp y CSV. |
| `--date-order` | dmy, mdy o ymd, cuando todas las fechas pueden leerse de las dos maneras. |
| `--custodian` | El propietario del dispositivo tal como lo nombra la exportación: custodio RSMF, y autor de los mensajes escritos como "You"/"Tú"/"Vous". |
| `--csv-map` | Su correspondencia de columnas TOML para un archivo CSV. |
| `--csv-profile` | Perfil CSV integrado: generic (por defecto), xry-draft o cellebrite-draft (borradores, aún no cotejados con exportaciones reales). |
| `--platform-name` | El nombre de la plataforma que muestra Relativity. |

## Tarea 2: Convertir exportaciones

1. Compruebe la compilación una vez en este PC: `rv-rsmf self-test` debe imprimir `PASS` para cada algoritmo (código
   de salida 0).
2. Ejecute la conversión sobre una copia verificada de las exportaciones, nunca sobre la única copia. Indique la
   carpeta de la exportación con `-r`, para que sus archivos multimedia vengan con ella. Quite `--no-timestamp` cuando
   el PC pueda llegar a la TSA: la ejecución obtiene entonces también el sello de tiempo (`timestamp: ok …`).

   ```powershell
   rv-rsmf convert -i evidence -r --timezone Europe/Paris --date-order dmy --hash sha256,md5 --lang es --case CASE-2026-014 --actor "Ana Ruiz" --no-timestamp
   ```

3. Lea el resumen. Sobre una copia de las exportaciones de muestra (`examples\sample\evidence`, 8 exportaciones en 16
   archivos) en `evidence`, sin red (`--no-timestamp`), el comando anterior imprime:

   ```text
   DONE  run 20261126T211547Z-357716
     items: 16  bytes: 99559  errors: 0  elapsed: 0.7 s
     findings: high 0, medium 10, low 2, info 24
     timestamp: off
     report: rakvor-out\reports\20261126T211547Z-357716\statistics.es.html
     logs:   rakvor-out\logs\20261126T211547Z-357716
     rsmf:   8 export(s), 10 conversation(s), 49 event(s), 17 file(s) -> rakvor-out\rsmf\20261126T211547Z-357716
   ```

4. Abra el archivo de `report:`. Luego, para cada exportación, abra `technical.<LANG>.html` (para el perito) o
   `summary.<LANG>.html` (para el cliente), y coteje algunos mensajes con la exportación mediante `trace.csv` (en la
   carpeta de `rsmf:`). Cargue los archivos `.rsmf` en Relativity.

**Qué escribe:** `rakvor-out/logs/<RUN-ID>/` (log de auditoría, `hashes.csv`, `environment.json`),
`rakvor-out/reports/<RUN-ID>/` (informe de estadísticas y, por exportación, una revisión técnica, un resumen y un
formato de custodia) y `rakvor-out/rsmf/<RUN-ID>/` (los archivos `.rsmf`, `trace.csv`, `trace.json`,
`conversions.json`).

**Cómo leer el resultado:** `DONE` con código de salida 0 significa que no hay hallazgos de severidad alta.
`DONE (high-severity findings)` con código de salida 3 significa que una exportación no se pudo leer (`PARSER_FAILED`)
o que un archivo RSMF no pasó la validación o la relectura: no cargue ese archivo. El código de salida 2 antes de
escribir nada significa que falta una decisión (Tarea 1). Cada hallazgo dice lo que muestra y lo que no demuestra;
[usage.es.md](usage.es.md#4-interpretar-cada-hallazgo) indica qué comprobar después para cada código.
`timestamp: pending` significa que no se pudo llegar a la autoridad (ver Tarea 6). `--progress jsonl` imprime un
evento JSON por línea para scripts; **Ctrl+C** detiene la ejecución y escribe informes parciales (código de salida
130).

Opciones de la conversión:

| Opción | Qué fija |
| --- | --- |
| `--input` (`-i`) | Un archivo o una carpeta que convertir. Repítala para varios. |
| `--input-list` (`-L`) | Un archivo de texto con una ruta por línea. |
| `--recursive` (`-r`) | Leer también las subcarpetas. |
| `--hash` (`-H`) | Uno o dos de md5, sha1, sha256, sha512, sha3-256, blake3 (por defecto sha256). |
| `--out` (`-o`) | Carpeta de salida (por defecto `rakvor-out`). Una carpeta dentro de una carpeta de evidencia se rechaza antes de escribir nada. |
| `--lang` (`-l`) | Idioma de los informes: en, es, fr o all. |
| `--actor` (`-a`) | Nombre del perito en el log de auditoría y en los informes. |
| `--case` (`-c`) | Identificador del caso impreso en los informes. |
| `--progress` (`-p`) | bar, jsonl (un evento JSON por línea) o none. |
| `--jurisdiction` (`-j`) | Formato de custodia: co (Colombia) o fr (Francia). |
| `--tsa-url` | Autoridad RFC 3161 (por defecto `http://timestamp.digicert.com`). |
| `--no-timestamp` | Sin solicitud de sello de tiempo (laboratorios sin red). |
| `--sign-cert` | Su certificado `.p12`/`.pfx`: cada informe PDF se firma con él. |
| `--sign-pass-env` | La variable de entorno que contiene su contraseña (por defecto `RV_SIGN_PASSWORD`). |
| `--source`, `--timezone` (`-z`), `--date-order`, `--custodian`, `--csv-map`, `--csv-profile`, `--platform-name` | Cómo se leen las exportaciones (Tarea 1). |
| `--case-dir` | La carpeta compartida del caso (Tarea 3). |
| `--evidence` (`-E`) | ID de evidencia registrados que convertir (Tarea 3). |
| `--intake` | hashinv: registrar primero la evidencia con rv-hashinv (Tarea 3). |
| `--hashinv-exe` | El programa rv-hashinv que se usa con `--intake hashinv` (Tarea 3). |

## Tarea 3: Convertir exportaciones en una carpeta del caso

1. Elija una carpeta para el caso, en el volumen del caso, por ejemplo `cases\CASE-2026-014`. En la carpeta del caso,
   rv-rsmf es una herramienta de análisis: verifica cada archivo contra el registro de evidencias que escribe la
   herramienta de recepción, rv-hashinv. Nunca escribe el registro.
2. Registre y convierta en un solo paso: `--intake hashinv` ejecuta primero rv-hashinv sobre la misma evidencia (crea
   el caso, así que indique `--case` y `--jurisdiction`). rv-hashinv se busca en `--hashinv-exe`, `RV_HASHINV`, junto
   a rv-rsmf, en la carpeta de instalación de RV HashInv y luego en el `PATH`. Si el caso ya se registró antes, quite
   `--intake hashinv`.

   ```powershell
   rv-rsmf convert -i evidence -r --case-dir cases\CASE-2026-014 --case CASE-2026-014 --jurisdiction co --timezone Europe/Paris --date-order dmy --intake hashinv --no-timestamp
   ```

3. Lea la última línea del resumen:

   ```text
     case:   CASE-2026-014 (analysis) registered 0 (new 0), verified 16, mismatched 0, not in registry 0
   ```

4. Más adelante, para volver a convertir algunos elementos registrados, indique sus ID (aquí el archivo CSV y su
   correspondencia):

   ```powershell
   rv-rsmf convert --case-dir cases\CASE-2026-014 --evidence E0001,E0002 --timezone Europe/Madrid --no-timestamp
   ```

**Qué escribe:** la ejecución en `runs/rv-rsmf/<RUN-ID>/logs`, `/reports` y `/rsmf`, y sus entradas `run_started` y
`run_finished` en `case-log.jsonl` (con `--intake hashinv`, rv-hashinv escribe además `case.json`, el registro
`evidence/registry.json` y `.csv` y su propia ejecución en `runs/rv-hashinv/`).

**Cómo leer el resultado:** `verified` cuenta los archivos cuyos hashes coinciden con el registro. Un archivo que
difiere del registro recibe el hallazgo alto `EVIDENCE_HASH_MISMATCH_WITH_CASE` (se convierte igualmente); un archivo
que no está en el registro recibe `EVIDENCE_NOT_IN_CASE_REGISTRY` (medio). El código de salida 3 antes de leer nada
significa que la carpeta del caso no pasó la verificación: no se escribió nada en ella (ejecute la Tarea 5). El código
de salida 2 significa un error de uso o una decisión que falta, por ejemplo una carpeta que pertenece a otro caso o un
ID de evidencia desconocido. Con `--evidence`, o sin `-i`, una decisión que falta se detecta durante la ejecución
(`PARSER_FAILED`) y no antes: haga primero la vista previa.

## Tarea 4: Validar archivos RSMF

1. Ejecute `validate` sobre la carpeta `rsmf` de una ejecución (se recorre de forma recursiva), o sobre cualquier
   archivo `.rsmf`, nuestro o de otra herramienta:

   ```powershell
   rv-rsmf validate rakvor-out\rsmf\20261126T211547Z-357716
   ```

2. Lea la salida: una línea por archivo (se muestran las primeras; la ejecución de la Tarea 2 tiene 17 archivos):

   ```text
   OK       rakvor-out\rsmf\20261126T211547Z-357716\001-generic-csv-000001\Grupo-obra-aae949\2026-10-24.rsmf  (1 events, 0 attachments)
   OK       rakvor-out\rsmf\20261126T211547Z-357716\001-generic-csv-000001\Grupo-obra-aae949\2026-10-25.rsmf  (2 events, 1 attachments)
   OK       rakvor-out\rsmf\20261126T211547Z-357716\002-xry-like-csv-000004\chat-001-1ad5d4\2026-03-14.rsmf  (3 events, 0 attachments)
   ```

3. Vuelva a ejecutarlo sobre la copia que entrega, después de cada transferencia.

**Qué escribe:** nada. Solo lee.

**Cómo leer el resultado:** `OK` (código de salida 0 cuando todos los archivos lo están) significa que el archivo pasa
el esquema oficial RSMF 2.0 y las comprobaciones estrictas (claves desconocidas, referencias, horas UTC, conteos,
presencia de cada adjunto). `INVALID` (código de salida 3) va seguido de una línea por problema (`schema: …`,
`strict: …`). `ERROR` (código de salida 1) significa que un archivo no se pudo leer (no es un mensaje RSMF, no tiene
`rsmf.zip`). No muestra cómo presenta el archivo una versión concreta de Relativity.

## Tarea 5: Verificar una ejecución y un caso

1. Indique a `verify-log` la carpeta de logs de la ejecución (o el `audit.jsonl` que contiene):

   ```powershell
   rv-rsmf verify-log rakvor-out\logs\20261126T211547Z-357716
   ```

2. Lea la salida:

   ```text
   OK  131 entries, chain intact: rakvor-out\logs\20261126T211547Z-357716\audit.jsonl
       truncation not detectable without a timestamp or case record
       outputs: 201 verified of 201 recorded (md5, sha256)
   ```

3. Si la ejecución tiene sello de tiempo, agregue `--tsa-ca <raíces de la TSA.pem>` para comprobar también la cadena
   de certificados de la TSA contra los certificados raíz de la propia TSA.
4. Para una carpeta del caso, ejecute `verify-case` sobre la carpeta que contiene `case.json`; `--rehash` vuelve a
   leer además cada elemento registrado:

   ```powershell
   rv-rsmf verify-case cases\CASE-2026-014 --rehash
   ```

   Después de la Tarea 3 (la ejecución de recepción de rv-hashinv y las dos ejecuciones de rv-rsmf):

   ```text
   OK  case CASE-2026-014: 8 case-log entries, 16 registered items, 3 runs verified: cases\CASE-2026-014
       outputs: 414 verified of 414 recorded by the runs' audit logs
       re-hashed 16 of 16 registered items: 16 match the registry
       final case-log entry: #8 9f2c…
       note: a case whose logs were all rewritten, or cut at the end with their run folders, cannot be told from an original: compare the final hash with a copy kept elsewhere
   ```

**Qué escribe:** nada. Los dos comandos solo leen.

**Cómo leer el resultado:** `OK` (código de salida 0) de `verify-log` significa que ninguna entrada se editó, borró ni
reordenó, que cada token de sello de tiempo coincide, y que cada archivo `.rsmf`, cada traza, cada informe,
`hashes.csv` y `environment.json` conservan el hash que registró el log. La línea `truncation` dice qué ancla el final
del log: una ejecución sin sello de tiempo y fuera de una carpeta del caso no puede demostrar que no se quitó ninguna
entrada de su final. `OK` de `verify-case` significa que el log del caso, el registro, el log de auditoría de cada
ejecución (de cada herramienta Rakvor) y las salidas registradas de las ejecuciones están intactos. También es un problema una carpeta de ejecución que el log del caso no anuncia, o una ejecución terminada
cuyo final falta allí. Los elementos registrados en una ruta de red se nombran, no se abren, salvo que añada
`--allow-network-paths`: esa ruta la escribió quien creó el caso. Añada
`--tsa-ca <archivo de CA>` para comprobar también quién emitió los sellos de tiempo; sin él, es una advertencia. `BROKEN` (código
de salida 3) lista un problema por línea. El código de salida 1 significa que el log o el archivo `--tsa-ca` no se
pueden leer, o que la carpeta no es una carpeta de caso (no tiene `case.json`). La revocación del certificado de la TSA
nunca se comprueba.

## Tarea 6: Agregar el sello de tiempo después de trabajar sin red

1. Sin red, ejecute la conversión como de costumbre, o con `--no-timestamp` (o `RV_NO_TIMESTAMP=1`) para que no se
   envíe ninguna solicitud. Sin `--no-timestamp`, el resumen muestra `timestamp: pending`.

   ```powershell
   rv-rsmf convert -i evidence\telegram -r -o offline --no-timestamp
   ```

2. Cuando vuelva la red, agregue el sello de tiempo a la carpeta de logs de la ejecución:

   ```powershell
   rv-rsmf timestamp offline\logs\20261126T211626Z-5dc7c2
   ```

3. Lea el resultado: `OK  timestamp 2026-11-26T21:16:34Z by http://timestamp.digicert.com covers entry #31`. Use
   `--tsa-url` para elegir otra autoridad y `--actor` para nombrar al perito en la nueva entrada de auditoría.
4. Haga la Tarea 5 sobre la misma carpeta. Ahora muestra la línea del sello de tiempo y `TSA signature valid`:

   ```text
   OK  32 entries, chain intact: offline\logs\20261126T211626Z-5dc7c2\audit.jsonl
       timestamp 2026-11-26T21:16:34Z by http://timestamp.digicert.com covers entry #31: TSA signature valid (signer: CN=DigiCert SHA256 RSA4096 Timestamp Responder 2026 1,O=DigiCert\, Inc.,C=US); chain not checked (pass --tsa-ca <CA bundle> to validate it)
       truncation not excluded: the timestamp's authority was not checked against a trusted list (use --tsa-ca)
       outputs: 43 verified of 44 recorded (sha256), 1 skipped
       not re-hashed: logs/timestamp-00031.tsr (RFC 3161 token: checked by the timestamp verification)
   ```

**Qué escribe:** `timestamp-<SEQ>.tsr` (el token RFC 3161) y `timestamp-<SEQ>.json` en la carpeta de logs, y la
entrada `timestamp_obtained` en `audit.jsonl`.

**Cómo leer el resultado:** el código de salida 0 significa que el sello de tiempo se obtuvo y se registró. El código
de salida 1 significa que no se pudo llegar a la autoridad; nada cambió, así que vuelva a intentarlo más tarde. El
código de salida 3 significa que el log falta o está roto; no se agrega ningún sello de tiempo a un log con la cadena rota. El sello
de tiempo demuestra cuándo existía el log, no que la exportación sea auténtica.

## Otros comandos

| Comando | Qué hace |
| --- | --- |
| `rv-rsmf self-test` | Comprueba cada algoritmo de hash contra valores de prueba publicados. |
| `rv-rsmf update-check` | Indica si hay publicada una versión más reciente. Solo avisa: no se descarga nada. `RV_NO_UPDATE_CHECK=1` lo desactiva. |
| `rv-rsmf describe --json` | Imprime la descripción de la herramienta para RV Hub. No lee ni escribe nada. |

## Códigos de salida

| Código | Significado | Lo devuelve |
| --- | --- | --- |
| 0 | Terminado; ningún hallazgo de severidad alta (`preview`: cada exportación se puede convertir; comandos de verificación: todo lo comprobado está intacto). | todos los comandos |
| 1 | Error de ejecución: entrada inexistente, salida no escribible, log del caso bloqueado, contraseña del certificado incorrecta, rv-hashinv no encontrado o fallido, una exportación o un archivo `.rsmf` que no se puede leer, TSA inaccesible (solo `timestamp`; `convert` muestra `timestamp: pending` y continúa), carpeta que no es de caso, self-test fallido, o una comprobación de versiones que no se pudo hacer. | `convert`, `preview`, `validate`, `verify-log`, `verify-case`, `timestamp`, `self-test`, `update-check` |
| 2 | Error de uso (opción desconocida, valor incorrecto, más de dos algoritmos, carpeta de otro caso, ID de evidencia desconocido), o una decisión que solo el perito puede tomar: `--timezone`, `--date-order` o una correspondencia CSV. | todos los comandos (opción desconocida); `convert`, `preview` |
| 3 | Al menos un hallazgo de severidad alta, un archivo RSMF no válido, un log roto, una verificación del caso fallida o (para `update-check`) una versión más reciente. | `convert`, `validate`, `verify-log`, `verify-case`, `timestamp`, `update-check` |
| 130 | Cancelado con Ctrl+C: se escriben informes parciales y la cancelación consta en el log de auditoría. | `convert` |

## Dónde van las salidas

```mermaid
flowchart TB
    OUT["--out (por defecto rakvor-out)"] --> L["logs/&lt;RUN-ID&gt;/<br/>audit.jsonl · audit.log · hashes.csv<br/>environment.json · timestamp-SEQ.tsr/.json"]
    OUT --> R["reports/&lt;RUN-ID&gt;/<br/>statistics.json/.LANG.html/.LANG.pdf"]
    R --> I["items/NNNNN-exportación/<br/>technical · summary · custody"]
    OUT --> S["rsmf/&lt;RUN-ID&gt;/<br/>NNN-exportación/conversación/AAAA-MM-DD.rsmf<br/>trace.csv · trace.json · conversions.json"]
    CASE["--case-dir CASO"] --> CJ["case-log.jsonl<br/>(case.json, registro: rv-hashinv)"]
    CASE --> RUN["runs/rv-rsmf/&lt;RUN-ID&gt;/<br/>logs/ + reports/ + rsmf/"]
```

Sin `--case-dir`, cada ejecución crea `logs/<RUN-ID>/`, `reports/<RUN-ID>/` y `rsmf/<RUN-ID>/` dentro de `--out` (por
defecto `.\rakvor-out`, relativo a la carpeta actual). Con `--case-dir`, van a `<CASE>/runs/rv-rsmf/<RUN-ID>/`.
Conserve la carpeta de logs con los informes y los archivos `.rsmf`: es la prueba de lo que se hizo.
