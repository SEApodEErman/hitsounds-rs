# Texto de interfaz de hitsounds-rs: español (D-150, D-151).
# Cada archivo de idioma tiene exactamente las mismas claves y argumentos que en.ftl;
# las pruebas en src/i18n.rs lo verifican. Se conservan los términos canónicos de osu!
# como hitnormal y .osu (D-153).
#
# Glosario de español neutro para hitsounding en osu!:
# - Base layer = Capa base (pestaña corta: Base)
# - Difficulty layer = Capa de dificultad (pestaña corta: Dificultad)
# - Channel / Channel rack = Canal / Rack de canales
# - Step pad / step = Pad de paso / paso
# - Sample / Sample set = Sample / Sample set (Normal / Soft / Drum)
# - Hitsound / Hit = Hitsound / Golpe
# - Hit volume = Volumen de golpes
# - Drum stem = Stem de batería (botón corto: Stem)
# - Keysounds / Keysound kit = Keysounds / Kit de keysounds
# - Piano roll = Piano roll (botón corto: Piano)
# - Browser = Explorador
# - Mixer = Mezclador
# - Bookmark = Marcador
# - Kiai = Kiai
# - Greenline / Redline = Línea verde / Línea roja
# - Fallback / Fallback channel = Alternativa / Canal alternativo
# - Orphaned = Huérfano
# - Override = Anulación
# - Playhead = Cabezal
# - Snap / Beat snap divisor = Snap / Divisor de snap
# - Mapset = Mapset

## Selector de idioma, fijado sobre las pestañas de Ajustes de la app (D-150)

language-label = Idioma
language-hint = El idioma de la interfaz. Cada idioma aparece con su propio nombre, para que siempre encuentres el tuyo.
# $language es el nombre nativo del idioma que usa Windows, como 日本語.
language-system-default = Predeterminado del sistema ({ $language })

## Barra de título: botones de ventana y menús Archivo, Edición, Ver, Herramientas y Ayuda (D-61)

# Botones de ventana: cerrar, restaurar, maximizar y minimizar.
menu-close = Cerrar
menu-restore = Restaurar
menu-maximize = Maximizar
menu-minimize = Minimizar
menu-file = Archivo
menu-new-project-from-mapset = Nuevo proyecto desde mapset…
menu-new-project-from-a-hitsounded = Nuevo proyecto desde dificultad con hitsounds…
menu-new-pattern = Nuevo patrón…
menu-open-project = Abrir proyecto…
menu-open-recent = Abrir reciente
menu-the-project-file-could-not = No se encontró el archivo del proyecto
menu-save-project = Guardar proyecto
menu-close-project = Cerrar proyecto
menu-back-to-the-editor = Volver al editor
menu-export = Exportar…
menu-import-midi = Importar MIDI…
menu-import-hitsounds-from-a-difficulty = Importar hitsounds de una dificultad…
menu-reload-midi = Recargar MIDI
menu-linked-midi = MIDI vinculado
menu-reload = Recargar
menu-edit-link-settings = Editar ajustes del vínculo…
menu-edit-volume-curve = Editar la curva de volumen del canal seleccionado
menu-unlink = Desvincular
menu-project-settings = Ajustes del proyecto…
menu-change-mapset = Cambiar mapset…
menu-app-settings = Ajustes de la app…
menu-exit = Salir
menu-edit = Edición
menu-undo = Deshacer
menu-redo = Rehacer
menu-select-all-hits = Seleccionar todos los golpes
menu-deselect = Deseleccionar
menu-delete-selected-hits = Eliminar golpes seleccionados
menu-cut-selected-hits = Cortar golpes seleccionados
menu-copy-selected-hits = Copiar golpes seleccionados
menu-paste-at-the-playhead = Pegar en el cabezal
menu-place-hit-at-the-playhead = Colocar golpe en el cabezal
menu-group-selected-notes-into-moments = Agrupar notas seleccionadas en momentos
menu-add-channel = Añadir canal
menu-rename-selected-channel = Renombrar canal seleccionado
menu-view = Ver
menu-zoom-in = Acercar
menu-zoom-out = Alejar
# Columna de atajo para Acercar y Alejar: rueda del ratón con Alt pulsado.
menu-zoom-in-gesture = { $alt }+Rueda arriba
menu-zoom-out-gesture = { $alt }+Rueda abajo
menu-fit-the-whole-song = Ajustar toda la canción
menu-follow-the-playhead = Seguir el cabezal
menu-keep-the-playhead-in-place = Mantener el cabezal fijo
menu-show-the-waveform = Mostrar forma de onda
menu-show-clips-strip = Mostrar la franja de Clips
# La capa base o una dificultad, tal como la muestra el editor.
menu-layer = Capa
menu-base-all-difficulties = Base (todas las dificultades)
menu-interface-scale = Escala de interfaz
menu-larger = Más grande
menu-smaller = Más pequeña
menu-command-palette = Paleta de comandos…
menu-tools = Herramientas
# Submenú del divisor de snap (1/1, 1/2, 1/4 …).
menu-snap = Snap
menu-listen-to = Escuchar
# Escuchar la canción original.
menu-song = Canción
# Escuchar el stem de batería separado en lugar de la canción.
menu-drum-stem = Stem de batería
menu-no-stem-yet-separate-or = Sin stem aún: sepáralo o impórtalo en Herramientas
menu-mute-music = Silenciar música
menu-mute-all-channels = Silenciar todos los canales
menu-next-issue = Siguiente problema
menu-previous-issue = Problema anterior
menu-previous-bookmark = Marcador anterior
menu-next-bookmark = Siguiente marcador
menu-go-to-the-start = Ir al inicio
menu-refresh-from-the-mapset = Actualizar desde el mapset
menu-cancel-drum-separation = Cancelar separación de batería
menu-separate-drum-stem-from-the = Separar stem de batería de la canción
menu-import-drum-stem = Importar stem de batería…
menu-help = Ayuda
menu-gestures-and-shortcuts = Gestos y atajos
menu-about-hitsounds-rs = Acerca de hitsounds-rs
# Dos espacios antes del contador, como insignia de menú.
menu-warnings = Avisos  { $count }
menu-make-pattern = Crear patrón con la selección
menu-collapse-all-groups = Contraer todos los grupos
menu-expand-all-groups = Expandir todos los grupos
menu-reset-all-row-heights = Restablecer la altura de todas las filas

## Barra de estado (D-57)

status-unsaved-changes = Cambios sin guardar
# El proyecto no tiene cambios sin guardar.
status-saved = Guardado
status-no-project-open = Ningún proyecto abierto
status-show-the-warnings = Mostrar los avisos
status-warnings =
    { $count ->
        [one] { $count } aviso
       *[other] { $count } avisos
    }
# $divisor es el divisor de snap, como 4 en 1/4.
status-snap = Snap 1/{ $divisor }
# $count golpes seleccionados.
status-selected = { $count } sel.

## Pantalla de inicio: cabecera, Primeros pasos (D-161) y Proyectos recientes

# Lema de la app bajo su nombre.
home-a-hitsound-workspace-for-osu = Un espacio de hitsounding para osu!stable
home-new-project-from-mapset = Nuevo proyecto desde mapset
home-set-skin-folder = Elegir carpeta de skin
home-open-project = Abrir proyecto…
home-open-project-json = Abrir project.json
home-start-from-hitsounds = Partir de hitsounds…
home-start-a-project-from-a = Inicia un proyecto desde una dificultad ya con hitsounds (standard, catch o una dificultad de capas de mania): los samples mezclados se separan en un canal por sonido
# Etiquetas en el arte decorativo de la línea de tiempo en la pantalla de inicio.
home-base-layer = Capa base
home-difficulty-layer = Capa de dificultad
# Un paso de configuración completado.
home-ready = Listo
# Cabecera plegada de la tarjeta de configuración cuando se completan los pasos obligatorios.
home-setup-ready = Configuración · Lista
# Plegar o desplegar la tarjeta de configuración.
home-collapse = Plegar
home-configure = Configurar
home-get-set-up = Primeros pasos
home-choose-your-samples-then-open = Elige tus samples y luego abre o crea un proyecto
home-required = Obligatorio
home-skin-samples = Samples de skin
home-default-samples-configured = Samples predeterminados configurados
home-for-default-hitsounds-in-preview = Para los hitsounds predeterminados al escuchar y exportar
home-choose-folder = Elegir carpeta…
home-osu-songs-folder = Carpeta Songs de osu!
home-mapsets-can-be-picked-by = Los mapsets se pueden elegir por nombre
home-pick-mapsets-by-name-instead = Elige mapsets por nombre en vez de buscar carpetas
home-optional-extras = Extras opcionales
home-sample-library = Biblioteca de samples
home-library-folders-configured = Carpetas de biblioteca configuradas
home-optional-folders-for-your-own = Carpetas opcionales para tus propios samples
home-add-folder = Añadir carpeta…
home-drum-separation = Separación de batería
home-drums-model-configured = Modelo de batería configurado
home-the-model-script-made-a = El script generó un modelo
home-separate-drum-stems-in-the = Separa stems de batería desde la app
home-use-model = Usar modelo
home-make-model = Crear modelo…
# Keysounds: samples propios de la canción, como notas de melodía (D-96).
home-keysounds = Keysounds
home-kits-in-your-library-and = Kits en tu biblioteca y SoundFonts añadidos
home-keysound-kits-found-in-your = Kits de keysounds encontrados en tu biblioteca
home-soundfonts-added-for-instrument-channels = SoundFonts añadidos para canales de instrumento
home-kits-or-a-soundfont-for = Kits o un SoundFont para instrumentos y MIDI
home-add-soundfont = Añadir SoundFont…
home-recent-projects = Proyectos recientes
home-projects-you-open-will-appear = Los proyectos que abras aparecerán aquí.
home-pick-up-where-you-left = Retoma donde lo dejaste
home-open-a-project-json-to = Abre un archivo project.json para empezar.
home-open-a-saved-session = Abrir una sesión guardada
home-project-file-is-missing = Falta el archivo del proyecto
home-remove-from-recent-projects = Quitar de proyectos recientes
home-project-file-missing = Archivo de proyecto no encontrado
home-extras-set-up = { $done } de { $total } extras opcionales configurados

## Diálogos: títulos y botones comunes, Avisos y ¿Guardar cambios?

dialog-app-settings = Ajustes de la app
dialog-project-settings = Ajustes del proyecto
dialog-gestures-and-shortcuts = Gestos y atajos
dialog-about-hitsounds-rs = Acerca de hitsounds-rs
dialog-warnings = Avisos
dialog-save-your-changes = ¿Guardar los cambios?
dialog-command-palette = Paleta de comandos
dialog-choose-a-mapset = Elegir un mapset
dialog-close-dialog-esc = Cerrar diálogo (Esc)
dialog-settings-are-loading = Cargando los ajustes.
dialog-open-a-project-to-change = Abre un proyecto para cambiar sus ajustes.
# Sustituye al nombre del proyecto en dialog-save-before-leaving.
dialog-this-project = este proyecto
dialog-save-and-continue = Guardar y continuar
dialog-discard-changes = Descartar cambios
dialog-cancel = Cancelar
dialog-add-whole-drive = ¿Añadir una unidad entera?
dialog-add-home-folder = ¿Añadir toda tu carpeta personal?
dialog-whole-drive-scan = Al escanearla se listan todos los archivos de audio de la unidad, incluidos los sonidos del sistema, y puede tardar minutos. Puedes detener el escaneo desde su fila en el Explorador.
dialog-home-folder-scan = Al escanearla se listan todos los archivos de audio de tu carpeta personal y puede tardar minutos. Puedes detener el escaneo desde su fila en el Explorador.
dialog-add-anyway = Añadir igualmente
# $project es el nombre del proyecto, o dialog-this-project.
dialog-save-before-leaving = ¿Guardar los cambios en { $project } antes de salir?
# Botón X del selector de mapsets.
dialog-close-esc = Cerrar (Esc)

## Ajustes del proyecto: mapset, stem de batería (D-70), alternativa, adiciones sueltas, sonidos de slider

project-these-settings-are-saved-in = Estos ajustes se guardan solo en este proyecto.
project-project-file = Archivo del proyecto
project-mapset = Mapset
project-the-osu-beatmap-folder-hitsounds = La carpeta del beatmap de osu!. hitsounds-rs la recarga cuando una dificultad cambia en disco.
project-change-mapset = Cambiar mapset…
project-point-this-project-at-another = Apunta este proyecto a otra carpeta, como el mapset real tras trabajar con una copia. Los canales y golpes se conservan; deshacer vuelve atrás.
project-refresh-now = Actualizar ahora
project-drum-stem = Stem de batería
# Sin canal alternativo.
project-none = Ninguno
project-plays-on-every-object-that = Suena en cada objeto donde no cae ningún golpe. Cada dificultad puede elegir el suyo en el panel Dificultad.
project-slider-sounds = Sonidos de slider
project-applies-wherever-a-slider-plays = Se aplica donde un slider suena en un índice personalizado (los sliders en índice 0 conservan el sonido de la skin). Los ticks personalizados en Revisión de dificultad › Ticks de slider anulan esto.
project-slider-slide = Slider slide
project-slider-whistle = Slider whistle
project-slider-tick = Slider tick
project-per-sample-set-normal-soft = Por sample set (Normal / Soft / Drum)
# Nombres de sample sets de osu!; se mantienen reconocibles (D-153).
project-normal = Normal
project-soft = Soft
project-drum = Drum
project-same-as-all = Igual que todos
project-skin-default = Predeterminado de skin
project-silent-blank = Silencio (en blanco)
project-custom-file = Archivo personalizado
project-play-sample = Reproducir sample
# Elegir un archivo de sample.
project-choose = Elegir…
project-reset-to-same-as-all = Restablecer a Igual que todos
project-clear-to-skin-default = Restablecer a Predeterminado de skin
project-separated-in-hitsounds-rs = Separado en hitsounds-rs
project-imported-file = Archivo importado
project-this-stem-no-longer-matches = Este stem ya no coincide con la canción. Sepáralo de nuevo.
project-this-stem-could-not-be = No se pudo leer este stem
project-no-drum-stem-yet = Sin stem de batería aún
project-a-drum-only-track-with = Una pista solo de batería con la misma duración y desfase que la canción. Pulsa T en el editor para escucharla en vez de la canción. Separar ejecuta el modelo de batería HT-Demucs en este equipo, en aproximadamente la mitad de la duración de la canción; puedes seguir editando mientras tanto. Importar usa un stem creado fuera, por ejemplo en una web.
project-separating = Separando…
project-separate-again = Separar de nuevo
project-separate-from-song = Separar de la canción
project-onnx-runtime-onnxruntime-dll-is = { $os ->
    [windows] Falta ONNX Runtime (onnxruntime.dll) junto a hitsounds-rs. Reinstálalo para separar.
    [macos] Falta ONNX Runtime (libonnxruntime.dylib) en hitsounds-rs. Reinstálalo para separar.
   *[other] Falta ONNX Runtime (libonnxruntime.so) junto a hitsounds-rs. Reinstálalo para separar.
}
project-choose-the-drums-model-in = Elige primero el modelo de batería en Ajustes de la app
project-replace-with-file = Reemplazar con archivo…
project-import-file = Importar archivo…
# Quitar el stem de batería del proyecto.
project-remove = Quitar
project-separation-needs-the-drums-model = La separación necesita el modelo de batería.
project-set-it-up-in-app = Configúralo en Ajustes de la app
# $count sample sets anulan el valor predeterminado.
project-per-sample-set-overridden =
    { $count ->
        [one] Por sample set ({ $count } anulado)
       *[other] Por sample set ({ $count } anulados)
    }

## Ajustes de la app (D-161): Ajustes y rutas, Editor y audio, Atajos, Actualizaciones

settings-these-settings-apply-to-every = Estos ajustes se aplican a todos los proyectos en este equipo.
settings-setup-libraries = Ajustes y rutas
settings-skin-songs-and-projects-folders = Carpetas de skin, Songs y proyectos, carpetas de samples, SoundFonts y modelo de batería
settings-editor-audio = Editor y audio
settings-playback-hit-volume-lane-interface = Reproducción, carril de volumen de golpes, escala de interfaz y movimiento
# Pestañas de Ajustes de la app y sus descripciones.
settings-shortcuts = Atajos
settings-search-and-change-every-keyboard = Busca y cambia cualquier atajo de teclado
settings-updates = Actualizaciones
settings-check-for-and-install-updates = Buscar e instalar actualizaciones
settings-skin-sample-folder = Carpeta de samples de skin
settings-the-folder-with-osu-s = La carpeta con los hitsounds predeterminados de osu! (normal-hitnormal.wav y demás). Los canales sin sample propio suenan desde aquí, en el editor y al exportar.
settings-this-folder-is-not-available = Esta carpeta no está disponible
settings-change-folder = Cambiar carpeta…
settings-choose-folder = Elegir carpeta…
# Olvidar la carpeta o archivo elegido.
settings-clear = Borrar
settings-osu-songs-folder = Carpeta Songs de osu!
settings-new-project-and-change-mapset = Nuevo proyecto y Cambiar mapset listan los mapsets de esta carpeta por nombre, como la selección de canciones de osu!. La lista se guarda entre sesiones y se revisa cada vez que se abre.
settings-found-in-your-osu-install = Encontrada en tu instalación de osu!
settings-no-osu-install-was-found = { $os ->
    [macos] No se encontró la app de osu! en Aplicaciones
    [linux] osu! con Wine no se detecta solo: elige la carpeta Songs dentro de su prefijo de Wine
   *[other] No se encontró una instalación de osu! en la ruta habitual
}
settings-use-the-osu-install = { $os ->
    [linux] Borrar
   *[other] Usar instalación de osu!
}
settings-forget-this-folder-and-use = { $os ->
    [linux] Olvidar esta carpeta
   *[other] Olvidar esta carpeta y usar la carpeta Songs de tu instalación de osu!, si existe
}
settings-projects-folder = Carpeta de proyectos
settings-new-projects-are-created-here = Los nuevos proyectos se crean aquí, con el nombre de su mapset, sin preguntar. Sin una carpeta, hitsounds-rs pregunta dónde guardar cada uno. Los proyectos quedan fuera del mapset, ya que los archivos sin usar deben eliminarse antes de rankear.
settings-this-folder-is-not-available-2 = Esta carpeta no está disponible, así que los nuevos proyectos preguntarán dónde guardarse
settings-ask-each-time = Preguntar siempre
settings-sample-folders = Carpetas de samples
settings-folders-with-your-own-hitsound = Carpetas con tus propios samples de hitsounds. Aparecen en el Explorador.
settings-remove-this-folder-from-the = Quitar esta carpeta del Explorador
settings-add-folder = Añadir carpeta…
settings-soundfonts = SoundFonts
settings-soundfont-sf2-files-whose-presets = Archivos SoundFont (.sf2) cuyos presets pueden tocar los canales de instrumento. Las notas se renderizan en el proyecto una vez por tecla y duración.
settings-remove-this-soundfont-from-the = Quitar este SoundFont de la lista
settings-add-soundfont = Añadir SoundFont…
settings-drum-separation-model = Modelo de separación de batería
settings-the-ht-demucs-ft-drums = El modelo de batería HT-Demucs FT como archivo ONNX, usado por Separar de la canción en Ajustes del proyecto. hitsounds-rs no puede incluirlo porque la licencia de los pesos de Demucs no está clara, así que lo generas una vez en este equipo.
settings-this-file-is-not-available = Este archivo no está disponible
settings-onnx-runtime-onnxruntime-dll-is = { $os ->
    [windows] Falta ONNX Runtime (onnxruntime.dll) junto a hitsounds-rs, por lo que la separación no está disponible.
    [macos] Falta ONNX Runtime (libonnxruntime.dylib) en hitsounds-rs, por lo que la separación no está disponible.
   *[other] Falta ONNX Runtime (libonnxruntime.so) junto a hitsounds-rs, por lo que la separación no está disponible.
}
# make-drums-model.ps1 / make-drums-model.sh son nombres de archivo; se conservan tal cual.
settings-make-drums-model-ps1-made = { $os ->
    [windows] make-drums-model.ps1 creó un modelo:
   *[other] make-drums-model.sh creó un modelo:
}
settings-use-this-model = Usar este modelo
settings-hitsounds-rs-loads-the-file = hitsounds-rs carga el archivo una vez para comprobar que es el modelo de batería
settings-1-write-the-script-explorer = { $os ->
    [windows] 1. Crea el script. Se abrirá en el Explorador de archivos.
    [macos] 1. Crea el script. Se abrirá en Finder.
   *[other] 1. Crea el script. Se abrirá en tu gestor de archivos.
}
settings-make-the-model-script = Crear script del modelo…
settings-2-right-click-make-drums = { $os ->
    [windows] 2. Haz clic derecho en make-drums-model.ps1 y elige Ejecutar con PowerShell.
   *[other] 2. Abre la Terminal allí y ejecuta ./make-drums-model.sh.
}
settings-it-downloads-the-official-weights = Descarga los pesos oficiales (80 MB) y las herramientas de Python para convertirlos (aprox. 1 GB), y luego borra las herramientas. Tarda unos minutos.
settings-3-when-it-says-done = 3. Cuando indique Done, aparecerá aquí Usar este modelo.
settings-already-have-the-onnx-file = ¿Ya tienes el archivo .onnx? Elígelo directamente.
settings-change-model = Cambiar modelo…
settings-choose-model = Elegir modelo…
settings-slowed-playback = Reproducción lenta
settings-below-1-00-the-song = Por debajo de 1.00× la canción suena más lenta conservando su tono, para que las partes suaves y graves sigan oyéndose. Desactívalo para frenarla como una cinta: tono más grave, pero cada ataque se mantiene igual de nítido que a velocidad normal, lo que puede facilitar ajustar el tiempo.
settings-keep-the-songs-pitch-when = Conservar el tono de la canción al ralentizar
settings-sample-set-merges = Fusiones de sample sets
settings-when-channels-of-different-sample = Cuando canales de distintos sample sets tocan el mismo tipo de sonido a la vez, gana el sample set del canal superior y los demás se mezclan en él, como en Mapping Tools. El mapa suena como lo armaste, pero quien ignore los hitsounds del beatmap solo oirá el sonido de skin del set ganador. Actívalo para verlo en una dificultad: una marca ámbar en la fila del rack y bajo cada golpe fusionado, y un problema Sets fusionados en Revisión de dificultad.
settings-show-where-sample-sets-merge = Mostrar dónde se fusionan sample sets
settings-hit-volume-lane = Carril de volumen de golpes
settings-adding-a-volume-point-takes = Añadir un punto de volumen requiere { $ctrl }+clic, para evitar cambios accidentales en la curva. Actívalo para añadir puntos con un clic simple; { $undo } deshace los errores.
settings-add-volume-points-with-a = Añadir puntos de volumen con un clic simple
settings-overview-lock-help = Al hacer clic o arrastrar en la barra bajo los carriles, el cabezal de reproducción salta allí. Bloquea el cabezal para recorrer la canción con la barra: solo se mueve la vista y el cabezal se queda donde está.
settings-overview-lock-playhead = Bloquear el cabezal en la vista general de la canción
settings-interface-scale = Escala de interfaz
settings-makes-text-and-controls-larger = Agranda o reduce el texto y los controles sobre la escala de pantalla del sistema. Las teclas de interfaz más grande y más pequeña ({ $larger } y { $smaller } por defecto) recorren los tamaños.
settings-the-window-would-not-fit = La ventana no cabría en esta pantalla a este tamaño
# Encabezado de los ajustes de reducción de movimiento (animaciones).
settings-motion = Movimiento
settings-reduce-motion = Reducir movimiento
settings-follow-the-windows-setting = Seguir el ajuste del sistema
settings-following-the-windows-animation-setting = Siguiendo el ajuste de animaciones del sistema.
settings-keyboard-shortcuts = Atajos de teclado
settings-search-shortcuts = Buscar atajos
settings-clear-the-search = Borrar búsqueda
settings-click-change-and-press-the = Haz clic en Cambiar y pulsa la nueva tecla, con { $ctrl }, { $shift } o { $alt } si quieres. Si otra acción usa esa tecla, pasará a la nueva. Esc, { $copy }, { $cut } y { $paste } no se pueden cambiar.
settings-no-shortcut-matches-that-search = Ningún atajo coincide con esa búsqueda.
settings-reset-every-shortcut = Restablecer todos los atajos
settings-press-a-key-esc-cancels = Pulsa una tecla (Esc cancela)
settings-no-key = Sin tecla
# Entre dos teclas, como en "Ctrl+Z o Ctrl+Y".
settings-or = o
# Empezar a escuchar una nueva tecla para este atajo.
settings-change = Cambiar
settings-remove-the-key = Quitar tecla
settings-back-to-no-key-as = Volver a sin tecla, como al inicio
settings-hitsounds-rs-asks-github-releases = hitsounds-rs consulta GitHub Releases al iniciar por si hay una versión nueva, la descarga en segundo plano y la instala al cerrar la app. No se envía nada más.
settings-check-for-updates-when-hitsounds = Buscar actualizaciones al iniciar hitsounds-rs
settings-restart-to-update = Reiniciar para actualizar
settings-whats-new = Novedades
settings-check-now = Buscar ahora
settings-close-hitsounds-rs-asking-to = Cierra hitsounds-rs (preguntando antes si quieres guardar), instala la actualización y vuelve a abrirlo
settings-presets =
    { $count ->
        [one] { $count } preset
       *[other] { $count } presets
    }
# $key es una tecla como Ctrl+C; $reason es una de las frases keys-reserved-*.
settings-key-reserved = No se puede usar { $key }. { $reason }
# $action es el nombre de la acción del atajo.
settings-key-moved = { $key } se movió aquí desde { $action }, que ahora no tiene tecla.
# $keys lista las teclas predeterminadas, unidas con settings-or.
settings-back-to-default = Volver al valor predeterminado: { $keys }
settings-version = Versión { $version }

## Ayuda (F1): Cómo funciona (D-161)

# Pestañas de Ayuda (F1) y sus descripciones.
help-shortcuts-gestures = Atajos y gestos
help-every-key-and-mouse-gesture = Todas las teclas y gestos del ratón, con tus propios atajos
help-how-it-works = Cómo funciona
help-the-four-ideas-behind-a = Las cuatro ideas detrás de un proyecto de hitsounds
help-base-vs-difficulty-layers = Capa base vs. Capa de dificultad
# osu! tiene 3 sample sets × 4 sonidos = 12 ranuras.
help-3-4-osu-slots-priority = Ranuras 3×4 de osu! y prioridad
help-osu-has-twelve-sounds-three = osu! tiene doce sonidos: tres sample sets en filas (Normal, Soft, Drum) y cuatro sonidos en columnas (Normal, Whistle, Finish, Clap). Asigna columnas distintas a los sonidos que suenan juntos. Cuando dos canales comparten ranura, gana el canal superior en el rack; arrastra las filas para cambiar la prioridad.
help-three-volume-controls = Tres controles de volumen
help-channel-volume-sets-the-balance = El volumen del canal ajusta el equilibrio entre canales y se exporta. El carril de volumen de golpes moldea el volumen en el tiempo y se exporta como volumen de líneas verdes. Los niveles de escucha del Mezclador solo cambian lo que oyes al editar y nunca se exportan.
help-safe-export-backups = Exportación segura y copias
help-direct-export-backs-up-every = La exportación directa hace primero una copia de seguridad de cada .osu y sample que modifica, y puedes restaurarlos desde Exportar › Copias de seguridad. Las copias solo de hitsounds no tocan el mapset.
help-open-the-hitsounds-rs-wiki = Abrir la wiki de hitsounds-rs
help-layers-body = Arma tu arreglo una vez en Base y todas las dificultades partirán de ahí. Cambia a la pestaña de una dificultad para revisar sus problemas y hacer cambios solo para ese mapa.
# $next y $previous son nombres de teclas, como N y Shift+N.
help-layers-body-keys = Arma tu arreglo una vez en Base y todas las dificultades partirán de ahí. Cambia a la pestaña de una dificultad para revisar sus problemas ({ $next } / { $previous } los recorren) y hacer cambios solo para ese mapa.

## Ayuda (F1): Hoja de atajos y gestos (D-92)

# Cada fila: qué haces y cómo (un gesto o una tecla).
help-sheet-placing-hits = Colocar golpes
help-sheet-place-a-hit = Colocar un golpe
help-sheet-click-a-step = Clic en un paso
help-sheet-delete-a-hit = Eliminar un golpe
help-sheet-right-click-it = Clic derecho encima
help-sheet-move-hits = Mover golpes
help-sheet-drag-across-time-or-channels = Arrastrar en tiempo o canales
help-sheet-select-hits = Seleccionar golpes
help-sheet-drag-a-box = Arrastrar un recuadro
help-sheet-add-to-the-selection = Añadir a la selección
help-sheet-place-at-the-playhead = Colocar en el cabezal
help-sheet-place-pattern = Colocar un patrón
help-sheet-delete-the-selection = Eliminar la selección
help-sheet-select-all = Seleccionar todo
help-sheet-clear-the-selection = Limpiar la selección
help-sheet-copy-cut-the-selection = Copiar / cortar la selección
help-sheet-paste-at-the-playhead = Pegar en el cabezal
help-sheet-tools = Herramientas
help-sheet-select-box-select-only = Seleccionar: solo selección por recuadro
help-sheet-select-then-right-click = Seleccionarlos y hacer clic derecho en un hueco del carril
help-sheet-draw-place-and-move = Dibujar: colocar y mover
help-sheet-paint-drag-to-fill-every = Pintar: arrastrar para llenar cada paso de snap
help-sheet-delete-click-or-drag-over = Eliminar: clic o arrastrar sobre golpes
help-sheet-listening = Escucha
help-sheet-play-pause = Reproducir / pausar
help-sheet-go-to-the-start = Ir al inicio
help-sheet-step-one-snap = Retroceder / avanzar un ajuste (un pulso al reproducir)
help-sheet-previous-next-bookmark = Marcador anterior / siguiente
help-sheet-bookmark-keys-on-another-keyboard = Teclas de marcador en otra distribución de teclado
help-sheet-rebind-in-app-settings-shortcuts = Reasignar en Ajustes de la app › Atajos
help-sheet-song-or-drum-stem = Canción o stem de batería
# Saltar el cabezal a un instante.
help-sheet-seek = Saltar
help-sheet-click-the-ruler-or-waveform = Clic en la regla o forma de onda
help-sheet-step-by-snap-four-steps = Avanzar un snap / cuatro pasos
help-sheet-step-four-snaps = Retroceder / avanzar cuatro ajustes
help-sheet-wheel-shift-wheel = Rueda / { $shift }+rueda
# Gestos de ratón con tecla pulsada, mostrados como teclas.
help-sheet-ctrl-click = { $ctrl }+clic
help-sheet-alt-wheel = { $alt }+rueda
help-sheet-ctrl-wheel = { $ctrl }+rueda
help-sheet-zoom-at-the-pointer = Zoom en el puntero
help-sheet-change-the-snap-divisor = Cambiar el divisor de snap
help-sheet-channels = Canales
help-sheet-mute-solo = Silenciar / solo
help-sheet-click-right-click-the-light = Clic / clic derecho en la luz
help-sheet-volume = Volumen
help-sheet-volume-steps = Pasos de volumen
help-sheet-drag-the-knob = Arrastrar la perilla
help-sheet-nudge-a-mixer-level = Ajustar un nivel del mezclador
help-sheet-wheel-over-a-fader = Rueda / { $shift }+rueda sobre un fader
help-sheet-rename = Renombrar
help-sheet-double-click-the-name = Doble clic en el nombre
help-sheet-double-click-its-bottom-edge = Doble clic en su borde inferior
help-sheet-double-click-its-clip = Doble clic en uno de sus clips
help-sheet-change-priority = Cambiar prioridad
help-sheet-drag-the-row-handle = Arrastrar el tirador de la fila
help-sheet-channel-menu = Menú del canal
help-sheet-right-click-the-name = Clic derecho en el nombre
help-sheet-scroll-channels = Desplazar canales
help-sheet-wheel-over-the-rack = Rueda sobre el rack
help-sheet-hit-volume = Volumen de golpes
help-sheet-add-a-point = Añadir un punto
help-sheet-move-a-point = Mover un punto
help-sheet-move-clip = Mover / estirar un clip
help-sheet-drag-it = Arrastrarlo
help-sheet-drag-its-bottom-edge = Arrastrar su borde inferior en el rack
help-sheet-drag-it-onto-the-header = Arrastrarlo a la cabecera del grupo
help-sheet-drag-it-or-its-end = Arrastrarlo / arrastrar su final
help-sheet-switch-ramp-and-step = Alternar rampa y escalón
help-sheet-click-a-point = Clic en un punto
help-sheet-click-its-header = Clic en su cabecera
help-sheet-delete-a-point = Eliminar un punto
help-sheet-difficulties = Dificultades
help-sheet-next-previous-issue = Problema siguiente / anterior
help-sheet-add-a-hit-on-an = Añadir golpe en un objeto
help-sheet-right-click-the-objects-lane = Clic derecho en el carril Objetos
help-sheet-right-click-the-header = Clic derecho en la cabecera
help-sheet-right-click-the-clips-strip = Clic derecho en la franja de Clips
help-sheet-mute-or-replace-a-channel = Silenciar o reemplazar un canal
help-sheet-right-click-its-name = Clic derecho en su nombre
help-sheet-panels-and-files = Paneles y archivos
help-sheet-channel-settings = Ajustes del canal
help-sheet-channel-settings-volume-curve = Ajustes del canal › Curva de volumen
help-sheet-difficulty-review = Revisión de dificultad
help-sheet-browser = Explorador
help-sheet-mixer = Mezclador
help-sheet-piano-roll = Piano roll
help-sheet-show-or-hide-the-waveform = Mostrar u ocultar la forma de onda
help-sheet-export = Exportar
help-sheet-command-palette = Paleta de comandos
help-sheet-new-open-project = Nuevo / abrir proyecto
help-sheet-new-group = Poner un canal en un grupo nuevo
help-sheet-new-pattern = Nuevo patrón vacío
help-sheet-save-close-project = Guardar / cerrar proyecto
help-sheet-undo-redo = Deshacer / rehacer
help-sheet-app-settings = Ajustes de la app
help-sheet-interface-scale-larger-smaller = Escala de interfaz mayor / menor
help-sheet-interface-scale-100 = Escala de interfaz al 100 %
help-sheet-this-sheet = Esta hoja
help-sheet-no-key = Sin tecla
help-sheet-change-any-key-in-app = Cambia cualquier tecla en Ajustes de la app, en Atajos de teclado.
help-sheet-resize-a-row = Cambiar la altura de una fila
help-sheet-reset-a-row = Restablecer la altura de una fila
help-sheet-groups = Grupos
help-sheet-collapse-expand-group = Contraer o expandir un grupo
help-sheet-join-group = Mover un canal a un grupo
help-sheet-group-menu = Renombrar o desagrupar
help-sheet-patterns = Patrones
help-sheet-make-pattern = Crear un patrón con golpes
help-sheet-in-the-edit-menu = Menú Edición o paleta de comandos
help-sheet-edit-pattern = Editar un patrón
help-sheet-volume-curve = Curva de volumen de un canal

## Acerca de y su bis (D-56)

# Acerca de es un huevo de Pascua (D-56): una parodia seria de lanzamiento para una app de un solo usuario.
about-introducing-hitsounds-rs = Presentamos hitsounds-rs
about-engineered-for-an-audience-of = Diseñado para una audiencia de uno.
# Se muestra en el bis oculto; en mayúsculas a propósito.
about-standing-ovation-from-100-of = OVACIÓN DE PIE DEL 100 % DEL PÚBLICO
# Lema humorístico de Acerca de (D-56).
about-version = Versión { $version }  ·  Mercado de Uno

## Tarjeta de separación de batería (D-72) y botones de avisos emergentes

toast-cancelling-separation = Cancelando separación…
toast-separating-drums = Separando batería
toast-stop-the-separation-after-the = Detener la separación tras el segmento actual
toast-dismiss-message = Cerrar mensaje
toast-restart-now = Reiniciar ahora
toast-whats-new = Novedades
toast-later = Luego
# Un archivo MIDI vinculado cambió en disco.
toast-reload = Recargar
toast-apply-what-changed-in-the = Aplica lo que cambió en el archivo. Lo que editaste en la app queda igual
# Revisar los cambios del archivo MIDI antes de aplicarlos.
toast-review = Revisar
toast-open-the-import-tab-with = Abre la pestaña de importación con los ajustes del vínculo para ver los cambios como fantasmas
# Recuperar cambios sin guardar tras un cierre inesperado.
toast-restore = Restaurar
toast-open-the-project-with-the = Abre el proyecto con los cambios que tenía. Quedan sin guardar hasta que guardes
# Descartar los cambios recuperados.
toast-discard = Descartar
toast-throw-the-unsaved-changes-away = Descarta los cambios sin guardar. El proyecto conserva su último guardado
toast-separate-drum-stem = Separar stem de batería
toast-run-drum-separation-on-the = Ejecuta ahora la separación de batería en la canción (Ajustes del proyecto tiene el mismo botón)
toast-not-now = Ahora no

## Atajos de teclado (D-92): nombres de acciones en menús, paleta y Ajustes de la app

keys-action-play-pause = Reproducir / pausar
keys-action-go-to-start = Ir al inicio
keys-action-toggle-monitor = Alternar canción y stem de batería
keys-action-previous-bookmark = Marcador anterior
keys-action-next-bookmark = Siguiente marcador
keys-action-seek-back = Retroceder un ajuste
keys-action-seek-forward = Avanzar un ajuste
keys-action-seek-back-far = Retroceder cuatro ajustes
keys-action-seek-forward-far = Avanzar cuatro ajustes
keys-action-tool-select = Herramienta Seleccionar
keys-action-tool-draw = Herramienta Dibujar
keys-action-tool-paint = Herramienta Pintar
keys-action-tool-delete = Herramienta Eliminar
keys-action-place-hit = Colocar golpe en el cabezal
keys-action-select-all = Seleccionar todos los golpes
keys-action-delete-selection = Eliminar golpes seleccionados
keys-action-undo = Deshacer
keys-action-redo = Rehacer
keys-action-next-issue = Siguiente problema
keys-action-previous-issue = Problema anterior
keys-action-panel-channel = Ajustes del canal
keys-action-panel-review = Revisión de dificultad
keys-action-panel-browser = Explorador
keys-action-panel-mixer = Mezclador
keys-action-panel-piano = Piano roll
keys-action-group-notes = Agrupar notas seleccionadas en momentos
keys-action-note-up = Subir notas seleccionadas un semitono
keys-action-note-down = Bajar notas seleccionadas un semitono
keys-action-octave-up = Subir notas seleccionadas una octava
keys-action-octave-down = Bajar notas seleccionadas una octava
keys-action-toggle-waveform = Mostrar u ocultar la forma de onda
keys-action-new-project = Nuevo proyecto
keys-action-open-project = Abrir proyecto
keys-action-save = Guardar proyecto
keys-action-close-project = Cerrar proyecto
keys-action-export = Revisar y exportar
keys-action-palette = Paleta de comandos
keys-action-settings = Ajustes de la app
keys-action-help = Gestos y atajos
keys-action-scale-up = Interfaz más grande
keys-action-scale-down = Interfaz más pequeña
keys-action-scale-reset = Tamaño de interfaz predeterminado

# Grupos en Ajustes de la app › Atajos.
keys-group-playback = Reproducción
keys-group-tools = Herramientas
keys-group-editing = Edición
keys-group-piano-roll = Piano roll
keys-group-view = Ver
keys-group-app = App

# Motivos por los que una tecla no se puede asignar.
keys-reserved-clipboard = { $copy }, { $cut } y { $paste } siguen siendo copiar, cortar y pegar.
keys-reserved-escape = Esc siempre cancela y cierra.
keys-reserved-tab = Tab mueve el foco entre controles.
# Ctrl+Shift+Alt+H abre un huevo de Pascua oculto; mantenerlo discreto.
keys-reserved-encore = Esa ya está ocupada.
keys-reserved-macos = macOS reserva ese atajo.

## Paleta de comandos, Ctrl+K (D-59). Las búsquedas en inglés encuentran cualquier comando (D-153).

palette-search-hint = Escribe un comando
palette-no-match = Ningún comando coincide.
# $language es el nombre nativo de un idioma, como Español.
palette-language = Idioma: { $language }
# $scale es un porcentaje como 110%.
palette-scale-larger = Escala de interfaz: más grande ({ $scale })
palette-scale-smaller = Escala de interfaz: más pequeña ({ $scale })
palette-play = Reproducir
palette-pause = Pausar
palette-mute-channels = Silenciar todos los canales
palette-unmute-channels = Activar todos los canales
palette-mute-music = Silenciar música
palette-unmute-music = Activar música
# Cambia la reproducción a la pista de batería separada.
palette-listen-stem = Escuchar stem de batería
palette-listen-song = Escuchar canción
# $difficulty es el nombre de una dificultad del archivo .osu.
palette-edit-difficulty = Editar dificultad: { $difficulty }
# $channel es el nombre de canal elegido por el usuario.
palette-go-to-channel = Ir al canal: { $channel }
# $tool es el nombre de una herramienta del editor, como Dibujar.
palette-tool = Herramienta: { $tool }
# $panel es el nombre de un panel acoplado, como Mezclador.
palette-toggle-panel = Mostrar u ocultar: { $panel }
palette-zoom-in = Acercar
palette-zoom-out = Alejar
palette-fit = Ajustar toda la canción
palette-follow = Activar o desactivar seguir el cabezal
palette-keep-playhead = Activar o desactivar mantener el cabezal fijo
palette-select-all = Seleccionar todos los golpes
palette-copy = Copiar golpes seleccionados
palette-cut = Cortar golpes seleccionados
palette-paste = Pegar golpes en el cabezal
palette-separate = Separar stem de batería de la canción
palette-separate-again = Separar stem de batería de nuevo
# $name es el nombre de un archivo MIDI vinculado.
palette-midi-link-settings = Editar ajustes del vínculo MIDI: { $name }
palette-unlink-midi = Desvincular MIDI: { $name }
palette-app-settings = Ajustes de la app
palette-help = Gestos y atajos
palette-about = Acerca de hitsounds-rs
palette-scale-reset = Escala de interfaz: 100 %
palette-new-project = Nuevo proyecto desde mapset
palette-open-project = Abrir proyecto
palette-new-from-hitsounds = Nuevo proyecto desde dificultad con hitsounds
palette-new-pattern = Nuevo patrón
palette-choose-skin = Elegir carpeta de skin
palette-add-library = Añadir carpeta a la biblioteca de samples
palette-rescan-library = Volver a escanear las carpetas de la biblioteca de samples
palette-back-to-editor = Volver al editor
palette-save = Guardar proyecto
palette-go-to-start = Ir al inicio
palette-next-issue = Siguiente problema
palette-previous-issue = Problema anterior
palette-edit-base-layer = Editar la capa base
palette-edit-volume-curve = Editar la curva de volumen: { $channel }
palette-add-channel = Añadir canal
palette-next-bookmark = Siguiente marcador
palette-previous-bookmark = Marcador anterior
palette-export = Revisar y exportar
palette-undo = Deshacer
palette-redo = Rehacer
palette-group-notes = Agrupar notas seleccionadas en momentos
palette-toggle-waveform = Mostrar u ocultar la forma de onda
palette-project-settings = Ajustes del proyecto
palette-refresh = Actualizar desde el mapset
palette-change-mapset = Cambiar mapset
palette-cancel-separation = Cancelar separación de batería
palette-import-midi = Importar MIDI
palette-import-hitsounds = Importar hitsounds de una dificultad
palette-reload-midi = Recargar MIDI
palette-import-stem = Importar stem de batería
palette-remove-stem = Quitar stem de batería
palette-warnings = Mostrar avisos del proyecto
palette-close-project = Cerrar proyecto
palette-make-pattern = Crear patrón con la selección
palette-collapse-groups = Contraer todos los grupos
palette-expand-groups = Expandir todos los grupos
palette-reset-row-heights = Restablecer la altura de todas las filas
palette-show-clips-strip = Mostrar la franja de Clips
palette-hide-clips-strip = Ocultar la franja de Clips

## Selector de mapsets (D-87): Nuevo proyecto, Cambiar mapset y Buscar el mapset

mapsets-title-create = Nuevo proyecto
mapsets-title-change = Cambiar mapset
# Se muestra cuando la carpeta del mapset de un proyecto se ha movido.
mapsets-title-relocate = Buscar el mapset
mapsets-action-create = Crear proyecto
mapsets-action-change = Usar este mapset
mapsets-action-relocate = Abrir con este mapset
mapsets-action-disabled = Selecciona un mapset con una dificultad standard o catch
# $folder es la ruta de la carpeta de proyectos.
mapsets-subtitle-create = Elige el mapset para añadir hitsounds. El proyecto se guarda en { $folder }.
mapsets-subtitle-create-ask = Elige el mapset para añadir hitsounds. Luego elegirás dónde guardar el proyecto.
mapsets-subtitle-change = Los canales, golpes y anulaciones se conservan. Los ajustes de dificultad se mantienen por nombre de archivo.
# $project es el nombre del proyecto; $folder es la carpeta del mapset que usaba.
mapsets-subtitle-relocate = Falta la carpeta del mapset de { $project } ({ $folder }). Elige dónde está ahora; al guardar el proyecto se conservará la nueva carpeta.
# Botones de orden: más reciente primero, por artista, por título.
mapsets-sort-newest = Recientes
mapsets-sort-newest-hint = Modificados más recientemente primero
mapsets-sort-artist = Artista
mapsets-sort-artist-hint = Por artista y luego título
mapsets-sort-title = Título
mapsets-sort-title-hint = Por título y luego artista
mapsets-search-hint = Buscar artista, título, mapper, dificultad o ID de set
mapsets-empty-folder = No hay mapsets en esta carpeta. Elige la carpeta Songs en Ajustes de la app o busca el mapset manualmente.
# $query es lo que escribió el usuario.
mapsets-no-match = Ningún mapset coincide con «{ $query }».
# $count elige el plural; $shown es el mismo número con separadores de miles.
mapsets-count =
    { $count ->
        [one] { $shown } mapset
       *[other] { $shown } mapsets
    }
# $matching mapsets coinciden con la búsqueda, de un total de $shown. $matching y $shown
# tienen separadores de miles; usa $matching_count y $count (números) para los plurales.
mapsets-count-filtered =
    { $count ->
        [one] { $matching } de { $shown } mapset
       *[other] { $matching } de { $shown } mapsets
    }
mapsets-refresh = Actualizar
mapsets-refresh-hint = Volver a leer la carpeta Songs para detectar mapsets nuevos o modificados
mapsets-refresh-busy = Comprobando cambios en la carpeta Songs
mapsets-unreadable =
    { $count ->
        [one] { $count } carpeta ilegible omitida
       *[other] { $count } carpetas ilegibles omitidas
    }
# Delante de la ruta de la carpeta Songs desde donde se leen los mapsets.
mapsets-folder-label = Carpeta:
mapsets-browse = Buscar carpeta…
mapsets-browse-hint = Elegir la carpeta del mapset en un diálogo de archivos
# osu!catch, el modo de juego.
mapsets-tag-catch = Catch
mapsets-tag-mania = Solo Mania
mapsets-tag-taiko = Solo Taiko
mapsets-tag-unusable = Sin standard ni catch
mapsets-unusable-hint = hitsounds-rs funciona con dificultades standard y catch, y este mapset no tiene ninguna
# $creator es el nombre del mapper.
mapsets-mapped-by = mapeado por { $creator }
# Dificultades en otros modos de juego (taiko, mania) que no se pueden hitsoundear aquí.
mapsets-other-modes =
    { $count ->
        [one] +{ $count } otro modo
       *[other] +{ $count } otros modos
    }
mapsets-changed-today = cambiado hoy
mapsets-changed-yesterday = cambiado ayer
mapsets-changed-days =
    { $count ->
        [one] cambiado hace { $count } día
       *[other] cambiado hace { $count } días
    }
mapsets-changed-weeks =
    { $count ->
        [one] cambiado hace { $count } semana
       *[other] cambiado hace { $count } semanas
    }
mapsets-changed-months =
    { $count ->
        [one] cambiado hace { $count } mes
       *[other] cambiado hace { $count } meses
    }
mapsets-changed-years =
    { $count ->
        [one] cambiado hace { $count } año
       *[other] cambiado hace { $count } años
    }
mapsets-no-songs-title = Configura tu carpeta Songs de osu!
mapsets-no-songs-body = { $os ->
    [macos] hitsounds-rs lista los mapsets que contiene para que puedas elegir uno por nombre. No se encontró la app de osu! en Aplicaciones, así que elige la carpeta una vez; se guarda en Ajustes de la app. Para una carpeta dentro de osu!.app, pulsa Cmd+Mayús+G en el diálogo y escribe su ruta.
    [linux] hitsounds-rs lista los mapsets que contiene para que puedas elegir uno por nombre. osu! con Wine no se detecta solo, así que elige una vez la carpeta Songs dentro de su prefijo de Wine; se guarda en Ajustes de la app.
   *[other] hitsounds-rs lista los mapsets que contiene para que puedas elegir uno por nombre. No se encontró una instalación de osu! en la ruta habitual, así que elige la carpeta una vez; se guarda en Ajustes de la app.
}
mapsets-choose-songs = Elegir carpeta Songs…
mapsets-scan-checking = Comprobando cambios…
# $done y $total cuentan carpetas de mapsets.
mapsets-scan-checking-progress = Comprobando cambios… { $done } de { $total }
mapsets-scan-reading = Leyendo la carpeta Songs…
mapsets-scan-reading-progress = Leyendo la carpeta Songs… { $done } de { $total }
mapsets-scan-failed = No se pudo leer la carpeta Songs.

## Vista de exportación (D-52, D-94, D-149, D-160)

export-back = Volver al editor
export-title = Exportar hitsounds
export-error-title = La exportación requiere atención
export-refresh-preview = Actualizar vista previa
export-preparing = Preparando vista previa
export-preparing-detail = Comprobando las dificultades, los samples y las rutas de salida.
export-review = Revisión
export-difficulties =
    { $count ->
        [one] { $count } dificultad
       *[other] { $count } dificultades
    }
export-samples =
    { $count ->
        [one] { $count } sample
       *[other] { $count } samples
    }
# Etiqueta en la vista previa: la dificultad solo de círculos para Hitsound Copier de Mapping Tools.
export-base-tag = Dificultad base de hitsounds
export-blocked = Exportación bloqueada
export-warnings = Avisos ({ $count })
# "Edges" son momentos de golpe en la capa base.
export-empty-edges = Los bordes vacíos volverán a los hitsounds predeterminados. Se hace copia de seguridad de las dificultades modificadas.
export-choose-difficulty = Elige una dificultad en Qué exportar.
# Las líneas verdes son los puntos de tiempo heredados de osu!.
export-stats-base =
    { $edges ->
        [one] { $edges } círculo
       *[other] { $edges } círculos
    }, uno por momento de la capa base  ·  { $greenlines ->
        [one] { $greenlines } línea verde
       *[other] { $greenlines } líneas verdes
    }
# $before → $after líneas verdes; el plural sigue a $after.
export-stats-changed =
    { $objects ->
        [one] { $objects } objeto cambiado
       *[other] { $objects } objetos cambiados
    }  ·  { $after ->
        [one] { $before } → { $after } línea verde
       *[other] { $before } → { $after } líneas verdes
    }
export-stats-changed-removed =
    { $objects ->
        [one] { $objects } objeto cambiado
       *[other] { $objects } objetos cambiados
    }  ·  { $after ->
        [one] { $before } → { $after } línea verde
       *[other] { $before } → { $after } líneas verdes
    } ({ $removed ->
        [one] { $removed } redundante quitada
       *[other] { $removed } redundantes quitadas
    })
# Cómo encontró su sample cada golpe: emparejado, alternativa, silenciado, vacío o huérfano.
export-stats-matching = { $matched } emparejados  ·  { $fallback } alternativa  ·  { $muted } silenciados  ·  { $empty } vacíos  ·  { $orphaned } huérfanos
export-stats-sliders =
    { $ticks ->
        [one] { $ticks } tick personalizado
       *[other] { $ticks } ticks personalizados
    }  ·  { $bodies ->
        [one] { $bodies } anulación de cuerpo de slider
       *[other] { $bodies } anulaciones de cuerpo de slider
    }
export-hide-comparison = Ocultar comparación
export-compare = Comparar .osu
export-generated-samples = Samples generados ({ $count })
export-skin-samples = Esta exportación usa samples de la skin.
# $content describe las fuentes del sample; $bytes es su tamaño.
export-sample-size =
    { $bytes ->
        [one] { $content }  ·  { $bytes } byte
       *[other] { $content }  ·  { $bytes } bytes
    }
# $ms es una duración con un decimal, como 12.5.
export-issue-too-short = Demasiado corto ({ $ms } ms)
export-issue-late-peak = Impacto tardío ({ $ms } ms)
export-issue-silent-not-blank = El sample silencioso supera los 44 bytes
export-issue-too-small =
    { $bytes ->
        [one] Menos de 1 KB ({ $bytes } byte): osu! lo reproduce como silencio
       *[other] Menos de 1 KB ({ $bytes } bytes): osu! lo reproduce como silencio
    }
export-fix-trimmed = Recortados { $ms } ms de silencio inicial
export-fix-padded = Rellenado hasta { $ms } ms
export-stale-files = Quitar archivos generados anteriores ({ $count })
export-taken-over = Hacer copia de seguridad de samples existentes ({ $count })

### Opciones de exportación

export-where = Dónde escribir
export-mode-direct = En el mapset
export-mode-direct-help = Actualiza cada dificultad incluida directamente. Se hace copia de seguridad de cada archivo modificado antes.
export-mode-copies = Copias solo de hitsounds
export-mode-copies-help = Escribe archivos .osu y samples separados en la carpeta del proyecto. El mapset no se toca.
export-base-only = Solo hitsounds base
export-base-only-help-direct = Escribe en el mapset una dificultad base independiente solo con círculos para Hitsound Copier de Mapping Tools. Desmarca todas las dificultades debajo para escribir solo esta.
export-base-only-help-copies = Escribe en la carpeta de exportación una dificultad base independiente solo con círculos para Hitsound Copier de Mapping Tools. Desmarca todas las dificultades debajo para escribir solo esta.
export-what = Qué exportar
export-no-difficulties = Este proyecto aún no tiene dificultades.
export-file-missing = { $difficulty } (falta el archivo)
export-what-help = Las dificultades excluidas no se tocan y conservan sus hitsounds. El mismo interruptor está en las Reglas de cada dificultad.
export-advanced = Opciones avanzadas
export-sample-files = Archivos de sample
# Un sample hecho con una sola fuente.
export-format-single = Simple
# Un sample que combina varias fuentes.
export-format-mixed = Mezclado
export-format-help = Simple: un sample hecho con una sola fuente. Igual que el origen lo copia tal cual si es WAV u OGG a volumen completo. Mezclado: un sample que combina varias fuentes. Los samples silenciosos son siempre el WAV de 44 bytes.
export-ogg-help = Los archivos OGG se comprueban tras codificar: el audio decodificado debe conservar su duración y tiempo.
export-format-source = Igual que el origen
export-format-wav16 = WAV 16 bits
export-format-wav-float = WAV 32 bits flotante
export-format-ogg = OGG Vorbis
export-indices = Índices de sample
export-start-at = Empezar en
export-ticks-start-at = Ticks desde
export-indices-help = El primer índice de sample personalizado usado para golpes, y el primero usado para ticks de slider personalizados.
export-allow-growth = Permitir nuevos índices si hace falta
export-mixing = Mezcla
# Seguido de un tiempo en ms.
export-group-within = Agrupar en
export-group-help = Los golpes más cercanos que este margen se mezclan en un solo sample.
export-lone-difficulty-set = hitnormal de skin del set de la dificultad
export-lone-additions-set = hitnormal de skin del set de las adiciones
export-lone-skin-soft = soft-hitnormal de skin
export-lone-skin-normal = normal-hitnormal de skin
export-lone-skin-drum = drum-hitnormal de skin
export-lone-silent = Silencio
export-checks = Comprobaciones y limpieza
export-auto-fix = Corregir samples cortos y silencio inicial
export-slider-sounds = Sonidos de slider
export-slider-sounds-help = Sonidos predeterminados de slide, whistle y tick en índices personalizados.
export-remove-greenlines = Quitar líneas verdes que no cambian nada
export-remove-greenlines-hint = Incluye las del mapper. SV, kiai y cada sonido quedan igual.
export-take-over = Reemplazar samples existentes del mapset (con copia)
# Botón que abre Ajustes del proyecto.
export-configure = Configurar…
export-configure-hint = Abrir Ajustes del proyecto
export-slider-skin-defaults = Predeterminados de skin
export-slider-skin = skin
export-slider-silent = silencio
export-slider-custom = personalizado
export-slider-slide = Slide
export-slider-whistle = Whistle
export-slider-tick = Tick
# $sound es Slide, Whistle o Tick; $sample es skin, silencio o un nombre de archivo.
export-slider-part = { $sound }: { $sample }
# $sound es Slide, Whistle o Tick; $sample es skin, silencio o un nombre de archivo;
# "+por set" significa que algunos sample sets lo anulan.
export-slider-part-per-set = { $sound }: { $sample } (+por set)

## Resumen de una línea bajo la cabecera cerrada de Opciones avanzadas, unido con " · "

export-summary-defaults = Valores predeterminados
export-summary-start-index = índice inicial { $index }
export-summary-ticks-from = ticks desde { $index }
export-summary-no-new-indices = sin nuevos índices
export-summary-group-within = agrupar en { $ms } ms
export-summary-slider-sounds = sonidos de slider personalizados
export-summary-auto-fix-off = autocorrección desactivada
export-summary-keeps-greenlines = conserva líneas verdes redundantes
export-summary-replaces-samples = reemplaza samples del mapset

## Botón de escritura (§5.7)

export-write-direct =
    { $count ->
        [one] Respaldar y escribir { $count } dificultad
       *[other] Respaldar y escribir { $count } dificultades
    }
export-write-copies =
    { $count ->
        [one] Escribir { $count } copia solo de hitsounds
       *[other] Escribir { $count } copias solo de hitsounds
    }
export-write-base-only = Escribir dificultad base de hitsounds
export-write-direct-with-base =
    { $count ->
        [one] Respaldar y escribir { $count } dificultad y la dificultad base de hitsounds
       *[other] Respaldar y escribir { $count } dificultades y la dificultad base de hitsounds
    }
export-write-copies-with-base =
    { $count ->
        [one] Escribir { $count } copia solo de hitsounds y la dificultad base de hitsounds
       *[other] Escribir { $count } copias solo de hitsounds y la dificultad base de hitsounds
    }

## Líneas cambiadas y exportación completada

# $difficulty es el nombre de la dificultad.
export-changed-lines = Líneas cambiadas · { $difficulty }
export-no-changed-lines = La dificultad no tiene líneas cambiadas.
export-complete = Exportación completada
export-complete-counts =
    { $diffs ->
        [one] { $diffs } dificultad escrita
       *[other] { $diffs } dificultades escritas
    }  ·  { $samples ->
        [one] { $samples } sample escrito
       *[other] { $samples } samples escritos
    }  ·  { $removed ->
        [one] { $removed } archivo eliminado
       *[other] { $removed } archivos eliminados
    }
export-output-folder = Carpeta de salida
export-open-output = Abrir carpeta de salida
export-backup-folder = Carpeta de copias
export-restore-this = Restaurar esta copia…
# F5 recarga la lista de canciones en la selección de canciones de osu!stable.
export-reload-hint = Si osu!stable está abierto, pulsa F5 en la selección de canciones para recargar el mapset.

## Copias de seguridad (D-149)

export-backups = Copias de seguridad
export-backups-count = Copias de seguridad ({ $count })
export-backups-empty = Las exportaciones directas hacen copia de seguridad de cada archivo cambiado antes de escribir, para que puedas restaurarlos aquí.
export-older-backups = Copias anteriores ({ $count })
export-restore = Restaurar…
export-restore-hint = Restaurar estos archivos respaldados en el mapset
# $files resume el contenido de la copia: export-difficulties y/o export-samples
# unidos con " · ", como "3 dificultades · 2 samples".
export-restore-confirm = ¿Restaurar { $files } en el mapset y quitar archivos de exportaciones posteriores? Los archivos actuales se respaldan primero.
export-restore-backup = Restaurar copia
# Última línea de una lista de archivos, para los que no se muestran.
export-backup-more = … y { $count } más
export-time-unknown = Fecha desconocida
export-time-just-now = ahora mismo
# Antigüedad corta: hace 5 min, hace 3 h, hace 2 d.
export-time-minutes = hace { $count } min
export-time-hours = hace { $count } h
export-time-days = hace { $count } d

## Actualizaciones (D-84, D-128): estado en Ajustes de la app y diálogo al cerrar

update-status-idle = Aún no comprobado.
update-status-checking = Buscando actualizaciones…
# $version es un número de versión como 1.2.0.
update-status-up-to-date = hitsounds-rs { $version } es la última versión.
# $percent es un número entero de 0 a 100.
update-status-downloading = Descargando hitsounds-rs { $version }… { $percent } %
update-status-ready = hitsounds-rs { $version } está descargado y se instalará al cerrar la app.
update-status-available = Ya está disponible hitsounds-rs { $version }. Descárgala desde su página de versiones.
# $error es una de las frases update-error-* o update-unavailable-*.
update-status-failed = Falló la última comprobación. { $error }
update-unavailable-source = Las compilaciones desde código fuente no se actualizan solas.
update-unavailable-folder = hitsounds-rs no pudo encontrar su propia carpeta.
update-unavailable-read-only = hitsounds-rs no puede escribir en su carpeta; descarga versiones nuevas desde la página de lanzamientos.
update-unavailable-download-folder = No hay carpeta local de datos de la app disponible para descargas.
update-error-start = No se pudo iniciar la búsqueda de actualizaciones.
update-error-rate-limited = GitHub está limitando las solicitudes desde esta red. Inténtalo más tarde.
update-error-not-found = No se encontró la página de lanzamientos.
# $detail es el texto de error del sistema, sin traducir.
update-error-unreachable = No se pudo conectar con GitHub ({ $detail }).
# Un fallo que solo describe el sistema; $detail es su texto sin traducir.
update-error-other = { $detail }
update-error-not-github = El archivo de lanzamiento no está en GitHub Releases.
update-error-too-large = El archivo de lanzamiento es inesperadamente grande.
update-error-unlisted = La lista firmada de sumas de verificación del lanzamiento no incluye su archivo.
update-error-digest = La suma de verificación de GitHub no coincide con la firmada.
update-error-folder = No se pudo crear la carpeta de descarga: { $detail }
update-error-unsigned = El lanzamiento no está firmado, así que no se descargó.
update-error-signature = La firma del lanzamiento no coincide, así que no se descargó.
update-error-key = La clave de actualización no se puede leer.
update-error-download = Falló la descarga: { $detail }
update-error-checksum = El archivo descargado no coincidió con su suma de verificación y se descartó.
# Los errores siguientes van después de "no se pudo instalar:", así que empiezan en minúscula.
update-error-open = no se puede abrir la actualización descargada ({ $detail }).
update-error-changed = la actualización descargada cambió desde su comprobación y se descartó.
# $detail es el nombre del ejecutable, hitsounds-rs.exe.
update-error-archive-no-exe = el archivo comprimido no contiene { $detail }.
update-error-archive-unreadable = el archivo comprimido no se puede leer ({ $detail }).
update-error-archive-folders = el archivo comprimido contiene carpetas, lo cual nunca ocurre en la versión portable.
update-error-archive-name = el archivo comprimido contiene un archivo con un nombre inseguro.
update-error-archive-twice = el archivo comprimido contiene el mismo archivo dos veces.
update-error-archive-too-large = el archivo comprimido se descomprime a un tamaño mayor que cualquier lanzamiento.
update-error-not-put-back = algunos archivos no se pudieron restaurar: { $detail }. Quita ".old" del final de sus nombres en la carpeta de hitsounds-rs.
# Título del diálogo de Windows mostrado tras cerrar la ventana.
update-exit-title = Actualización de hitsounds-rs
update-exit-waiting = hitsounds-rs { $version } se instalará cuando se cierren todas las ventanas de hitsounds-rs.
update-exit-failed = No se pudo instalar hitsounds-rs { $version }: { $error }
update-exit-retry = hitsounds-rs lo intentará de nuevo la próxima vez que se cierre.
update-exit-not-started = hitsounds-rs { $version } está instalado, pero no se pudo iniciar: { $error }

## Diálogos de fallo e inicio (D-75). crash.log permanece en inglés.

crash-title = hitsounds-rs se cerró inesperadamente
crash-ending = hitsounds-rs encontró un error y debe cerrarse.
crash-ending-dev = hitsounds-rs encontró un error. Esta compilación de desarrollo sigue en ejecución, pero puede comportarse mal.
# $path es la ruta completa de crash.log.
crash-details = Los detalles están en { $path }. Incluye ese archivo si informas de este error.
# Pregunta Sí / No; Sí abre el Explorador de archivos en crash.log.
crash-show-in-explorer = ¿Mostrarlo en el Explorador de archivos?
crash-no-log = No se pudo escribir el registro de fallo.
startup-error-title = hitsounds-rs no pudo iniciarse

## Formato compartido de listas

# Une elementos de una lista, como nombres de canales o números de índice. Conservar las comillas:
# contienen el espacio final.
list-separator = {", "}

## Diálogo de avisos: avisos de proyecto, mapset y Ajustes de la app (D-48). $detail es un
## error del sistema operativo o decodificador y se mantiene tal cual.

notice-skipped-mode = Se omitió { $file } (solo se admiten standard y catch).
notice-diff-unreadable = No se pudo leer { $file }: { $detail }
# $difficulty y $reference son nombres de dificultades; las líneas rojas son puntos de tiempo no heredados.
notice-different-timing = { $difficulty } tiene un tiempo distinto. La capa base usa las líneas rojas de { $reference }.
notice-different-audio = { $difficulty } usa un archivo de audio distinto. La escucha usa la canción de { $reference }.
notice-audio-output = Sin sonido: { $detail }. Vuelve a abrir el proyecto para intentarlo de nuevo.
notice-no-audio-filename = La dificultad de referencia no tiene un AudioFilename legible. La vista previa de hitsounds puede sonar sola.
notice-song-failed = Canción: { $detail }
notice-stem-failed = Stem: { $detail }
notice-length-differs = La canción y el stem difieren en duración por { $ms } ms. Comprueba que el stem esté alineado.
notice-live-sync = Sincronización en vivo no disponible: { $detail }. Usa Actualizar desde el mapset para volver a escanear.
notice-stem-song-changed = La canción cambió desde que se separó el stem de batería. Sepáralo de nuevo en Ajustes del proyecto.
notice-stem-drifted = El stem de batería no tiene la misma duración que la canción: una versión anterior decodificó la canción con fotogramas faltantes, por lo que el stem se desincroniza. Sepáralo de nuevo en Ajustes del proyecto.
notice-missing-diff = Falta { $difficulty } o no se puede leer. Actualiza después de recuperarla, o quítala del proyecto en su panel de Dificultad o en la página de Exportar.
notice-unavailable-keys =
    { $count ->
        [one] { $channel }: { $count } nota necesita teclas que la carpeta del kit ya no tiene. Elige el kit de nuevo en el menú del canal.
       *[other] { $channel }: { $count } notas necesitan teclas que la carpeta del kit ya no tiene. Elige el kit de nuevo en el menú del canal.
    }
notice-untrusted-link = { $path } está en una ubicación de red que no elegiste en hitsounds-rs, así que no se abrió. Elígelo de nuevo para usarlo.
# $name es el nombre de un archivo MIDI vinculado.
notice-link-missing = Falta { $name }. Su vínculo se conserva; desvincula el archivo en el menú Archivo si ya no existe.
notice-link-failed = { $detail }. Se volverá a intentar cuando el archivo cambie.
notice-settings-reset = Los ajustes de la app eran ilegibles y se restablecieron: { $detail }
notice-settings-unreadable = No se pudieron leer los ajustes de la app: { $detail }
notice-schema-not-saved = Exportación correcta. Aún falta guardar el esquema de índices: { $detail }

## Revisión de exportación: problemas que bloquean y avisos que no (D-48).
## $file es un nombre de archivo y $time una posición en milisegundos.

notice-export-project-inside = la carpeta del proyecto debe estar fuera del mapset
notice-export-nothing-enabled = no hay ninguna dificultad habilitada para exportar
notice-export-mapset-unreadable = no se puede leer la carpeta del mapset { $dir }: { $detail }
notice-export-not-a-difficulty = { $file } no es una dificultad legible en el mapset
notice-export-not-utf8 = { $file }: no es UTF-8 válido
notice-export-no-header = { $file }: falta la cabecera de formato de archivo de osu!
notice-export-unsupported-mode = { $file }: solo se pueden exportar dificultades de osu!standard y osu!catch (D-04)
notice-export-needs-v14 = { $file }: las anulaciones de cuerpo de slider requieren el formato de beatmap v14
notice-export-file-failed = { $file }: { $detail }
notice-export-base-no-hits = la capa base no tiene golpes, así que no hay dificultad base de hitsounds que escribir
notice-export-base-foreign = { $file } ya existe en el mapset y no fue escrito por hitsounds-rs. Renómbralo o elimínalo para escribir la dificultad base de hitsounds
notice-export-no-base-template = el mapset no tiene ninguna dificultad legible en la que basar la dificultad de hitsounds
notice-export-read-back = { $file }: no se pudo volver a leer la dificultad escrita
notice-export-slider-interference = { $file }: los cambios de slider interfieren con el golpe en { $time } ms
notice-export-verification-failed = { $file }: falló la verificación en { $time } ms: el golpe escrito no resuelve a los sonidos esperados
notice-export-more-failures =
    { $count ->
        [one] { $file }: … y { $count } fallo de verificación más
       *[other] { $file }: … y { $count } fallos de verificación más
    }
notice-export-timing-conflict = { $file }: los cambios de tiempo vecinos entran en conflicto en { $time } ms
notice-export-tick-mismatch = { $file }: el tick personalizado en { $time } ms no resolvió a su sample asignado
# $reason es una traza técnica de lo que sonó en su lugar; permanece en inglés.
notice-export-body-mismatch = { $file }: el cuerpo de slider personalizado en { $time } ms no resolvió a su sample asignado ({ $reason })
notice-export-foreign-sample = { $file } ya existe en el mapset y no fue escrito por hitsounds-rs
notice-export-manifest-read = no se pudo leer { $path }: { $detail }
notice-export-manifest-invalid = el manifiesto de exportación { $path } es ilegible: { $detail }
notice-export-usage-unknown = No se pudo leer { $file } para determinar el uso de samples. Se conservan los índices existentes.
notice-export-bodies-need-direct = { $file }: los círculos solo de hitsounds llevan golpes de bordes y ticks. Los ajustes de cuerpo de slider solo aplican a la exportación directa.
notice-export-take-over = reemplazar los archivos de sample del mapset puede afectar a dificultades no habilitadas para exportar
# $indices lista los índices de sample personalizados ya en uso, como 1, 2, 5.
notice-export-foreign-hitsounds =
    { $count ->
        [one] el mapset tiene { $count } archivo de hitsound que hitsounds-rs no escribió; se evitan sus índices ({ $indices }). Los archivos que ninguna dificultad usa deben eliminarse antes de rankear, o activa «Reemplazar samples existentes del mapset»
       *[other] el mapset tiene { $count } archivos de hitsound que hitsounds-rs no escribió; se evitan sus índices ({ $indices }). Los archivos que ninguna dificultad usa deben eliminarse antes de rankear, o activa «Reemplazar samples existentes del mapset»
    }
# RC son los Ranking Criteria de osu!.
notice-export-late-peaks =
    { $count ->
        [one] { $count } archivo de sample alcanza su impacto después de 5 ms (RC): { $files }
       *[other] { $count } archivos de sample alcanzan su impacto después de 5 ms (RC): { $files }
    }
notice-export-silent-keys =
    { $count ->
        [one] { $channel }: { $count } nota en teclas sin sample en su kit no producirá sonido
       *[other] { $channel }: { $count } notas en teclas sin sample en su kit no producirán sonido
    }
notice-export-silent-no-kit =
    { $count ->
        [one] { $channel }: { $count } nota sin kit ni SoundFont elegido no producirá sonido
       *[other] { $channel }: { $count } notas sin kit ni SoundFont elegido no producirán sonido
    }

## Composición de un archivo de sample renderizado, en la lista de samples de revisión

# Parte silenciosa de un archivo de sample.
notice-source-silence = silencio
# $file es un nombre de sample predeterminado de la skin de osu!, como soft-hitnormal.
notice-source-skin = skin { $file }
# Una fuente mezclada a volumen reducido, como "kick.wav 50%".
notice-source-gain = { $source } { $gain }%
notice-source-copied = { $content } (archivo original copiado tal cual)
notice-pattern-needs-hits = Primero selecciona golpes de canales de sample en la capa Base
notice-pattern-needs-base = Los patrones están en la capa Base. Cambia primero a Base

## Espacio del editor: paneles acoplados (D-61) y herramientas de puntero (D-62, D-86)

panel-browser = Explorador
panel-channel = Ajustes del canal
panel-review = Revisión de dificultad
panel-mixer = Mezclador
panel-piano = Piano roll
# Nombres cortos de paneles en los botones de la barra de herramientas.
panel-short-browser = Explorador
panel-short-channel = Canal
panel-short-review = Revisión
panel-short-mixer = Mezclador
panel-short-piano = Piano
panel-summary-browser = Explorador: busca y escucha samples, luego arrástralos a los canales
panel-summary-channel = Ajustes del canal: sample, hitsound de osu!, volumen y color
panel-summary-review = Revisión de dificultad: problemas, reglas y cambios de una dificultad
panel-summary-mixer = Mezclador: un deslizador de volumen para cada canal
panel-summary-piano = Piano roll: dibuja y edita las notas de un canal de instrumento
# Herramientas de puntero de la línea de tiempo.
tool-select = Seleccionar
tool-draw = Dibujar
tool-paint = Pintar
tool-delete = Eliminar
tool-summary-select = Seleccionar: arrastra un recuadro sobre golpes para moverlos, copiarlos o eliminarlos
tool-summary-draw = Dibujar: haz clic para colocar un golpe, arrastra un golpe para moverlo
tool-summary-paint = Pintar: arrastra para colocar un golpe en cada paso de snap
tool-summary-delete = Eliminar: haz clic o arrastra sobre golpes para eliminarlos
# Tipos de bordes de objetos de golpe de osu! en los que puede sonar un golpe.
edge-circle = Círculo
edge-slider-head = Inicio de slider
edge-slider-repeat = Repetición de slider
edge-slider-end = Final de slider
edge-spinner-end = Final de spinner

## Nombres de gestos en la barra de sugerencias. Cada uno empareja un gesto con su acción.

key-click = Clic
key-double-click = Doble clic
key-right-click = Clic derecho
key-drag = Arrastrar
key-wheel = Rueda
key-alt-wheel = { $alt }+Rueda
key-ctrl-wheel = { $ctrl }+Rueda
key-ctrl-click = { $ctrl }+Clic
key-shift-drag = { $shift }+Arrastrar
key-alt-click = { $alt }+Clic
key-paste = { $paste }
key-find = { $find }
key-click-or-drag = Clic o arrastrar
key-drag-across = Arrastrar sobre
key-release = Soltar
key-drop-sample = Soltar sample
# La herramienta Eliminar, usada como gesto.
key-delete-tool = Herramienta Eliminar

## Barra de herramientas del editor, transporte, código de tiempo (D-159) y barra de capas (D-50)

editor-paste-needs-folder = Añade primero una carpeta de samples y luego pega archivos en ella
editor-paste-pick-folder = Haz clic primero en una carpeta del Explorador y luego pega
editor-rescan = Rebuscar en carpetas de samples
editor-add-folder = Añadir carpeta de samples
editor-drop-where = Suelta samples en un canal de sample, en Añadir canal, en un cuerpo de slider o en una carpeta del Explorador
editor-speed = Velocidad
editor-speed-hint = Velocidad de reproducción. Ralentiza para colocar golpes de oído
editor-snap = Snap
editor-snap-hint = Divisor de snap: en cuántos pasos se divide cada tiempo
editor-undo = Deshacer
editor-redo = Rehacer
editor-export = Exportar
editor-export-hint = Revisa qué se escribirá en el mapset y exporta
editor-hide-panel = Ocultar este panel
editor-play = Reproducir
editor-pause = Pausar
editor-stop = Detener
editor-stop-hint = Detener y volver al inicio
editor-jump = Ir a un tiempo
editor-timecode-hint = Posición de la canción en minutos:segundos y compás:tiempo
editor-timecode-wheel = Avanzar por snap en la línea de tiempo
editor-timecode-click = Ir a marca de tiempo
# Ejemplos de entrada para el cuadro de tiempo; conservar los números y el prefijo b (compás).
editor-jump-placeholder = 01:23.456 o b34:2
editor-jump-invalid = Eso no es un tiempo válido. Prueba 01:23.456, 00:11:272, 11272 o b34:2
# Antes de las pestañas de capa: a qué capa van las ediciones.
editor-editing = Editando
editor-next-issue = Ir al siguiente problema
editor-previous-issue = Ir al problema anterior
editor-to-review = { $count } por revisar
editor-nothing-to-review = Nada por revisar
editor-changes-apply-to = Los cambios aquí solo se aplican a { $difficulty }
editor-base-plays-everywhere = Los golpes en la capa base suenan en todas las dificultades
# Pestaña de la capa base: golpes compartidos por todas las dificultades.
editor-base = Base
editor-base-hint = Capa base: los hitsounds compartidos por todas las dificultades
editor-diff-missing = { $difficulty }: Falta su archivo .osu en la carpeta del mapset
editor-diff-left-out = { $difficulty }: Excluida de la exportación
editor-diff-nothing-left = { $difficulty }: Nada pendiente por revisar
editor-diff-still-to-review = { $difficulty }: Objetos o golpes pendientes por revisar
editor-diff-not-checked = { $difficulty }: Sin comprobar aún
editor-diff-click = Revisar y editar solo esta dificultad

## Selector de presets de SoundFont (D-100): para qué es el preset elegido

presets-for-channel = para { $channel }
presets-for-this-channel = para este canal
presets-for-new-channel = para un nuevo canal de instrumento
presets-for-midi-track = para esta pista MIDI

## Línea de tiempo (D-61): acciones en la barra de sugerencias. Siguen a un gesto como Clic o Arrastrar.

canvas-do-add-point = Añadir punto
canvas-do-add-sound = Añadir golpe o sonido de slider
canvas-do-add-to-selection = Añadir a selección
canvas-do-body-sound = Sonido de cuerpo de slider
canvas-do-change-snap = Cambiar snap
canvas-do-choose-slide-or-whistle = Elegir Slide o Whistle
canvas-do-delete = Eliminar
canvas-do-delete-hits = Eliminar golpes
canvas-do-delete-moments = Eliminar momentos
canvas-do-delete-point = Eliminar punto
canvas-do-move = Mover
canvas-do-move-point = Mover punto
canvas-do-move-view = Mover la vista
canvas-do-multi-select = Selección múltiple
canvas-do-open-piano = Abrir piano roll
canvas-do-paint = Pintar golpes en cada snap
canvas-do-place-hit = Colocar golpe
canvas-do-ramp-or-step = Rampa o escalón
canvas-do-seek = Saltar
canvas-do-select = Seleccionar
canvas-do-select-and-seek = Seleccionar y saltar
canvas-do-select-bodies = Seleccionar cuerpos de slider
canvas-do-select-body = Seleccionar cuerpo de slider
canvas-do-select-hits = Seleccionar golpes
canvas-do-select-moments = Seleccionar momentos
canvas-do-slide-or-whistle = Slide o whistle
canvas-do-step-by-snap = Avanzar por snap
canvas-do-type-value = Escribir valor
canvas-do-zoom = Zoom
canvas-do-expand-group = Expandir el grupo

## Lecturas de la línea de tiempo, avisos y elección al soltar en cuerpo de slider (D-147)

canvas-song-overview = Vista general de la canción
canvas-guide-hint = Guía: objetos de otra dificultad, solo lectura
canvas-below-last-channel = Debajo del último canal
# $hover es la lectura de lo que está bajo el puntero.
canvas-notes-in-piano-roll = { $hover }  ·  Las notas se dibujan en el piano roll
# $time es una posición de la canción como 01:23.456.
canvas-volume-at = Volumen { $volume }% en { $time }
canvas-bookmark-at = Marcador en { $time }  ·  Clic para saltar
canvas-guide-object = { $time }  ·  { $object } de { $difficulty }  ·  Clic para saltar
# $object es un nombre de borde como Inicio de slider.
canvas-object-at = { $object } en { $time }
edge-slider-tick = Tick de slider
# Qué suena en un cuerpo de slider, en la lectura al pasar el puntero.
canvas-body-skin = skin
canvas-body-silent = silencio
canvas-body-file = archivo
canvas-body-default = predeterminado
canvas-body-file-gain = { $file } { $volume }%
# $set es un nombre de sample set de osu! (Normal, Soft, Drum); slide y whistle son términos de osu!.
canvas-body-slide = { $set } slide: { $slide }
canvas-body-slide-whistle = { $set } slide: { $slide }, whistle: { $whistle }
canvas-slider-body = Cuerpo de slider en { $time } ({ $duration } ms)
canvas-slider-body-sounds = Cuerpo de slider en { $time } ({ $duration } ms)  ·  { $sounds }
canvas-hit-at = { $channel } en { $time }
# $merge indica en qué sample set suena un golpe fusionado (D-134).
canvas-hit-at-merged = { $channel } en { $time }  ·  { $merge }
canvas-stacked-mix = mezclado en { $channel }
canvas-stacked-drop = omitido bajo { $channel }
canvas-no-bookmarks = No hay marcadores en este mapa
# Se copia al portapapeles al copiar golpes.
canvas-hits-copied =
    { $count ->
        [one] hitsounds-rs: { $count } golpe copiado
       *[other] hitsounds-rs: { $count } golpes copiados
    }
# Nombre para lector de pantalla de la superficie de la línea de tiempo.
canvas-editing-timeline = Línea de tiempo de edición
canvas-place-hit-here = Colocar golpe aquí
canvas-make-pattern = Crear patrón con la selección
canvas-make-pattern-hint = Convierte los golpes seleccionados en un clip de patrón reutilizable. Editar el patrón actualiza todas las copias.
# Un archivo arrastrado sin nombre.
canvas-sample = sample
canvas-drop-on-body = Soltar { $file } en cuerpo de slider en { $time }
canvas-drop-audio-on-body = Soltar audio en cuerpo de slider en { $time }
canvas-drop-audio-kinds = Suelta un archivo WAV, OGG, MP3 o FLAC sobre un cuerpo de slider
canvas-set-file-as =
    { $count ->
        [one] Asignar { $file } en el slider como:
       *[other] Asignar { $file } en { $count } sliders como:
    }
# Los sonidos de cuerpo de slider que puede ser un archivo soltado.
canvas-slide = Slide
canvas-whistle = Whistle
canvas-cancel = Cancelar

## Tarjeta de línea de tiempo vacía (D-155)

canvas-start-title = Empieza a crear hitsounds
canvas-start-detail = Los canales iniciales usan los samples de tu skin hasta que sueltes tus propios samples sobre ellos.
canvas-add-starter-kit = Añadir kit de batería inicial
# Los nombres de canal del kit inicial permanecen en inglés en todos los idiomas.
canvas-add-starter-kit-hint = Añade cuatro canales, Kick, Snare, Hat y Finish, en un solo paso
canvas-add-blank-channel = Añadir canal vacío
canvas-add-blank-channel-hint = Añade un canal de sample vacío
canvas-import-hitsounds = Importar hitsounds…
canvas-import-hitsounds-hint = Separa en canales los hitsounds de una dificultad existente
canvas-import-midi = Importar MIDI…
canvas-import-midi-hint = Convierte un archivo MIDI en canales y golpes

## Tipos de problemas en Revisión de dificultad (D-99, D-125, D-134)

issue-empty = Vacío
issue-fallback = Alternativa
issue-orphaned = Huérfano
issue-tick = Tick personalizado
issue-missing-key = Sin sample para esta tecla
issue-cut-short = Recortado
issue-sets-merged = Sets fusionados
# Sustituye a un canal cuyo nombre se desconoce.
issue-a-channel = Un canal
# $set es un sample set de osu! en minúsculas (normal, soft o drum); $channel nombra el
# canal superior que suena.
issue-merge-note = Suena en el set { $set } aquí, bajo { $channel }
# Un canal fusionado y su archivo de sample de osu!, como "Kick (soft-hitnormal)".
issue-merged-channel = { $channel } ({ $file })
# $channels lista los canales fusionados; $winner es el canal superior que suena; $kind es
# "additions" o "hitnormals".
issue-merge-detail =
    { $count ->
        [one] { $channels } se mezcla en el set { $set }, porque { $winner } es el canal superior que reproduce { $kind ->
                [additions] adiciones
               *[hitnormals] hitnormals
            } aquí. Quienes ignoren los hitsounds del beatmap oirán el sonido de skin { $set }.
       *[other] { $channels } se mezclan en el set { $set }, porque { $winner } es el canal superior que reproduce { $kind ->
                [additions] adiciones
               *[hitnormals] hitnormals
            } aquí. Quienes ignoren los hitsounds del beatmap oirán el sonido de skin { $set }.
    }

## Pestañas del panel derecho (D-61)

inspector-tab-channel = Canal
inspector-tab-difficulty = Dificultad
inspector-tab-midi = Importar MIDI
inspector-tab-midi-hint = Importar MIDI: alinea el archivo con la canción, mapea sus sonidos e importa
# Pestaña de importación de hitsounds (design.md §13.5).
inspector-tab-import = Importar
inspector-tab-import-hint = Importar hitsounds: revisa la ranura y el orden de cada sonido e importa
inspector-no-channel = Ningún canal seleccionado
inspector-no-channel-detail = Un canal es un sonido: un sample y el hitsound de osu! en que se convierte. Añade uno y haz clic en los pasos de su fila para colocar golpes.
inspector-add-channel = Añadir canal

## Revisión de dificultad (D-158)

review-included = Incluida en exportación
review-left-out = Excluida de exportación
review-osu-missing = Falta el archivo .osu de esta dificultad. Restáuralo y usa Herramientas › Actualizar desde el mapset.
review-how-base-lands = Cómo cae la capa base aquí
# Conteos de cómo caen los golpes de la capa base en los objetos de esta dificultad.
review-matched = Emparejados
review-matched-hint = Objetos con un golpe de la capa base o de esta dificultad
review-empty = Vacíos
review-empty-hint = Objetos sin hitsound. Reproducen el hitnormal predeterminado
review-fallback = Alternativa
review-fallback-hint = Objetos sin golpe rellenados por el canal alternativo
review-orphaned = Huérfanos
review-orphaned-hint = Golpes sin objeto debajo en esta dificultad. No se exportan
review-muted-ends = Finales mudos
review-muted-ends-hint = Finales de slider silenciados por la regla de finales de slider debajo
review-custom-ticks = Ticks pers.
review-custom-ticks-hint = Ticks de slider que reciben su propio sample
# Nombre para lector de pantalla de una fila de conteo que filtra la lista de problemas.
review-filter-to = Filtrar problemas por { $kind }
# $what es una de las explicaciones de fila de conteo de arriba.
review-stat-none = { $what }. No hay problemas de este tipo
review-stat-filter = { $what }. Clic para filtrar problemas abajo
review-stat-clear = { $what }. Clic para filtrar problemas abajo (clic de nuevo para quitar filtro)
# Título de sección con el número de problemas abiertos; dos espacios antes del contador.
review-issues = Problemas  { $count }
review-nothing-left = No queda nada por revisar en esta dificultad.
review-issues-help = Objetos y golpes que aún requieren una decisión. Haz clic en uno para ir a él.
# Botones para recorrer la lista de problemas.
review-previous = Anterior
review-next = Siguiente
review-all-kinds = Todos los tipos
review-no-issues-of-kind = No hay problemas de este tipo.
review-selected-object = Objeto seleccionado
review-selected-object-help = Haz clic derecho en el carril Objetos para añadir un golpe ahí.
review-rules = Reglas de esta dificultad
# Título de sección con el número de anulaciones; dos espacios antes del contador.
review-changes = Cambios respecto a la capa base  { $count }
review-no-changes = Ninguno aún. Coloca, mueve o elimina golpes con esta dificultad abierta y aparecerán aquí.
review-jump-to-change = Ir a este cambio
review-undo-change = Deshacer este cambio para la dificultad
review-on-base = Estás en la capa base
review-on-base-detail = Los golpes de la capa base suenan en todas las dificultades donde haya un objeto. Abre una dificultad para ver cómo caen, corregir lo que falte y hacer cambios solo para esa dificultad.
review-no-difficulties = Este mapset aún no tiene dificultades.
# Insignias junto a cada dificultad en la pestaña Dificultad de la capa base.
review-badge-missing = Falta
review-remove-difficulty = Quitar del proyecto. Sus reglas y ajustes se van con ella; deshacer los recupera.
review-remove-this-difficulty = Quitar del proyecto
review-badge-clear = Lista
review-badge-issues =
    { $count ->
        [one] { $count } problema
       *[other] { $count } problemas
    }
review-badge-not-checked = Sin revisar

## Ajustes del canal (D-61, D-99, D-100, D-107, D-112)

channel-hitsound-in-osu = Hitsound en osu!
# $file es el archivo de sample de osu! como el que exporta el canal, p. ej. soft-hitclap.
channel-exports-as = Exporta como { $file }. Las filas son sample sets; las columnas, sonidos.
channel-when-stacked = En golpes compartidos
channel-stacked-keep = Mantener
channel-stacked-drop = Quitar
channel-stacked-mix = Mezclar
channel-stacked-keep-hint = Mantener: suena como su propio hitsound, en el set del canal superior de su tipo
channel-stacked-drop-hint = Quitar: omite este canal cuando una fila superior suena a la vez
channel-stacked-mix-hint = Mezclar: se integra en el sample del canal más alto (sin whistle ni clap extra)
channel-stacked-keep-help = Donde también suena un canal superior, este sigue añadiendo su propio hitsound, en el set del canal superior de su tipo. Solo, suena como { $file }.
channel-stacked-drop-help = Donde también suena un canal superior, este se omite. Solo, suena como { $file }.
channel-stacked-mix-help = Donde también suena un canal superior, su sonido se integra en el sample personalizado del canal más alto y no pone ningún hitsound propio, así que quien juega con los hitsounds del beatmap desactivados no oye un whistle o clap suelto de la skin. Puede añadir índices personalizados. Solo, suena como { $file }.
channel-stacked-top = No hay nada encima del canal superior, así que siempre suena en su propio slot. Bájalo para darle una regla.
channel-level = Nivel
channel-volume = Volumen
channel-level-curve-add = Curva de volumen
channel-level-curve-edit = Editar la curva de volumen
channel-level-curve-hide = Listo
channel-level-curve-hint = Muestra la curva de volumen de este canal en el carril de Volumen de golpes: su parte en cada mezcla, en porcentaje de su volumen
channel-level-curve-remove = Quitar la curva de volumen, para que el canal suene a su volumen todo el tiempo
channel-level-curve-help = Añade puntos en el carril como en Volumen de golpes. La curva cambia la parte de este canal dentro de las mezclas, y cada mezcla nueva puede necesitar otro índice personalizado. El volumen de la línea verde sigue a Volumen de golpes.
channel-listening = Escucha
channel-mute = Silenciar
channel-solo = Solo
channel-listening-help = Silenciar y Solo solo cambian lo que oyes. Un canal silenciado se sigue exportando.
channel-appearance = Apariencia
channel-name = Nombre
channel-colour = Color
channel-delete = Eliminar canal
channel-delete-hint = Elimina este canal y todos sus golpes. Deshacer lo recupera
channel-sample = Sample
# Qué reproduce el canal.
channel-plays = Reproduce
channel-skin-sample-hint = El sample de tu carpeta de skin
channel-preview = Escuchar
channel-preview-hint = Reproducir el sample de este canal una vez
channel-choose-file = Elegir archivo…
channel-choose-file-hint = Elige un archivo de audio. También puedes arrastrar uno desde el Explorador al canal
channel-use-skin = Usar sample de skin
channel-use-skin-hint = Quita el archivo personalizado y usa el sample de skin de la ranura inferior
channel-sound = Sonido
channel-no-sound = Sin sonido aún. Elige un kit de keysounds, arrastra uno desde el Explorador a este canal o elige un preset de SoundFont.
channel-missing-keys =
    { $count ->
        [one] { $count } nota está en una tecla para la que este sonido no tiene sample. No sonará.
       *[other] { $count } notas están en teclas para las que este sonido no tiene sample. No sonarán.
    }
channel-change-kit = Cambiar kit
# Un kit de keysounds: carpeta de samples, uno por tecla.
channel-kit = Kit
channel-soundfont-preset = Preset de SoundFont
channel-keys = Teclas
channel-keys-count =
    { $count ->
        [one] { $count } tecla
       *[other] { $count } teclas
    }
# $lengths es cuántas variantes de duración de nota tiene el kit.
channel-keys-lengths =
    { $count ->
        [one] { $count } tecla
       *[other] { $count } teclas
    } · { $lengths ->
        [one] { $lengths } duración
       *[other] { $lengths } duraciones
    }
channel-middle-c = Do central
channel-play-middle-c = Reproducir Do central (MIDI 60) con este kit
# $note es un nombre de nota como C4; $key su número MIDI.
channel-play-nearest-c = Este kit no tiene Do central aquí. Reproducir { $note } (MIDI { $key }), la más cercana
channel-no-keys = Este kit no tiene teclas con este ajuste
channel-middle-c-help = El nombre que los archivos del kit dan al Do central. 88 teclas de A1 a C9 es C5 (FL Studio); de A0 a C8 es C4. Cambiarlo desplaza los archivos del kit por octavas; tus notas permanecen en sus teclas.
channel-midi-numbered = Los archivos están numerados por MIDI, así que no hay Do central que ajustar.
channel-by-note-length = Según duración de nota
# Una variante de duración de un kit, como "short (250 ms)".
channel-variant = { $variant } ({ $length } ms)
channel-length = Duración
channel-by-note-length-help = Según duración de nota reproduce la variante más corta que sea al menos igual de larga que cada nota, o la más larga disponible.
channel-cut-at-end = Cortar al fin
channel-cut-at-end-on = Cada nota se detiene al terminar su duración, redondeada hacia arriba a 125, 250, 500, 1000, 2000 o 4000 ms, con un breve fundido. Las notas más largas, o más largas que el sample, lo reproducen entero.
channel-cut-at-end-off = Cada nota reproduce su sample hasta el final, dure lo que dure, como cualquier hitsound en osu!.
channel-soundfont = SoundFont
channel-preset = Preset
channel-preset-hint = Elegir otro preset de este SoundFont
channel-soundfont-not-listed = Añade este SoundFont en Ajustes de la app para elegir otro de sus presets.
channel-render-velocity = Velocidad de render
channel-render-velocity-help = Cada nota se renderiza a esta velocidad. La velocidad propia de cada nota controla su volumen de golpe, para que nunca cuente dos veces.
channel-pick-colour = Elegir cualquier color
channel-index-cost =
    { $change ->
        [more] { $count ->
            [one] +1 índice personalizado ({ $from } → { $to })
           *[other] +{ $count } índices personalizados ({ $from } → { $to })
        }
        [fewer] { $count ->
            [one] −1 índice personalizado ({ $from } → { $to })
           *[other] −{ $count } índices personalizados ({ $from } → { $to })
        }
       *[same] Ningún índice personalizado extra ({ $to })
    }

## Revisión de dificultad: reglas de una dificultad

rules-export = Exportar
rules-include = Incluir esta dificultad
rules-match-within = Margen de encaje
rules-match-within-help = A qué distancia puede quedar un golpe de un objeto para contar como que cae en él.
rules-empty-objects = Objetos vacíos
rules-project-fallback = Alternativa del proyecto
rules-empty-objects-help = El canal que rellena los objetos sin golpe. La alternativa del proyecto se elige en Archivo › Ajustes del proyecto.
rules-slider-ticks = Ticks de slider
# Dejar intactos los golpes en ticks de slider.
rules-ticks-leave = Ignorar
rules-ticks-leave-hint = Los golpes en ticks de slider se ignoran en esta dificultad
rules-ticks-custom = Sonido pers.
rules-ticks-custom-hint = Los golpes en ticks de slider se convierten en samples slidertick personalizados
rules-slider-ends = Finales de slider
rules-mute-ends = Silenciar finales sin golpe
rules-mute-ends-help = Un final de slider se silencia si no tiene golpe y cae en uno de los snaps elegidos.
rules-shortest-slider = Slider más corto
# Después de un número de tiempos. Conservar las comillas: contienen el espacio inicial.
rules-beats-suffix = {" tiempos"}
rules-spinners = Spinners
rules-mute-spinners = Silenciar también finales de spinner
rules-snaps-to-test = Snaps a probar
rules-snaps-invalid = Escribe divisores de snap separados por comas, como 1, 2, 4.
rules-snaps-help = Divisores de snap en el orden en que se prueban. Decide el primero en el que caiga el final.
rules-mute-on = Silenciar en
rules-muted-set = Set silenciado
rules-muted-index = Índice silenciado
# Activa un índice de sample personalizado para finales silenciados.
rules-set-index = Fijar
rules-muted-volume = Volumen silenciado
rules-ends-muted-now =
    { $count ->
        [one] { $count } final silenciado ahora mismo
       *[other] { $count } finales silenciados ahora mismo
    }

## Revisión de dificultad: Cuerpo de slider seleccionado (D-144, D-147, D-148)

body-mixed = Mixto
body-project-default = Predeterminado del proyecto
body-skin-default = Predeterminado de skin
body-silent-blank = Silencio (en blanco)
body-custom-file = Archivo personalizado
# Origen del sample de un cuerpo de slider.
body-from-override = anulación
body-from-project-default = predeterminado del proyecto
body-from-mapset = mapset
# $from es uno de los tres orígenes anteriores.
body-silent-from = Silencio ({ $from })
body-file-from = { $file } ({ $from })
body-file-gain-from = { $file } { $volume }% ({ $from })
body-selected-one = Cuerpo de slider seleccionado · { $time }
body-selected-many = Cuerpos de slider seleccionados ({ $count })
body-play-slide = Reproducir sample slide
body-play-whistle = Reproducir sample whistle
# $set es un nombre de sample set de osu!; $sample es lo que suena.
body-set-sample = { $set } · { $sample }
body-whistle-sample = Whistle · { $sample }
# Conteos en un resumen de varios cuerpos de slider seleccionados.
body-count-custom = { $count } pers.
body-count-silent = { $count } silencio
body-count-whistle = { $count } whistle
# El sample set Auto y el set al que resuelve aquí.
body-auto-set = Auto ({ $set })
body-sample-set = Sample set
body-whistle = Whistle
body-play-whistle-check = Reproducir sliderwhistle
body-play-whistle-mixed = Reproducir sliderwhistle (mixto)
body-play-whistle-in-osu = Reproducir sliderwhistle (activo en .osu)
body-slide-sample = Sample slide
body-whistle-sample-row = Sample whistle
body-play-sample = Reproducir sample
body-choose = Elegir…
body-currently = Actual: { $sample }
body-clear-override = Quitar anulación

## Revisión de dificultad: lista de cambios respecto a la capa base

change-removed-channel = Canal eliminado
change-whole-difficulty = toda la dificultad
# Un rango de tiempo, como 00:12.000–00:20.000.
change-span = { $start }–{ $end }
change-added = Añadido { $channel } en { $time }
change-removed = Eliminado { $channel } en { $time }
change-muted = Silenciado { $channel }, { $span }
change-replaced = { $channel } suena como { $other }, { $span }
change-body-whistle-file = whistle: { $file }
# $set es un nombre de sample set de osu!; $sounds es "slide" o "slide-whistle"; $files lista
# los archivos personalizados.
change-slider-body = Cuerpo de slider { $set } { $sounds ->
        [slide-whistle] slide + whistle
       *[slide] slide
    } en { $time }
change-slider-body-files = Cuerpo de slider { $set } { $sounds ->
        [slide-whistle] slide + whistle
       *[slide] slide
    } ({ $files }) en { $time }

## Rack de canales (D-61, D-115, D-124): arrastres, Añadir canal y cabeceras de carril

rail-instrument-no-sample = Un canal de instrumento usa un kit o un preset de SoundFont. Suelta un sample en un canal de sample o en Añadir canal
rail-drop-into = Suelta para cargar el sample en { $channel }
rail-drop-samples-where = Suelta samples en un canal de sample o en Añadir canal
rail-kit-on-add-channel = Suelta un kit en Añadir canal para crear un canal de instrumento
rail-add-channel = Añadir canal
rail-add-instrument-hint = Añadir un canal de instrumento desde un kit o SoundFont
rail-drop-channel-each = Suelta para crear un canal por cada sample
rail-add-channel-hint = Añade un canal. Suelta un sample o un kit de keysounds aquí para crearlo a partir de él. Clic derecho para un instrumento
# Etiqueta corta en canales que crearía una importación pendiente.
rail-new = nuevo
rail-channels = Canales
rail-priority-hint = El orden de las filas marca la prioridad: cuando varios canales comparten un golpe, la fila superior decide el sample set. Arrastra una fila para reordenar
rail-fit = Ajustar toda la canción
rail-zoom-in = Acercar
rail-zoom-out = Alejar
rail-follow = Seguir el cabezal al reproducir
rail-show-waveform = Mostrar la forma de onda de la canción
rail-listen-to = Escuchar
rail-stem-waveform = Forma de onda del stem de batería
rail-song-waveform = Forma de onda de la canción
# Qué suena detrás de los hitsounds: la canción o el stem de batería separado (D-70).
rail-song = Canción
rail-song-hint = Reproducir la canción completa detrás de los hitsounds
rail-stem = Stem
rail-stem-hint = Reproducir solo el stem de batería detrás de los hitsounds
rail-no-stem-hint = Sin stem de batería aún. Haz clic para separar la batería de la canción o importar un stem
rail-drum-stem = Stem de batería
rail-separating = Separando batería…
rail-cancel = Cancelar
rail-separate = Separar batería de la canción
rail-no-runtime = { $os ->
    [windows] Falta ONNX Runtime (onnxruntime.dll) junto a hitsounds-rs.
    [macos] Falta ONNX Runtime (libonnxruntime.dylib) en hitsounds-rs.
   *[other] Falta ONNX Runtime (libonnxruntime.so) junto a hitsounds-rs.
}
rail-set-up-model = Configurar modelo de batería…
rail-set-up-model-hint = Abre Ajustes de la app en Ajustes y rutas para crear el modelo de batería
rail-import-stem = Importar stem de batería…
rail-hit-volume = Volumen de golpes
rail-level-title = Curva de volumen de { $channel }
rail-level-note = Parte en la mezcla · puede añadir índices
rail-level-done = Listo
rail-level-done-hint = Volver a mostrar el volumen de golpes
rail-own-curve = Curva propia de esta dificultad
rail-shared-curve = Una curva para todas las dificultades
rail-use-shared = Compartida
rail-use-shared-hint = Descarta la curva propia de esta dificultad y vuelve a seguir la compartida
# Franja de solo lectura de la capa base con los objetos de otra dificultad (D-154).
rail-guide = Guía
rail-guide-off = No
rail-guide-hint = Guía: muestra aquí los tiempos de objeto de otra dificultad, en solo lectura, mientras armas la capa base
rail-clips = Clips
clips-strip = Clips
clips-strip-hint = Los clips de patrón repiten un patrón de batería a lo largo de la línea de tiempo. Editar un patrón actualiza todos sus clips.
clips-do-place = Colocar un patrón aquí
clips-clip-hint = Clip de { $pattern }
clips-clip-overlap-hint = Clip de { $pattern }. Se solapa con otro clip, así que sus golpes se mezclan ahí
clips-do-move = Moverlo, o arrastrar su final para estirarlo
clips-do-edit = Editar el patrón
clips-edit-pattern = Editar patrón…
clips-edit-named = Editar { $pattern }…
clips-duplicate = Duplicar justo después
clips-make-unique = Hacer único
clips-copy-name = { $pattern } (copia)
clips-unlink = Convertir en golpes
clips-unlink-hint = Quitar el clip pero dejar sus golpes como golpes normales
clips-delete = Eliminar clip
clips-place = Colocar patrón
clips-unused = Sin colocar
clips-delete-named = Eliminar { $pattern }
pattern-default-name = Patrón { $number }
pattern-title = Patrón
pattern-name = Nombre
pattern-length = Duración
pattern-beats =
    { $count ->
        [one] 1 tiempo
       *[other] { $count } tiempos
    }
pattern-snap = Ajuste
pattern-no-channels = Un patrón contiene golpes de canales de sample. Añade uno primero.
pattern-used-by =
    { $count ->
        [0] Ningún clip lo usa todavía. Haz clic derecho en la franja de Clips para colocarlo.
        [one] Lo usa 1 clip. Un cambio aquí lo cambia.
       *[other] Lo usan { $count } clips. Un cambio aquí los cambia todos.
    }
pattern-delete = Eliminar el patrón y todos sus clips
pattern-cell = { $channel }, tiempo { $beat }, paso { $step }
pattern-hidden-steps =
    { $count ->
        [one] 1 paso está en un snap más fino que { $snap } y queda oculto. Elige un snap más fino para verlo.
       *[other] { $count } pasos están en un snap más fino que { $snap } y quedan ocultos. Elige un snap más fino para verlos.
    }
rail-objects = Objetos
rail-legend-tick = Tick de slider con sonido personalizado
rail-legend-empty = Vacío: ningún hitsound cae aquí
rail-legend-muted = Final de slider silenciado
rail-legend-fallback = Alternativa: rellenado por el canal alternativo
rail-legend-matched = Emparejado: un golpe cae en este objeto

## Filas del rack de canales: tirador, luz de silencio, solo, perilla de volumen, chip de ranura, placa de nombre

# Nombres para lector de pantalla; $channel es el nombre del canal.
rail-reorder = Reordenar { $channel }
rail-reorder-hint = Arrastra para cambiar la prioridad. Las filas superiores ganan cuando varios canales comparten un golpe
rail-row-height = Altura de la fila
rail-row-height-value = Altura de la fila: { $height } pt
rail-do-resize = Cambiar el tamaño de la fila
rail-do-reset-height = Volver a la altura predeterminada
rail-group-fold = Contraer { $group }
rail-group-unfold = Expandir { $group }
rail-group-hint = Los grupos solo ocultan filas: el audio, la prioridad y la exportación no cambian
rail-group-reorder-hint = Arrastra para mover el grupo entero. Las filas superiores ganan cuando varios canales comparten un golpe
rail-drop-into-group = Suelta para mover el canal a { $group }
rail-drop-to-join = Suelta para unirlo a { $group }
rail-drop-to-leave = Suelta para sacarlo de { $group }
rail-do-fold = Contraer o expandir
rail-fold = Contraer
rail-unfold = Expandir
rail-ungroup = Desagrupar
rail-new-group = Poner en un grupo nuevo
rail-new-group-name = Grupo { $number }
rail-remove-from-group = Quitar del grupo
rail-move-to-group = Mover al grupo
rail-mute-channel = Silenciar { $channel }
rail-muted-hint = Silenciado al escuchar. No afecta a la exportación
rail-audible = Audible
rail-do-mute = Silenciar
rail-do-solo = Solo
rail-solo-channel = Solo { $channel }
# Etiqueta de una letra del botón de solo.
rail-solo-letter = S
rail-solo-hint = Solo: escuchar únicamente este canal
rail-volume-of = Volumen de { $channel }
rail-channel-volume = Volumen del canal { $volume }%
rail-do-change = Cambiar
# Shift+Arrastrar mueve la perilla en pasos finos.
rail-do-fine = Fino
rail-do-reset = Restablecer
rail-slot-of = Ranura de hitsound de { $channel }
# $file es un archivo de sample de osu! como soft-hitclap.
rail-plays-as = Suena como { $file } en osu!
rail-do-choose-slot = Elegir sample set y sonido
rail-do-select = Seleccionar
rail-do-rename = Renombrar
rail-do-menu = Menú
rail-merged-label =
    { $count ->
        [one] { $count } golpe de { $channel } fusionado en otro sample set
       *[other] { $count } golpes de { $channel } fusionados en otro sample set
    }
rail-merged-hint =
    { $count ->
        [one] Sets fusionados: { $count } golpe de { $channel } suena en el sample set de un canal superior
       *[other] Sets fusionados: { $count } golpes de { $channel } suenan en el sample set de un canal superior
    }
rail-do-next = Ir al siguiente
rail-no-instrument = Sin kit ni SoundFont aún
rail-kit-named = Kit { $kit }
rail-skin-sample = Sample de skin
rail-sample = Sample
# Una ranura compartida con otros canales; $channels los lista.
rail-slot-shared = { $file } · También usado por: { $channels }
rail-slot-help = Las filas son sample sets; las columnas, sonidos. El canal exporta a esta ranura.

## Menú Añadir canal (D-115, D-155), menús de kit y SoundFont, menú contextual del canal

rail-sample-channel = Canal de sample
rail-instrument-from-kit = Instrumento desde un kit
rail-instrument-from-soundfont = Instrumento desde un SoundFont
rail-no-kits = No hay kits en tus carpetas de biblioteca
rail-choose-folder = Elegir carpeta…
# Tamaño de un kit de keysounds, como "88 teclas · A1–C9"; $low y $high son nombres de tecla
# de los propios archivos del kit.
kit-keys =
    { $count ->
        [one] { $count } tecla
       *[other] { $count } teclas
    }
kit-keys-range =
    { $count ->
        [one] { $count } tecla · { $low }–{ $high }
       *[other] { $count } teclas · { $low }–{ $high }
    }
# $keys es uno de los dos anteriores; $count cuántas variantes de duración tiene el kit.
kit-lengths =
    { $count ->
        [one] { $keys } · { $count } duración
       *[other] { $keys } · { $count } duraciones
    }
rail-no-soundfonts = Sin SoundFonts aún
rail-presets =
    { $count ->
        [one] { $count } preset
       *[other] { $count } presets
    }
rail-add-soundfont = Añadir SoundFont…
rail-preview-sample = Escuchar sample
rail-choose-sample = Elegir archivo de sample…
rail-choose-sample-whole = Elegir de nuevo sin recortar…
rail-choose-sample-whole-hint = Carga un sample con su silencio, para un sonido cuyo inicio o cola suave importa
rail-use-skin-sample = Usar sample de skin
rail-rename = Renombrar
rail-open-piano = Abrir piano roll
rail-move-up = Subir (mayor prioridad)
rail-move-down = Bajar (menor prioridad)
# Sustituye a una dificultad cuyo nombre se desconoce.
rail-this-difficulty = dificultad
rail-mute-in = Silenciar en { $difficulty }
rail-replace-in = Reemplazar en { $difficulty } por…
rail-whole-difficulty = Toda la dificultad
rail-selected-range = Rango de tiempo seleccionado  { $start } – { $end }
rail-add-here = Añadir { $channel } aquí
rail-add-another-here = Añadir otro canal aquí
rail-slider-body-sound = Sonido de cuerpo de slider
rail-slider-body-at = Cuerpo de slider en { $time }
rail-selected-slider-bodies = { $count } cuerpos de slider seleccionados
# Sonidos de cuerpo de slider; slide y whistle son términos de osu!.
rail-slide = Slide
rail-slide-and-whistle = Slide y whistle
rail-custom-slide = Sample slide personalizado…
rail-custom-whistle = Sample whistle personalizado…
rail-silent-slide = Slide silencioso
rail-audio-only = Aquí solo se pueden soltar archivos de audio (WAV, OGG, MP3, FLAC)
rail-one-sample = Un canal reproduce un solo sample, así que { $channel } tomó el primero. Suelta varios en Añadir canal para crear un canal por cada uno
rail-reset-row-height = Restablecer la altura de la fila
rail-state-drop = En golpes compartidos: Quitar
rail-state-mix = En golpes compartidos: Mezclar
rail-state-curve = Tiene curva de volumen

## Panel Explorador (D-61, D-99, D-114, D-124)

browser-add-folder-first = Añade primero una carpeta de samples y luego suelta archivos sobre ella para copiarlos ahí
browser-no-folders = Sin carpetas de samples aún
browser-no-folders-help = Añade las carpetas donde guardas tus samples de hitsounds. Luego podrás escucharlos aquí y arrastrarlos a los canales.
browser-add-folder = Añadir carpeta…
browser-search = Buscar samples
browser-help = Haz clic en un sample para escucharlo.
browser-preview-selected = Escuchar el sample seleccionado
browser-load-into = Cargar en { $channel }
browser-load-into-hint = Reemplaza el sample del canal seleccionado con este archivo
browser-new-channel = Nuevo canal
browser-new-channel-hint = Crea un canal que reproduce este sample
browser-drop-on-folder = Suelta los archivos sobre una carpeta para copiarlos dentro
browser-reading = Leyendo carpetas…
browser-no-match = Ningún sample coincide.
browser-drop-into = Suelta para copiar los archivos en { $folder }
# $summary es el tamaño de un kit, como "88 teclas · A1–C9".
browser-kit-hint = Kit de keysounds  ·  { $summary }
browser-do-select-open = Seleccionar y abrir
browser-do-select = Seleccionar
browser-do-use-kit = Usar este kit
browser-do-drop-kit = Soltar en Añadir canal o en un canal de instrumento
browser-do-preview = Escuchar
browser-do-load = Cargar en el canal seleccionado
browser-do-drop-sample = Soltar en un canal
browser-matches =
    { $count ->
        [one] { $count } resultado
       *[other] { $count } resultados
    }
browser-scanning =
    { $count ->
        [one] Escaneando… { $count } archivo
       *[other] Escaneando… { $count } archivos
    }
browser-checking = Comprobando…
browser-stopped =
    { $count ->
        [one] Detenido en { $count } archivo
       *[other] Detenido en { $count } archivos
    }
browser-stop = Detener el escaneo
browser-resume = Volver a escanear
browser-recent = Recientes
browser-favourites = Favoritos
browser-show-all = Mostrar los { $count }
browser-add-favourite = Añadir a Favoritos
browser-remove-favourite = Quitar de Favoritos
browser-remove-recent = Quitar de Recientes
browser-clear-recent = Vaciar Recientes
browser-search-in = Buscar en esta carpeta
# The search box's chip while a search is kept to one folder.
browser-scope = en { $folder }
browser-clear-scope = Buscar en toda la biblioteca
browser-show-in-folder = Mostrar en su carpeta
browser-reveal = { $os ->
    [windows] Mostrar en el Explorador de archivos
    [macos] Mostrar en el Finder
   *[other] Mostrar en el gestor de archivos
}
browser-rescan-folder = Volver a escanear esta carpeta
browser-remove-folder = Quitar de la biblioteca
browser-collapse-all = Contraer todas las carpetas
browser-folder = Carpeta
browser-folder-files =
    { $count ->
        [one] { $count } archivo de audio
       *[other] { $count } archivos de audio
    }
browser-do-open = Abrir o cerrar
browser-do-subtree = Abrir o cerrar todo lo que contiene
browser-do-menu = Más acciones
browser-do-paste = Pegar aquí los archivos copiados
browser-preview-kit = Escuchar este kit: unas notas alrededor del Do central
browser-use-on = Usar en { $channel }
browser-use-on-hint = Reproduce las notas del canal de instrumento seleccionado con este kit
browser-new-instrument = Nuevo canal de instrumento
browser-new-instrument-hint = Crea un canal de instrumento que usa este kit

## Mezclador (D-61) y niveles de escucha (D-77)

mixer-empty = Añade un canal para ver su pista en el mezclador.
mixer-fader-of = Deslizador de { $channel }
mixer-channel-volume = Volumen de { $channel } { $volume }%
# Etiqueta de una letra de un botón de silencio.
mixer-mute-letter = M
# Sugerencia al pasar sobre el botón de silencio de una pista del mezclador.
mixer-mute-hint = Silenciar al escuchar. No afecta a la exportación
mixer-listening = Escucha
mixer-all-muted = Todos los canales silenciados
mixer-not-exported = No se exporta
mixer-listening-hint = Niveles de escucha, como las opciones de volumen de osu!. Solo cambian lo que oyes aquí
# Los tres niveles de escucha, como los nombra osu!.
mixer-master = Maestro
mixer-music = Música
mixer-effects = Efectos
# $level es uno de los tres niveles de escucha.
mixer-level-volume = Volumen de { $level }
mixer-level-value = Valor de volumen de { $level }
mixer-level-at = Volumen de { $level } { $volume }%
mixer-master-hint = Volumen maestro { $volume }%: todo lo que oyes
mixer-music-hint = Volumen de música { $volume }%: la canción o el stem de batería
mixer-effects-hint = Volumen de efectos { $volume }%: hitsounds y escuchas de samples
mixer-do-type = Escribir valor
mixer-mute-music = Silenciar música
mixer-mute-music-hint = Silencia la música al escuchar
mixer-mute-all = Silenciar canales
mixer-mute-all-hint = Silencia todos los canales al escuchar. Su propio silencio y solo quedan igual
# Bajo "Volumen de golpes": el valor en el cabezal.
mixer-at-playhead = en el cabezal
mixer-hit-volume-hint = La curva de volumen de golpes en el cabezal. Dibújala en el carril Volumen de golpes de la línea de tiempo

## Carriles de la línea de tiempo, pintados (D-44, D-154)

lane-waveform-hidden = Forma de onda oculta
lane-no-hits = Sin golpes aún. Haz clic en un paso para colocar uno, o pulsa Espacio para escuchar primero.
lane-no-waveform = Forma de onda no disponible
lane-volume-empty-click = Todos los golpes al volumen máximo. Haz clic aquí para añadir un punto de volumen
lane-volume-empty-ctrl-click = Todos los golpes al volumen máximo. { $ctrl }+clic aquí para añadir un punto de volumen
lane-guide-off = Guía desactivada

## Selector de presets de SoundFont (D-116)

presets-title = Elegir un preset
# $soundfont es el nombre del archivo; $target indica para qué es el preset, como "para Piano".
presets-help = { $soundfont } · { $target }. Las notas de un preset se renderizan la primera vez que se necesitan.
presets-search = Buscar por nombre o número, como piano o 48
presets-not-listed = Este SoundFont ya no está en Ajustes de la app.
presets-no-match = Ningún preset coincide.
# Marca el preset que pide el programa de una pista MIDI; $preset es "000:048  Strings".
presets-track-program = { $preset }  (programa de la pista)

## Piano roll (D-97, D-106, D-117)

piano-no-sound = Sin sonido aún
piano-keysound-kit = Kit de keysounds
piano-named-kit = Kit { $kit }
# $preset es un número de banco y programa, como 000:048.
piano-soundfont-preset = SoundFont { $soundfont } · { $preset }
piano-fold = Plegar
piano-fold-hint = Plegar: muestra solo las teclas que usa este canal
piano-remove-only = { $difficulty }: solo quitar momentos
# Junto al símbolo de una nota hueca: no se oye en la dificultad elegida.
piano-not-heard = no suena ahí
piano-hollow-hint = Una nota hueca no tiene ningún objeto de la dificultad elegida debajo, así que no suena ahí
piano-objects-none = Ninguna
piano-check-against = Comprobar con
piano-check-against-hint = Comprobar con: la dificultad cuyos objetos se muestran como líneas guía. Las notas se escriben una vez para todas las dificultades, pero una nota solo suena donde cae un objeto
# $note es un nombre de nota como C4; $key su número MIDI.
piano-key = { $note } (MIDI { $key })
piano-key-no-sample = { $note } (MIDI { $key }): sin sample para esta tecla
piano-do-play = Tocar
piano-do-scroll-keys = Desplazar teclas
piano-group = Agrupar notas seleccionadas en momentos
piano-delete-selected = Eliminar notas seleccionadas
piano-cut-selected = Cortar notas seleccionadas
piano-copy-selected = Copiar notas seleccionadas
piano-paste-at-playhead = Pegar notas en el cabezal
piano-place-at-playhead = Colocar nota en el cabezal
piano-remove-moments = Quitar sus momentos aquí
piano-select-all = Seleccionar todas las notas
piano-velocity = Velocidad
piano-velocity-value = Velocidad { $velocity }%
piano-note-velocity = { $note } en { $time }: { $velocity }%
piano-note = { $note } en { $time }, { $length } ms, { $velocity }%
piano-key-at = { $note } en { $time }
piano-key-at-no-sample = { $note } en { $time }: sin sample para esta tecla
piano-this-difficulty = esta dificultad
piano-edited-on-base = { $difficulty }: las notas se editan en la capa base
piano-do-remove-moment = Quitar un momento
piano-do-set-velocity = Fijar velocidad
piano-do-draw-line = Dibujar línea
piano-do-delete-notes = Eliminar notas
piano-do-paint = Pintar una nota en cada snap
piano-do-resize = Cambiar duración
piano-do-place-note = Colocar nota
piano-do-select-notes = Seleccionar notas
# Se copia al portapapeles al copiar notas.
piano-notes-copied =
    { $count ->
        [one] hitsounds-rs:{ $count } nota
       *[other] hitsounds-rs:{ $count } notas
    }
piano-group-needs-two = Selecciona dos o más notas para agruparlas
piano-nothing-to-group = Nada que agrupar
# $notes notas pasaron a ser $count momentos.
piano-grouped =
    { $count ->
        [one] Agrupadas { $notes } notas en { $count } momento
       *[other] Agrupadas { $notes } notas en { $count } momentos
    }
piano-no-instruments = Sin canales de instrumento aún
piano-no-instruments-help = Un canal de instrumento toca notas de un kit de keysounds o un preset de SoundFont. Crea uno o importa un archivo MIDI:
piano-new-from-kit = Nuevo instrumento desde un kit
piano-new-from-soundfont = Nuevo instrumento desde un SoundFont
piano-drag-kit-help = También puedes arrastrar un kit desde el Explorador a Añadir canal.
piano-pick-instrument = El canal seleccionado reproduce un sample. Elige un canal de instrumento para editar sus notas:
piano-no-notes = Sin notas aún. Haz clic con la herramienta Dibujar para colocar una.
piano-no-notes-diff = Este canal no tiene notas. Las notas se dibujan en la capa base.
piano-diff-strip = Las notas se editan en la capa base. En { $difficulty } solo puedes quitar momentos.

## Pestaña Importar MIDI (design.md §12.9 a §12.11, D-118)

midi-advanced = Snap, agrupación y velocidad
midi-snap-to-grid = Ajustar a la rejilla de ritmo
midi-snap-to-grid-hint = Cada nota o acorde se mueve al tick de 1/1 a 1/16 más cercano dentro de la tolerancia
midi-tolerance = Tolerancia
midi-grouping = Agrupación
midi-leniency = Margen
midi-grouping-help = Las notas dentro de este margen se unen en un solo momento, en el instante de la nota del canal superior, igual que al exportar. Así un acorde tocado con unos ms de diferencia cae en un mismo objeto en cada dificultad. 0 lo desactiva.
midi-scale-velocity = Escalar para que la nota más fuerte sea 100 %
midi-velocity-help = La velocidad de una nota fija su volumen de golpe. Los golpes de batería conservan el volumen de su canal.
midi-see-summary =
    { $count ->
        [one] { $count } aviso: ver Resumen al final
       *[other] { $count } avisos: ver Resumen al final
    }
midi-totals =
    { $channels ->
        [one] { $channels } canal nuevo
       *[other] { $channels } canales nuevos
    } · { $hits ->
        [one] { $hits } golpe
       *[other] { $hits } golpes
    } · { $notes ->
        [one] { $notes } nota
       *[other] { $notes } notas
    }
midi-file = Archivo
midi-editing-link = Editando los ajustes de este archivo vinculado. Aplicar lo recarga con ellos: solo se aplica lo que cambia, y lo que editaste en la app se conserva.
# División temporal del archivo MIDI: pulsos por negra.
midi-ticks-per-beat = { $count } ticks por pulso
# Tiempo SMPTE: fotogramas por segundo y ticks por fotograma.
midi-smpte = SMPTE { $fps } fps × { $per-frame }
# $format es el formato MIDI (0, 1 o 2); $length una duración como 02:31.000.
midi-file-info = Formato { $format } · { $tracks ->
        [one] { $tracks } pista
       *[other] { $tracks } pistas
    } · { $notes ->
        [one] { $notes } nota
       *[other] { $notes } notas
    } · { $length } de duración
midi-file-timing = { $tempos ->
        [one] { $tempos } cambio de tempo
       *[other] { $tempos } cambios de tempo
    } · { $signatures ->
        [one] { $signatures } compás
       *[other] { $signatures } compases
    } · { $division }
midi-timing = Tiempo
midi-absolute = Absoluto
midi-absolute-hint = Absoluto: tiempos del propio mapa de tempo del MIDI, para un proyecto de DAW alineado con la canción
midi-map-timing = Tiempo del mapa
midi-map-timing-hint = Tiempo del mapa: los pulsos del MIDI sobre las líneas rojas del mapa a partir de un ancla
midi-map-timing-smpte = El tiempo del mapa necesita pulsos, y este archivo usa fotogramas SMPTE
midi-offset = Desfase
midi-offset-help = Reproduce la canción y ajusta hasta que las notas encajen. Las flechas mueven 1 ms con el campo enfocado; con { $shift }, 10 ms.
midi-align-first-note = Alinear primera nota al cabezal
midi-anchor = Ancla
# Antes de los números de compás y tiempo del ancla.
midi-bar = Compás
midi-beat = tiempo
midi-on-map-time = En tiempo del mapa
midi-set-to-playhead = Fijar al cabezal
midi-anchor-help = Ese compás y tiempo del MIDI cae en este instante del mapa, y cada negra posterior equivale a un tiempo de las líneas rojas del mapa.
midi-mapping = Mapeo
midi-mapping-help = Una fila por sonido de batería y por instrumento. Suelta un sample del Explorador en una fila de batería, o elige o suelta un kit en una fila de instrumento, para que lo toque su nuevo canal.
midi-saved-mapping = Mapeo guardado
# Opción vacía del selector de Mapeo guardado: ningún mapeo guardado (masculino).
midi-saved-map-none = Ninguno
midi-save-as = Guardar como
midi-name-mapping = Nombra este mapeo
midi-skip = Omitir
midi-deleted-channel = Un canal eliminado
midi-new-sample-channel = Nuevo canal de sample
midi-notes =
    { $count ->
        [one] { $count } nota
       *[other] { $count } notas
    }
# Origen de una fila MIDI: pista y canal, rango de teclas y rango de velocidad.
midi-row-info-key = pista { $track } · canal { $channel } · tecla { $low } · velocidad { $vlow }–{ $vhigh }
midi-row-info-keys = pista { $track } · canal { $channel } · teclas { $low }–{ $high } · velocidad { $vlow }–{ $vhigh }
midi-instrument-locked = Las notas se importan en la capa base. En una dificultad solo se importa la batería como golpes de esa dificultad.
midi-no-sound = Sin sonido aún: elige un kit o SoundFont
midi-as-drums = Tratar esta pista como batería
midi-as-drums-hint = Divide la pista en una fila por tecla, como el canal 10
midi-as-instruments = Tratar esta pista como instrumentos
midi-drop-sample-drum = Suelta un sample en una fila de batería
midi-drop-kit-instrument = Suelta un kit en una fila de instrumento
midi-summary = Resumen
midi-skipped =
    { $count ->
        [one] { $count } nota de sonidos omitidos excluida
       *[other] { $count } notas de sonidos omitidos excluidas
    }
# $widest está en milisegundos.
midi-chords-grouped =
    { $count ->
        [one] { $count } acorde agrupado, máximo { $widest } ms
       *[other] { $count } acordes agrupados, máximo { $widest } ms
    }
midi-off-grid =
    { $count ->
        [one] { $count } nota fuera de la rejilla, dejada en su sitio
       *[other] { $count } notas fuera de la rejilla, dejadas en su sitio
    }
midi-outside-song =
    { $count ->
        [one] { $count } nota fuera de la canción, excluida
       *[other] { $count } notas fuera de la canción, excluidas
    }
midi-duplicates-merged =
    { $count ->
        [one] { $count } duplicado fusionado
       *[other] { $count } duplicados fusionados
    }
midi-out-of-range =
    { $count ->
        [one] { $count } nota en una tecla sin sample en su kit
       *[other] { $count } notas en teclas sin sample en su kit
    }
midi-on-no-object =
    { $count ->
        [one] { $count } momento sin objeto en { $difficulty }, nunca se oirá ahí
       *[other] { $count } momentos sin objeto en { $difficulty }, nunca se oirán ahí
    }
midi-custom-indices = Índices personalizados: { $before } ahora, { $after } tras importar
# Una línea roja es un punto de tiempo no heredado.
midi-red-line-off-beat = La línea roja en { $time } no está en un tiempo
midi-keep-linked = Mantener vinculado
midi-link-one-off = Una importación en una dificultad es puntual: solo las importaciones en la capa base quedan vinculadas.
midi-link-reload = Cuando el archivo cambie, se te ofrecerá recargar aplicando solo lo que cambió.
midi-apply = Aplicar
midi-import = Importar

## Pestaña Importar hitsounds (design.md §13, D-138)

# Por qué un golpe reconstruido difiere; $expected y $got son sample sets de osu!, $sound un
# sample de osu! como hitclap.
hsimport-reason-wrong-set = { $expected } { $sound } reconstruido en { $got }
hsimport-reason-missing = falta un sonido aquí
hsimport-reason-extra = suena un sonido extra aquí
hsimport-reason-unmuted = hitnormal en blanco se reconstruye como hitnormal de skin
hsimport-mixes-title = Mezclas ({ $count })
hsimport-rebuild-exactly = { $matched } de { $total } golpes se reconstruyen exactos
hsimport-new-channels =
    { $count ->
        [one] { $count } canal nuevo
       *[other] { $count } canales nuevos
    }
hsimport-reused =
    { $count ->
        [one] { $count } reutilizado
       *[other] { $count } reutilizados
    }
hsimport-hits =
    { $count ->
        [one] { $count } golpe
       *[other] { $count } golpes
    }
# Anulaciones por dificultad.
hsimport-overrides =
    { $count ->
        [one] { $count } anulación
       *[other] { $count } anulaciones
    }
hsimport-slider-bodies =
    { $count ->
        [one] { $count } cuerpo de slider
       *[other] { $count } cuerpos de slider
    }
hsimport-source = Origen
hsimport-choose-osu = Elegir .osu…
# $mode es el nombre del modo de juego, osu!mania.
hsimport-mania-layers = Capas de { $mode }
hsimport-source-help = Los samples mezclados se separan: cada sonido que estuvo mezclado pasa a ser un canal en su propia ranura, y al exportar se vuelven a mezclar junto con cualquier keysound que añadas.
hsimport-override-diffs = Anulaciones de otras dificultades
hsimport-override-diffs-count = Anulaciones de otras dificultades ({ $count })
hsimport-override-diffs-help = Marca dificultades ya con hitsounds cuyas diferencias respecto a la dificultad base deban importarse como anulaciones por dificultad. Deja sin marcar las que no tengan hitsounds.
hsimport-added =
    { $count ->
        [one] +{ $count } añadido
       *[other] +{ $count } añadidos
    }
hsimport-removed =
    { $count ->
        [one] −{ $count } quitado
       *[other] −{ $count } quitados
    }
hsimport-custom-volume = volumen pers.
hsimport-matches-base = coincide con base
hsimport-diff-only-channels =
    { $count ->
        [one] { $count } canal solo de dificultad añadido sin golpes base (solo anulaciones)
       *[other] { $count } canales solo de dificultad añadidos sin golpes base (solo anulaciones)
    }
# Por qué un sonido tiene su ranura principal. $slot es una ranura de osu! como "Soft clap".
hsimport-home-alone = solo { $count }× en { $slot }
hsimport-home-moved = movido a { $set } { $count }×
hsimport-home-guessed = deducido: nunca solo, { $count }× en mezclas { $set }
hsimport-home-skin = sonido de la skin
hsimport-home-chosen = elegido a mano
hsimport-sounds = Sonidos
hsimport-sounds-help = Una fila por sonido, en orden del rack: el superior gana donde se fusionan sample sets. Cambia la ranura, el orden o fusiona dos filas que sean el mismo sonido.
hsimport-merged-into = { $from } se fusiona en { $into }
hsimport-play-sound = Reproducir este sonido
hsimport-lower = Bajar prioridad
hsimport-higher = Subir prioridad
hsimport-keep-place = Los canales existentes conservan su sitio salvo que actives Reordenar canales existentes
hsimport-channel-volume = Volumen del canal
# $home es la línea de ranura principal del sonido.
hsimport-in-mixes =
    { $count ->
        [one] { $home } · en { $count } mezcla
       *[other] { $home } · en { $count } mezclas
    }
hsimport-unresolved = Sin separar: este archivo contiene un sonido que nunca sonó solo, así que queda entero
hsimport-off-volume =
    { $count ->
        [one] { $count } golpe con otro volumen en una mezcla vuelve al { $volume } %
       *[other] { $count } golpes con otro volumen en una mezcla vuelven al { $volume } %
    }
hsimport-skin-own-set = Un sonido de skin pertenece a su propio set
hsimport-reused-own-slot = Los canales reutilizados conservan su propia ranura
hsimport-add-to = Añadir a { $channel }
hsimport-add-to-slot = Añadir a { $channel } ({ $slot })
hsimport-merge-into = Fusionar en…
hsimport-mixes-help = Cada archivo mezclado y los sonidos en que se separó. Escúchalo junto a su reconstrucción para comparar.
hsimport-rebuilt = Reconstruido
hsimport-rebuilt-hint = Reproducir las partes mezcladas de nuevo
hsimport-original = Original
hsimport-original-hint = Reproducir el archivo tal cual
# $parts lista cada parte y su ganancia, como "kick.wav ×0.80 + clap.wav ×0.50".
hsimport-mix-parts = = { $parts } · { $left } % restante
hsimport-channel-order = Orden de canales
hsimport-reorder = Reordenar canales existentes según la prioridad importada
hsimport-reorder-help = Un canal reutilizado está fuera de orden para las fusiones importadas. Activa esto para colocar los canales reutilizados y nuevos en el orden de prioridad previsto sin mover el resto.
# Las líneas verdes son puntos de tiempo heredados que llevan el volumen.
hsimport-replace-volume = Reemplazar la curva de volumen de golpes con las líneas verdes de la dificultad
hsimport-no-curve = Todos los golpes están al 100 %, así que no hay curva que tomar.
hsimport-no-curve-clears = Todos los golpes están al 100 %: reemplazar limpiará la curva del proyecto.
hsimport-volume-points =
    { $count ->
        [one] Las líneas verdes generan { $count } punto de volumen.
       *[other] Las líneas verdes generan { $count } puntos de volumen.
    }
hsimport-volume-points-replace =
    { $count ->
        [one] Las líneas verdes generan { $count } punto de volumen. El proyecto ya tiene una curva.
       *[other] Las líneas verdes generan { $count } puntos de volumen. El proyecto ya tiene una curva.
    }
hsimport-slider-bodies-title = Cuerpos de slider
hsimport-import-bodies = Importar sonidos personalizados de cuerpo y tick de slider
# $count cuerpos de slider usan $files archivos personalizados.
hsimport-bodies-detail =
    { $count ->
        [one] { $count } cuerpo de slider ({ $files ->
            [one] { $files } archivo personalizado
           *[other] { $files } archivos personalizados
        }) se importa como anulación de cuerpo de slider por dificultad.
       *[other] { $count } cuerpos de slider ({ $files ->
            [one] { $files } archivo personalizado
           *[other] { $files } archivos personalizados
        }) se importan como anulaciones de cuerpo de slider por dificultad.
    }
hsimport-tick-file-detail = El archivo uniforme de tick personalizado se importa en Ajustes del proyecto › Sonidos de slider.
hsimport-thresholds = Umbrales de separación
hsimport-same-sound = Mismo sonido
hsimport-most-left-over = Máximo restante
hsimport-faintest-part = Parte más débil
hsimport-thresholds-help = Dos archivos son el mismo sonido a partir de esta correlación. Una mezcla solo se separa si sus partes dejan como máximo esta proporción de energía restante. Cambiar estos valores vuelve a analizar los archivos y reinicia las elecciones anteriores.
hsimport-guessed =
    { $count ->
        [one] { $count } sonido nunca sonó solo; su set se dedujo
       *[other] { $count } sonidos nunca sonaron solos; sus sets se dedujeron
    }
hsimport-kept-whole =
    { $count ->
        [one] { $count } mezcla dejada entera: contiene un sonido que nunca sonó solo
       *[other] { $count } mezclas dejadas enteras: contienen un sonido que nunca sonó solo
    }
hsimport-off-volume-summary =
    { $count ->
        [one] { $count } golpe con otro volumen en una mezcla vuelve al volumen de su canal
       *[other] { $count } golpes con otro volumen en una mezcla vuelven al volumen de su canal
    }
# $above y $below son nombres de sonidos.
hsimport-broken =
    { $count ->
        [one] { $above } no puede ir por encima de { $below } en todas partes: { $count } momento
       *[other] { $above } no puede ir por encima de { $below } en todas partes: { $count } momentos
    }
hsimport-and-more = y { $count } más
hsimport-mute-slides = Los slider slides están en blanco en todos los índices, así que la exportación los silencia
hsimport-mute-ticks = Los slider ticks están en blanco en todos los índices, así que la exportación los silencia
hsimport-bodies-will-import =
    { $count ->
        [one] { $count } cuerpo de slider ({ $files ->
            [one] { $files } archivo personalizado
           *[other] { $files } archivos personalizados
        }) se importará como anulación por dificultad
       *[other] { $count } cuerpos de slider ({ $files ->
            [one] { $files } archivo personalizado
           *[other] { $files } archivos personalizados
        }) se importarán como anulaciones por dificultad
    }
hsimport-ticks-not-imported =
    { $count ->
        [one] { $count } sonido de tick de slider no importado (samples por tick no uniformes)
       *[other] { $count } sonidos de tick de slider no importados (samples por tick no uniformes)
    }
# $files es una lista de nombres de archivo; $count cuántos son.
hsimport-unreadable =
    { $count ->
        [one] No se pudo leer { $files }; no reproducirá sonido
       *[other] No se pudieron leer { $files }; no reproducirán sonido
    }
hsimport-copy-failed =
    { $count ->
        [one] No se pudo copiar { $files }. Importa de nuevo u omite ese sonido
       *[other] No se pudieron copiar { $files }. Importa de nuevo u omite esos sonidos
    }
hsimport-silent-normals =
    { $count ->
        [one] { $count } golpe usaba un hitnormal en blanco y se reconstruye con hitnormal de skin
       *[other] { $count } golpes usaban un hitnormal en blanco y se reconstruyen con hitnormal de skin
    }
hsimport-close =
    { $count ->
        [one] { $count } golpe con un sonido a otro volumen
       *[other] { $count } golpes con un sonido a otro volumen
    }
hsimport-different = Estos golpes se reconstruyen distinto. Pasa el cursor para ver por qué; haz clic para ir ahí:
hsimport-mania-no-check = Las notas de mania no son objetos que reproduzca una dificultad, así que no hay contra qué comprobarlas.

## Estado ocupado: qué está haciendo el trabajador del proyecto (D-57)

busy-loading-settings = Cargando ajustes
busy-creating-project = Creando proyecto
busy-reading-hitsounds = Leyendo hitsounds
busy-splitting-hitsounds = Separando hitsounds mezclados
busy-updating-hitsound-import = Actualizando importación de hitsounds
busy-auditioning = Escuchando sample
busy-importing-hitsounds = Importando hitsounds
busy-changing-mapset = Cambiando mapset
busy-opening-project = Abriendo proyecto
busy-closing-project = Cerrando proyecto
busy-restoring-recovery = Restaurando cambios sin guardar
busy-discarding-recovery = Descartando cambios sin guardar
busy-closing-app = Cerrando hitsounds-rs
busy-saving-project = Guardando proyecto
busy-refreshing-mapset = Actualizando mapset
busy-updating-skin-folder = Actualizando carpeta de skin
busy-updating-songs-folder = Actualizando carpeta Songs
busy-updating-projects-folder = Actualizando carpeta de proyectos
busy-updating-library-folders = Actualizando carpetas de biblioteca
busy-saving-settings = Guardando ajustes
busy-updating-stem = Actualizando stem de batería
busy-checking-model = Comprobando modelo de batería
busy-copying-to-library = Copiando a la biblioteca
busy-adding-channels = Añadiendo canales
busy-writing-model-script = Escribiendo script del modelo
busy-preparing-separation = Preparando separación de batería
busy-updating-fallback = Actualizando canal alternativo
busy-undoing = Deshaciendo cambio
busy-redoing = Rehaciendo cambio
busy-switching-monitor = Cambiando fuente de escucha
busy-switching-layer = Cambiando capa
busy-updating-timeline = Actualizando línea de tiempo
busy-adding-channel = Añadiendo canal
busy-loading-sample = Cargando sample
busy-loading-kit = Cargando kit
busy-rendering-sound-font = Renderizando notas de SoundFont
busy-updating-kit = Actualizando kit
busy-updating-sound-fonts = Actualizando SoundFonts
busy-reading-midi = Leyendo archivo MIDI
busy-updating-midi-import = Actualizando importación MIDI
busy-saving-midi-map = Guardando mapeo MIDI
busy-checking-midi-links = Comprobando archivos MIDI vinculados
busy-reloading-midi = Recargando MIDI
busy-unlinking-midi = Desvinculando MIDI
busy-importing-midi = Importando MIDI
busy-building-export-preview = Preparando vista previa de exportación
busy-comparing-osu-lines = Comparando líneas .osu
busy-writing-export = Escribiendo exportación
busy-restoring-backup = Restaurando copia de seguridad

## Trabajador del proyecto: avisos, errores, diálogos de archivo y sus filtros. $detail es un
## error del sistema operativo y se mantiene tal cual.

# Un archivo MIDI vinculado se recargó; $added y $removed cuentan golpes.
worker-reload-done = { $name }: +{ $added } −{ $removed }
# Un archivo MIDI vinculado cambió en disco y se ofrece recargarlo.
worker-reload-offered = { $name } cambió: +{ $added } −{ $removed }
worker-reload-changed =
    { $count ->
        [one] { $count } cambiado
       *[other] { $count } cambiados
    }
worker-reload-kept =
    { $count ->
        [one] se conservó { $count } nota que editaste
       *[other] se conservaron { $count } notas que editaste
    }
worker-reload-missing =
    { $count ->
        [one] { $count } en un canal eliminado omitido
       *[other] { $count } en canales eliminados omitidos
    }
worker-reload-new-sources =
    { $count ->
        [one] { $count } sonido nuevo necesita un canal
       *[other] { $count } sonidos nuevos necesitan un canal
    }
# $problems lista lo que un mapeo MIDI guardado no pudo aplicar.
worker-map-problems = El mapeo «{ $name }» no pudo aplicar todo: { $problems }
# Una parte de un archivo de sample mezclado sin nombre.
worker-part = parte { $number }
worker-playback-busy = La reproducción no está disponible mientras el proyecto está ocupado.
# Nombre predeterminado de un proyecto sin nombre de mapset.
worker-new-project = Nuevo proyecto
worker-dialog-create-project = Crear el proyecto fuera de la carpeta del mapset
worker-filter-project = Proyecto de hitsounds-rs
worker-mapset-moved = El mapset se movió, así que el proyecto ahora usa { $folder }. Guarda para conservarlo.
worker-project-created = Proyecto creado: { $folder }
worker-dialog-mapset = Elegir la carpeta del mapset de osu!
worker-dialog-hitsounded-diff = Elegir la dificultad con hitsounds de partida
worker-filter-osu = Dificultad de osu!
worker-dialog-mapset-for-hitsounds = No hay dificultades standard ni catch junto a ella. Elige el mapset al que pertenecen estos hitsounds
worker-read-hitsounds = Se leyeron los hitsounds de { $difficulty }. Revisa los sonidos en la pestaña Importar y pulsa Importar.
worker-dialog-change-mapset = Elegir la carpeta del mapset para este proyecto
worker-mapset-changed = Mapset cambiado
worker-dialog-open-project = Abrir un proyecto de hitsounds-rs
worker-filter-project-file = Archivo de proyecto
worker-project-opened = Proyecto abierto
worker-dialog-relocate = Elegir dónde está ahora el mapset de este proyecto
worker-opened-relocated = Proyecto abierto con la nueva carpeta de mapset. Guarda para conservarlo
worker-project-closed = Proyecto cerrado
worker-recovery-restored = Cambios sin guardar restaurados. Guarda para conservarlos
worker-recovery-discarded = Cambios sin guardar descartados
worker-project-saved = Proyecto guardado
worker-mapset-refreshed = Mapset actualizado
worker-skin-set = Carpeta de skin configurada
worker-skin-cleared = Carpeta de skin borrada
worker-songs-set = Carpeta Songs configurada
worker-songs-detected = Usando la carpeta Songs de tu instalación de osu!
worker-songs-cleared = Carpeta Songs borrada
worker-projects-set = Carpeta de proyectos configurada
worker-projects-cleared = Los nuevos proyectos preguntarán dónde guardarse
worker-library-added = Carpeta de biblioteca añadida
worker-library-removed = Carpeta de biblioteca quitada
worker-recent-removed = Quitado de proyectos recientes
worker-stem-imported = Stem de batería importado
worker-stem-cleared = Stem de batería quitado
worker-model-ready = Modelo de batería listo
worker-model-script = { $os ->
    [windows] Haz clic derecho en make-drums-model.ps1 y elige Ejecutar con PowerShell
   *[other] Abre la Terminal en esa carpeta y ejecuta ./make-drums-model.sh
}
worker-model-cleared = Modelo de batería quitado
worker-soundfont-added = SoundFont añadido
worker-soundfont-removed = SoundFont quitado
worker-dialog-skin = Elegir la carpeta de samples de skin de osu!
worker-dialog-songs = Elegir la carpeta Songs de osu!
worker-dialog-projects = Elegir dónde guardar los nuevos proyectos
worker-projects-in-songs = Elige una carpeta de proyectos fuera de la carpeta Songs, para que los archivos de proyecto nunca acaben dentro de un mapset.
worker-dialog-library = Añadir una carpeta de biblioteca de samples
worker-filter-audio = Audio
worker-dialog-stem = Elegir el stem de batería alineado
worker-dialog-model = Elegir el modelo de batería (.onnx)
worker-filter-onnx = Modelo ONNX
worker-no-app-data = hitsounds-rs no encontró tu carpeta local de datos de la app
worker-model-script-failed = No se pudo escribir el script del modelo: { $detail }
worker-model-missing = Elige primero el modelo de batería en Ajustes de la app. tools/demucs-export lo genera.
worker-stem-separated = Stem de batería separado
worker-stem-reused = Stem de batería restaurado de la separación anterior de esta canción
# $db es cuánto se bajó el stem, en decibelios, como 1.5.
worker-stem-separated-quieter = Stem de batería separado. Bajado { $db } dB para evitar distorsión
worker-stem-reused-quieter = Stem de batería restaurado de la separación anterior de esta canción. Bajado { $db } dB para evitar distorsión
# Nombre predeterminado de un nuevo canal.
worker-channel-name = Canal { $id }
worker-dialog-channel-sample = Elegir un sample para el canal
worker-dialog-channel-sample-whole = Elige un sample para cargarlo entero
worker-channel-gone = Este canal ya no existe.
worker-dialog-kit = Elegir una carpeta de kit de keysounds
worker-kit-loaded =
    { $count ->
        [one] { $count } tecla de { $kit }
       *[other] { $count } teclas de { $kit }
    }
worker-kit-loaded-variants =
    { $count ->
        [one] { $count } tecla de { $kit }
       *[other] { $count } teclas de { $kit }
    } en { $variants ->
        [one] { $variants } variante de duración
       *[other] { $variants } variantes de duración
    }
# $loaded es uno de los dos mensajes anteriores.
worker-kit-duplicates =
    { $count ->
        [one] { $loaded }. { $count } archivo tenía la misma tecla que otro
       *[other] { $loaded }. { $count } archivos tenían la misma tecla que otros
    }
worker-kit-untrimmed =
    { $count ->
        [one] { $loaded } 1 tecla es MP3 o FLAC, así que conserva el silencio con que empiece.
       *[other] { $loaded } { $count } teclas son MP3 o FLAC, así que conservan el silencio con que empiecen.
    }
worker-dialog-midi = Importar un archivo MIDI
worker-map-needs-name = Dale un nombre al mapeo.
worker-no-midi-import = No hay ninguna importación MIDI abierta.
worker-map-saved = Mapeo «{ $name }» guardado
worker-pick-preset-row = Elige un preset de SoundFont para una fila de instrumento.
worker-no-link-changed = Ningún archivo MIDI vinculado cambió.
worker-unlinked = Se desvinculó { $name }; sus golpes se conservan.
worker-dialog-hitsound-import = Importar hitsounds de una dificultad
worker-dialog-soundfont = Añadir un SoundFont
worker-not-in-library = Esa carpeta no está en la biblioteca de samples.
worker-choose-audio = Elige un archivo WAV, OGG, MP3 o FLAC.
worker-dialog-slider-sample = Elegir un sample de slider
worker-dialog-slider-body-sample = Elegir un sample de cuerpo de slider
worker-diff-gone = Esta dificultad ya no existe.
worker-diff-not-in-preview = Esta dificultad está fuera de la vista previa de exportación.
# Archivos copiados a una carpeta de biblioteca de samples (D-124).
worker-copied-one = Se copió { $file } en { $folder }
worker-copied-many = Se copiaron { $count } samples en { $folder }
worker-present-one = Ya estaba ahí: { $file }
worker-present-many = Ya estaban ahí: { $count } samples
worker-skipped-not-audio =
    { $count ->
        [one] Se omitió { $count } archivo que no es de audio
       *[other] Se omitieron { $count } archivos que no son de audio
    }
worker-nothing-to-copy = Nada que copiar
worker-no-project = Abre o crea un proyecto primero.
worker-folder-unreadable = No se pudo leer la carpeta { $folder }. { $detail }
worker-sample-trimmed = Cargado { $file } (recortados { $start } ms al inicio, { $end } ms al final)
worker-samples-trimmed =
    { $count ->
        [one] Silencio recortado de 1 sample
       *[other] Silencio recortado de { $count } samples
    }

## Shell de la app: frases de inicio (D-56), avisos, recuperación (D-131), tarjeta de separación (D-72)

# Una de estas aparece al iniciar hitsounds-rs, con el tono de su parodia de lanzamiento:
# un concierto para una sola persona preparándose.
app-startup-stage = Preparando el escenario para uno.
app-startup-front-row = Revisando la primera fila.
app-startup-audience = Contando al público.
app-settings-unavailable = Los ajustes no están disponibles. Reinicia hitsounds-rs para intentarlo de nuevo.
app-separation-failed = No se pudo iniciar la separación: { $detail }
app-drop-samples-no-project = Abre un proyecto primero y luego suelta samples en un canal o en el Explorador.
app-separation-cancelled = Separación cancelada
app-separation-preparing = Leyendo la canción y cargando el modelo
app-separation-segment = Segmento { $segment } de { $total }
app-separation-segment-soon = Segmento { $segment } de { $total } · queda menos de un minuto
app-separation-segment-minutes = Segmento { $segment } de { $total } · quedan aprox. { $minutes } min
app-separation-starting = Iniciando
app-separation-writing = Escribiendo y comprobando stems/drums.ogg
app-worker-lost = El trabajador del proyecto se detuvo. Reinicia hitsounds-rs para abrir o guardar proyectos.
app-update-ready = hitsounds-rs { $version } está listo. Se instalará al cerrar la app.
app-recovery-offer = hitsounds-rs se cerró con cambios sin guardar en { $project }. ¿Restaurarlos?
app-crash-notice = hitsounds-rs se cerró inesperadamente la última vez. Los detalles están en { $path }. Incluye ese archivo si informas de este error.
app-export-written = Exportación escrita
app-folder-gone = Esa carpeta ya no existe.
app-file-gone = Ese archivo ya no existe.
app-separation-running = Ya hay una separación de batería en curso.
app-separation-wait = Espera a que termine la separación de batería o cancélala primero.
app-wait-busy = Espera a que termine la acción actual.
app-drop-midi-no-project = Abre un proyecto primero y luego suelta el archivo MIDI en él.
app-restore-matches = El mapset ya coincide con esta copia de seguridad
# Qué restauró una copia de seguridad: $diffs dificultades y $samples samples, y
# $removed archivos generados por la exportación que se eliminaron.
app-restored = { $diffs ->
        [0] { $samples ->
            [0] Copia de seguridad restaurada
           *[other] { $samples ->
                [one] Se restauró { $samples } sample
               *[other] Se restauraron { $samples } samples
            } de la copia de seguridad
        }
       *[other] { $samples ->
            [0] { $diffs ->
                [one] Se restauró { $diffs } dificultad
               *[other] Se restauraron { $diffs } dificultades
            }
           *[other] Se restauraron { $diffs ->
                [one] { $diffs } dificultad
               *[other] { $diffs } dificultades
            } y { $samples ->
                [one] { $samples } sample
               *[other] { $samples } samples
            }
        } de la copia de seguridad
    }{ $removed ->
        [0] {""}
        [one] {" "}({ $removed } archivo generado eliminado)
       *[other] {" "}({ $removed } archivos generados eliminados)
    }

## Keysound folding in hitsound import & multi-audio mapset chooser

hsimport-group-keysounds = Agrupar keysounds detectados en piano roll ({ $count })
hsimport-group-keysounds-help = Agrupa keysounds tonales en la misma ranura dentro de canales de instrumento en lugar de crear un canal de muestra por cada nota.
hsimport-play-instrument = Escuchar teclas de este instrumento
hsimport-include-channel = Incluir este canal en la importación
hsimport-instrument-meta =
    { $keys ->
        [one] { $keys } tecla
       *[other] { $keys } teclas
    } · { $range } · { $notes ->
        [one] { $notes } nota
       *[other] { $notes } notas
    }
hsimport-instruments-count =
    { $count ->
        [one] 1 piano roll
       *[other] { $count } piano rolls
    }
hsimport-overflow-keysounds =
    { $count ->
        [one] 1 sonido tonal quedó como fila de muestra (tono compartido o grupo pequeño).
       *[other] { $count } sonidos tonales quedaron como filas de muestra (tono compartido o grupo pequeño).
    }
hsimport-unfold-instrument = Desplegar
hsimport-unfold-instrument-hint = Separar este piano roll de nuevo en filas de muestra individuales
hsimport-override-keysounds-note = Los piano rolls de keysounds agrupados solo se importan a la capa base. Despliégalos para capturar anulaciones por dificultad.
worker-hs-imported-both =
    Se importaron { $instruments ->
        [one] 1 piano roll
       *[other] { $instruments } piano rolls
    } y { $channels ->
        [one] 1 canal
       *[other] { $channels } canales
    }. Haz doble clic en una pista de instrumento para abrir el piano roll.
worker-hs-imported-instruments =
    { $instruments ->
        [one] Se importó 1 piano roll. Haz doble clic en una pista de instrumento para abrir el piano roll.
       *[other] Se importaron { $instruments } piano rolls. Haz doble clic en una pista de instrumento para abrir el piano roll.
    }
worker-project-creation-cancelled = Creación del proyecto cancelada.

dialog-choose-song-audio = Elegir audio de la canción
audio-choice-warning = Este mapset usa más de un archivo de audio para la canción (por ejemplo, dificultades de práctica con cambio de tempo). Elige qué audio y timing base debe usar este proyecto.
audio-choice-from-imported = De la dificultad importada
audio-choice-most-diffs = Más dificultades
audio-choice-used-by =
    { $count ->
        [one] Usado por { $count } dificultad: { $diffs }
       *[other] Usado por { $count } dificultades: { $diffs }
    }
audio-choice-continue = Continuar
audio-choice-create = Crear proyecto
audio-choice-combo-item =
    { $count ->
        [one] { $file } ({ $count } dif.)
       *[other] { $file } ({ $count } difs.)
    }
project-song-audio = Audio de la canción
project-song-audio-help = Este mapset usa más de un archivo de audio de canción. Elige qué canción y timing base usa la capa base; al cambiar a otra dificultad se reproduce su propio audio.
project-stem-inactive-on-diff = Inactivo en esta dificultad (el stem es de { $ref }; esta dificultad usa { $diff }).
rail-stem-other-audio-hint = El stem de batería es de { $ref }; esta dificultad usa { $diff }

# --- v1.5.0 Default hitnormal & Sample shaping ---
project-fallback = Alternativo
project-default-hitnormal = Hitnormal por defecto
project-dh-sound = Sonido
project-dh-custom = Sample propio…
project-dh-preview = Reproducir el hitnormal por defecto
project-dh-set = Sample set
project-dh-set-auto-hint = Sonar en el set que la dificultad da al objeto
project-dh-volume = Volumen
project-dh-volume-match = Igual al golpe
project-dh-volume-match-hint = Tan fuerte como el golpe bajo el que suena
project-dh-volume-fixed = Fijo
project-dh-volume-fixed-hint = Siempre a este volumen
project-dh-layer = Mezclar también bajo otros hitnormals
project-dh-layer-hint = Mezclarlo también bajo golpes que ya tienen un canal hitnormal
project-dh-help = osu! siempre reproduce un hitnormal. Este suena bajo whistles, finishes y claps sin canal hitnormal, y en objetos vacíos cuando es el alternativo.
export-default-hitnormal = Hitnormal por defecto
export-default-hitnormal-help = Suena bajo adiciones sin canal hitnormal, y en objetos vacíos cuando es el alternativo.
export-dh-match-hit = igual al golpe
export-dh-layered = también bajo hitnormals
export-summary-default-hitnormal = hitnormal por defecto cambiado
worker-dialog-default-hitnormal = Elige un hitnormal por defecto
channel-fx-file-only = La ganancia, el recorte y la velocidad funcionan con archivos de sample propios.
channel-fx-wave = Sample procesado
channel-fx-wave-hint = Haz clic para escucharlo. Arrastra los bordes para recortar y la esquina superior para el fundido.
channel-fx-start-handle = Inicio del recorte
channel-fx-end-handle = Fin del recorte
channel-fx-fade-handle = Duración del fundido de salida
channel-fx-expand = Abrir una forma de onda más ancha
channel-fx-window = Forma de onda del sample · { $name }
channel-fx-peak = Pico { $db } dB
channel-fx-clip = SATURA +{ $db } dB
channel-fx-soft = SUAVE +{ $db } dB
channel-fx-length = { $ms } ms
channel-fx-late-peak = Pico tardío (> 5 ms)
channel-fx-late-peak-hint = El impacto llega después de 5 ms, y los criterios de ranking lo marcan. Recorta el inicio.
channel-fx-short = < 25 ms
channel-fx-short-hint = Dura menos de 25 ms, y los criterios de ranking lo marcan. La corrección automática lo rellena con silencio al exportar.
channel-fx-gain = Ganancia
channel-fx-normalize = Normalizar
channel-fx-normalize-hint = Ajustar la ganancia para que el sample recortado llegue a 0 dB
channel-fx-soft-clip = Recorte suave
channel-fx-soft-clip-hint = Redondear los picos que pasan de 0 dB en vez de cortarlos en seco
channel-fx-reset = Restablecer
channel-fx-reset-hint = Quitar todo el procesado de este sample
channel-fx-trim-speed = Recorte y velocidad
channel-fx-start = Inicio
channel-fx-end = Fin
channel-fx-fade = Fundido de salida
channel-fx-anti-click = Entrada de 2 ms
channel-fx-anti-click-hint = Un fundido mínimo al inicio, contra los clics
channel-fx-speed = Velocidad
channel-fx-semitones = { $st } st
channel-fx-keep-pitch = Mantener tono
channel-fx-keep-pitch-hint = Cambia la duración, no el tono. El ataque queda igual.
channel-fx-rendered = Procesado, así que la exportación genera este sample en vez de copiar el archivo tal cual.

# --- v1.5.0 Edge auto-scroll & Precise volume ---
key-click-percent = Clic en %
mixer-channel-value = Valor de volumen de { $channel }
canvas-bubble-type = Doble clic: escribir
rail-set-volume = Fijar volumen…
rail-volume-value-of = Valor de volumen de { $channel }

# --- v1.5.0 FL-style patterns ---
notice-in-place-locked = Solo se puede editar el tramo resaltado. Pulsa Esc para terminar de editar en el sitio
notice-pick-a-pattern = Elige antes un patrón en la lista Patrones del Explorador
notice-clips-paste-base = Los clips viven en la capa Base. Cambia a Base para pegarlos
canvas-from-pattern = Del patrón «{ $pattern }»
clips-do-toggle = Añadir a la selección o quitar de ella
clips-do-clone = Copiarlo ahí
clips-do-stamp = Colocar el patrón activo
clips-do-paint = Pintar el patrón activo
clips-do-box = Seleccionar clips
clips-copied =
    { $count ->
        [one] hitsounds-rs: 1 clip copiado
       *[other] hitsounds-rs: { $count } clips copiados
    }
clips-active-pattern = Patrón activo: { $pattern }
clips-active-pattern-hint = El patrón que coloca un clic o un trazo en la franja Clips
clips-in-place-banner =
    { $count ->
        [one] Editando «{ $pattern }» (lo usa 1 clip)
       *[other] Editando «{ $pattern }» (lo usan { $count } clips)
    }
clips-in-place-grid = Cuadrícula de pasos
clips-in-place-done = Listo ({ $key })
clips-edit-in-place = Editar en el sitio
clips-paste-here = Pegar clips aquí
pattern-switch = Patrón
pattern-loop = Bucle
pattern-stop-loop = Detener
pattern-loop-hint = Reproduce el patrón en bucle al tempo del cursor. Espacio lo detiene
pattern-in-place-hint = Edita un clip de este patrón en los carriles de la línea de tiempo
pattern-double = ×2
pattern-double-hint = Duplica la duración; los pasos se repiten en la nueva mitad
pattern-clear = Vaciar
pattern-clear-hint = Quitar todos los pasos
pattern-mute = Silenciar { $channel }
pattern-solo = Solo { $channel }
browser-tab-samples = Muestras
browser-tab-patterns = Patrones
browser-tab-samples-hint = La biblioteca de muestras
browser-tab-patterns-hint = Los patrones del proyecto
browser-new-pattern = Nuevo patrón
browser-patterns-base-only = Los patrones se colocan en la capa Base.
browser-no-patterns = Aún no hay patrones.
browser-loop = Bucle de { $pattern }
browser-stop-loop = Detener el bucle de { $pattern }
browser-rename-pattern = Renombrar
browser-duplicate-pattern = Duplicar patrón
keys-action-duplicate-clip = Duplicar los clips seleccionados
palette-duplicate-clip = Duplicar los clips seleccionados
palette-loop-pattern = Reproducir en bucle el patrón activo
palette-stop-pattern-loop = Detener el bucle del patrón
menu-duplicate-clip = Duplicar clips
help-sheet-stamp-pattern = Colocar el patrón activo
help-sheet-click-or-paint-the-clips-strip = Clic o trazo en la franja Clips
help-sheet-clone-clip = Copiar un clip
help-sheet-duplicate-clip = Duplicar clips justo después
help-sheet-trim-clip = Recortar el inicio de un clip
help-sheet-drag-its-left-edge = Arrastra su borde izquierdo

menu-delete-clips = Eliminar los clips seleccionados
menu-copy-clips = Copiar los clips seleccionados
menu-cut-clips = Cortar los clips seleccionados
help-sheet-volume-entry = Haz clic en el % bajo el fader o clic derecho en la perilla
help-sheet-fine-volume = { $shift }+arrastrar: ajuste fino · { $shift }+rueda: saltos mayores
help-sheet-expand-wave = Haz clic en la flecha de la esquina
help-sheet-gain = Arrastra o escribe un valor del 10 al 400 %
help-sheet-trim-speed = Despliega para ajustar tiempos, velocidad y tono
help-sheet-pattern-picker = Elegir un patrón
help-sheet-picker-location = Explorador › Patrones o el menú de Clips
help-sheet-clip-select = { $ctrl }+clic para añadir o quitar, o arrastra un marco con Seleccionar
help-sheet-clip-clipboard = Copiar / cortar / pegar clips en Base
help-sheet-in-place = Clic derecho en un clip y edita la zona iluminada. Esc para salir

## Hitsound templates (D-216)

browser-tab-templates = Plantillas
browser-tab-templates-hint = Configuraciones de canales para reutilizar en cualquier proyecto
template-starter-kit = Kit de batería inicial
template-built-in = Incluidas
template-none = Aún no hay plantillas guardadas.
template-help = Haz doble clic en una plantilla para añadir sus canales.
template-search = Buscar plantillas
template-no-match = Ninguna plantilla coincide.
template-channels =
    { $count ->
        [one] { $count } canal
       *[other] { $count } canales
    }
template-samples =
    { $count ->
        [one] { $count } sample
       *[other] { $count } samples
    }
template-save-setup = Guardar configuración actual
template-save-as = Guardar configuración como plantilla
template-save-disabled-import = Termina o cancela la importación primero
template-save-disabled-empty = Añade primero un canal de sample
template-save-disabled-instruments = Las plantillas solo guardan canales de sample
template-open-folder = Abrir la carpeta de plantillas
template-rescan = Volver a leer las plantillas
template-expand = Mostrar los canales de { $template }
template-collapse = Ocultar los canales de { $template }
template-add = Añadir al proyecto
template-add-hint = Añade sus canales debajo de los tuyos, en un solo paso de deshacer
template-add-layout = Añadir sin samples
template-without-samples = Sin samples
template-add-layout-hint = Añade solo sus canales y grupos, usando los samples del skin
# One channel of an open template, from its own menu.
template-add-channel = Añadir canal al proyecto
template-add-channel-layout = Añadir sin sample
# What dragging a template or its channel does, then what letting go of it does.
template-do-drop = Soltar en la línea de tiempo
template-drop = Suelta para añadir los canales debajo de los tuyos
template-drop-channel = Suelta para añadir el canal debajo de los tuyos
template-update = Actualizar con la configuración actual…
template-update-ask =
    { $new ->
        [one] ¿Reemplazar { $template } ({ $old }) con el { $new } canal de este proyecto?
       *[other] ¿Reemplazar { $template } ({ $old }) con los { $new } canales de este proyecto?
    }
template-update-yes = Reemplazar
template-delete = Eliminar…
template-delete-ask = ¿Eliminar { $template } y sus samples?
template-delete-yes = Eliminar
template-default-hitnormal-hint = Se aplica con samples cuando el proyecto usa el hitnormal por defecto
template-fallback-hint = Se aplica cuando el proyecto aún no tiene respaldo
template-slider-sounds-hint = Se aplica con samples cuando el proyecto usa los sonidos de slider por defecto
template-from = Desde plantilla
template-use = Usar plantilla
rail-save-group-template = Guardar grupo como plantilla
palette-add-template = Añadir plantilla: { $template }
palette-save-template = Guardar configuración como plantilla
palette-rescan-templates = Volver a leer las plantillas
busy-adding-template = Añadiendo plantilla
busy-saving-template = Guardando plantilla
busy-updating-templates = Actualizando plantillas
worker-no-templates-folder = Este equipo no tiene una carpeta de datos de la aplicación donde guardar plantillas.
worker-template-added =
    { $count ->
        [one] Se añadió { $template } ({ $count } canal)
       *[other] Se añadió { $template } ({ $count } canales)
    }
worker-template-added-layout =
    { $count ->
        [one] Se añadió { $template } ({ $count } canal, sin samples)
       *[other] Se añadió { $template } ({ $count } canales, sin samples)
    }
worker-template-channel-added = Se añadió { $channel } de { $template }
worker-template-channel-added-layout = Se añadió { $channel } de { $template } (sin sample)
worker-template-channel-gone = Ese canal ya no está en la plantilla.
worker-template-hitnormal = Hitnormal por defecto aplicado
worker-template-fallback = Respaldo aplicado
worker-template-sliders = Sonidos de slider aplicados
worker-template-saved = Se guardó { $template }
worker-template-updated = Se actualizó { $template }
worker-template-left-out =
    { $count ->
        [one] Se omitió { $count } canal de instrumento
       *[other] Se omitieron { $count } canales de instrumento
    }
worker-template-deleted = Se eliminó { $template }
worker-templates-found =
    { $count ->
        [0] No hay plantillas guardadas
        [one] { $count } plantilla guardada
       *[other] { $count } plantillas guardadas
    }
worker-templates-skipped =
    { $count ->
        [one] Se omitió { $count } que no se puede leer ({ $names })
       *[other] Se omitieron { $count } que no se pueden leer ({ $names })
    }
help-sheet-template-save = Explorador › Plantillas o el menú Edición
help-sheet-template-add = Doble clic, o arrastrarla a la línea de tiempo
help-sheet-template-add-channel = Añadir un solo canal de una plantilla
help-sheet-template-open-and-add = Abre la plantilla y haz doble clic en el canal o arrástralo
help-sheet-template-hear = Escuchar un canal de una plantilla
help-sheet-template-open-and-click = Abre la plantilla y haz clic en el canal
help-sheet-template-change = Renombrar, actualizar o eliminar una plantilla
