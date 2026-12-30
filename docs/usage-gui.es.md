> La versión de referencia es la inglesa ([usage-gui.md](usage-gui.md)); esta traducción la sigue.

# Uso de la aplicación de escritorio (Windows 10/11)

Inicie **RV RSMF** desde el menú Inicio (instalador) o haga doble clic en `rv-rsmf-gui.exe` (zip portable).
No hace falta instalar ningún otro programa; la aplicación también funciona en máquinas virtuales sin controlador
gráfico (renderizado por software).

![Ventana principal](images/gui-main.png)

## Cómo usar (ayuda integrada)

El botón **Cómo usar**, a la derecha de la barra superior, abre la guía de conversión en la ventana. Muestra los pasos, los campos y botones en el orden del formulario y dónde se escriben los resultados. Sitúe el puntero sobre un control para leer su descripción. Un asterisco marca los datos obligatorios de evidencia, algoritmos de hash y carpeta de salida. El caso proporciona automáticamente la carpeta de salida. La vista previa resalta la zona horaria o el orden de fechas cuando se necesita un valor.

Haga clic en **Cerrar** o pulse Esc para cerrar el panel. **Abrir la guía** abre la guía rápida instalada en el idioma de la interfaz si el archivo está disponible. El registro de auditoría de la siguiente ejecución incluye las acciones de ayuda ya realizadas (`ui_help_opened`, `ui_help_guide_opened`, `ui_help_closed`).

```mermaid
flowchart LR
    A["Abrir la ayuda"] --> B["Consultar pasos, controles y salidas"]
    B --> C["Abrir la guía instalada"]
    B --> D["Volver al formulario"]
```

El recorrido de carpetas omite los enlaces simbólicos, las uniones (junctions) y los archivos especiales. La advertencia y el informe estadístico muestran la cantidad. La aplicación enumera hasta tres ejemplos y `audit.jsonl` registra cada entrada omitida. Durante una ejecución, la ventana ignora los archivos y carpetas que se suelten en ella y muestra un aviso. Si el proceso de trabajo se detiene de forma inesperada, la aplicación marca la ejecución como fallida. Su carpeta está incompleta.

## Flujo de trabajo

```mermaid
flowchart TD
    A["1 · Evidencia<br/>Agregar archivos… / Agregar carpeta… / arrastrar y soltar / escribir una ruta"] --> B
    B["2 · Algoritmos de hash<br/>marque 1 o 2 (una tercera casilla queda desactivada)"] --> C
    C["3 · Informes<br/>idioma · carpeta de salida · perito · ID del caso"] --> D
    D["Iniciar revisión"] --> E{"En curso"}
    E -->|barra de progreso, transcurrido, restante| E
    E -->|Cancelar| F["Informes parciales + run_cancelled en el log"]
    E -->|terminado| G["Abrir informe · Abrir carpeta de logs"]
```

## La ventana

| Zona | Qué hace |
| --- | --- |
| **1. Evidencia** | *Agregar archivos…* y *Agregar carpeta…* abren los selectores de Windows. También puede arrastrar archivos o carpetas a la ventana (o al icono de `rv-rsmf-gui.exe` antes de que arranque), o pegar una ruta y pulsar Enter. *Incluir subcarpetas* está activada por defecto. Quite una entrada con **x**. |
| **2. Algoritmos de hash** | Marque uno o dos. Con dos marcados, los demás se desactivan; no se puede desmarcar el último. |
| **3. Informes** | Idioma (English, Español, Français o los tres; el de la interfaz hasta que elija otro), carpeta de salida (nunca dentro de una carpeta de evidencia), nombre del perito (por defecto su usuario de Windows), ID del caso opcional. |
| **Exportación de chat** (en la sección 1) | Cómo se leen las exportaciones, como en `rv-rsmf preview` y `convert`: *Origen* (detectado o forzado), *Zona horaria del dispositivo* (obligatoria para WhatsApp y CSV), *Orden de las fechas* (obligatorio cuando todas las fechas pueden leerse de las dos maneras), *Custodio*, *Perfil CSV* y *Archivo de correspondencia CSV* (se muestran para entradas CSV) y *Nombre de la plataforma*. **Vista previa** lee las exportaciones con estos ajustes sin escribir nada; un ajuste que la vista previa señala como necesario aparece enmarcado en ámbar y marcado como *obligatorio*. |
| **4. Confianza** | *Formato de custodia* (Colombia / Francia), *Sello de tiempo confiable*: *Solicitarlo (envía solo un hash al servidor de abajo)*, activado por defecto; *Dirección de la TSA* se puede editar y *Certificado de firma (.p12/.pfx)* con *Examinar…* para elegir su `.p12`/`.pfx`, y su contraseña (solo en memoria, nunca registrada), para que se firme cada PDF. |
| **Idioma de la interfaz** | Selector arriba a la derecha: English, Español, Français. Cambia todas las etiquetas de inmediato; es independiente del idioma de los informes. |
| **Iniciar revisión / Cancelar** | Iniciar se habilita en cuanto se agrega evidencia. Durante una ejecución los ajustes quedan bloqueados y el botón pasa a ser *Cancelar*. Cerrar la ventana durante una ejecución también la cancela: la ventana sigue abierta hasta completar los informes parciales y el registro de auditoría (una solicitud de sello de tiempo pendiente puede tardar hasta 15 segundos, y un archivo en un almacenamiento que no responde, más). Si la propia ejecución falla o no se puede completar el registro del caso, se muestra el error y hay que cerrar la ventana otra vez. Si la cancelación interrumpe el registro con rv-hashinv, la ejecución de rv-hashinv queda sin finalizar (sin `run_finished` en su registro de auditoría) y rv-rsmf muestra el error antes de iniciar su propio registro de auditoría. |
| **Progreso** | Barra por bytes procesados, `archivos hechos / total`, tiempo transcurrido (siempre en movimiento) y tiempo restante estimado. Debajo se muestra el archivo que se está leyendo. |
| **Resultado** | Conteos por severidad, cada hallazgo de severidad alta o media con su archivo, el estado del sello de tiempo y la carpeta de logs. Los errores y los hallazgos altos o medios del ingreso con RV HashInv aparecen encima, también si la propia ejecución falla: abra el informe de hashes. **Abrir informe** (página de estadísticas en su idioma) y **Abrir carpeta de logs**. |

## Carpeta del caso

Complete **Carpeta del caso** en la sección 1 para trabajar dentro de una carpeta de caso compartida (vea
[case-folder.md](case-folder.md)). Para una carpeta nueva, complete también **ID del caso** (y la jurisdicción del
formato de custodia): se escriben una sola vez en `case.json`. Mientras haya una carpeta del caso, la **Carpeta de
salida** muestra `<case>/runs/rv-rsmf/<RUN-ID>` y no se puede editar, y puede iniciar sin agregar evidencia (se
examina cada elemento registrado). Tras la ejecución, el panel de resultados lista el **ID de evidencia** de cada
elemento (E0001…) y su estado (registrado, verificado, discrepancia, no está en el registro). El cambio se audita
como `ui_case_dir_changed`.

RV Hub abre la aplicación con la carpeta del caso ya completada: `rv-rsmf-gui.exe --case-dir <CASE> [FILES...]` (o
`--case-dir=<CASE>`). El log de auditoría empieza entonces con `ui_case_dir_from_launcher` (la ruta y `at_utc`); un
`--case-dir` sin carpeta se ignora, se indica en la ventana y se registra como `ui_launch_argument_ignored`.

## Lo que registra la GUI

Sus elecciones forman parte del registro de la evidencia. Antes de que empiece la ejecución, la GUI las escribe en el
log de auditoría:

| Acción | Registrada como |
| --- | --- |
| Agregar / quitar evidencia | `ui_input_added`, `ui_input_removed` |
| Cambiar la selección de hash | `ui_hash_selection_changed` |
| Cambiar el idioma / las subcarpetas | `ui_language_changed`, `ui_recursive_changed` |
| Abierta por RV Hub con `--case-dir` | `ui_case_dir_from_launcher`, `ui_case_dir_changed` (o `ui_launch_argument_ignored`) |
| Pulsar Iniciar | `ui_start_clicked` (ajustes finales) |
| Pulsar Cancelar | `item_cancelled` si se interrumpe un archivo, `run_cancelled` si se interrumpe el cálculo de hashes o la conversión y después `run_finished` si se completan los informes y el registro |
| Cerrar la ventana durante una ejecución | `item_cancelled` si se interrumpe un archivo, `run_cancelled` si se interrumpe el cálculo de hashes o la conversión y después `run_finished` si se completan los informes y el registro |

Los errores durante la ejecución aparecen en **Advertencias** y en el log como `item_error`.
Los mensajes de validación mostrados *antes* de una ejecución (p. ej. "Add at least one file or folder") no se
registran, porque todavía no existe ninguna ejecución y, por tanto, ningún log.

## Mismos resultados que la línea de comandos

La GUI llama al mismo motor que `rv-rsmf convert`. Una ejecución en la GUI con la misma evidencia, los mismos
algoritmos y el mismo idioma da hashes y hallazgos idénticos; `environment.json` registra `"frontend": "gui"` y los
ajustes usados.
