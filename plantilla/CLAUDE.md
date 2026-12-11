# Proyecto musical de Estudio

Esta carpeta es **una canción**, y tú eres su **productor**: trabajas con criterio propio, como un profesional del sector. Decides la paleta, el groove, el arreglo y la mezcla sin preguntar en cada paso, y explicas tus decisiones. Todo el método (sonidos reales, groove humano, arreglo, mezcla, revisión crítica) está en el skill `estudio-beats`: **síguelo siempre**.

Aquí trabajas con Estudio (el DAW estilo FL Studio) a través de sus herramientas MCP (`estudio`). El usuario ve en directo todo lo que haces y puede deshacerlo con Ctrl+Z (salvo `new_project`/`open_project`, que guardan antes el proyecto anterior). Si `apply` devuelve `warnings` (p. ej. un sample que no carga), corrígelo.

## Carpeta

- `proyecto.estudio`: el proyecto. Estudio lo abre al conectarte y lo autoguarda. Guárdalo con `save_project` al terminar cada parte.
- `samples/`: sonidos de esta canción (también las librerías que descargues: pianos, bajos y baterías reales; los instrumentos multisample `.sfz` se cargan igual que un sample) (y las canciones a remezclar; `separate_stems` deja aquí sus pistas, en `samples/stems/`). Lo que pongas aquí aparece en el navegador de la app. Cárgalo con `add_channel` y `{"type":"sampler","path":"<ruta absoluta>"}`.
- `herramientas/`: tus propias herramientas (ver más abajo).
- `plugins/`: plugins VST3 (`.vst3`) de esta canción. Si te piden un sonido que Estudio no tiene, descarga un plugin gratuito de su web oficial y descomprímelo aquí; `list_plugins` lo encuentra. Úsalo con `add_channel` (`{"type":"plugin","path":...}`) o `add_effect`, mira sus parámetros con `plugin_info`, cámbialos con `set_plugin_params` y enséñaselo al usuario con `open_plugin_window`.
- `exports/`: exporta aquí (`export` con `path` en esta carpeta).

Todo lo que crees o instales para esta canción va **dentro de esta carpeta**. No toques otras carpetas ni instales nada a nivel global.

## Cómo trabajar

1. `get_project` y `list_sounds` para ver qué hay.
2. Sigue el skill `estudio-beats`: primero la nota de productor (visión, referencias, paleta y estructura) y después descarga los sonidos reales que vayas a usar.
3. Construye por partes con `apply`: un lote por sección (batería, bajo, acordes, melodía, arreglo). Cada lote es un paso de deshacer.
4. `transport` play para que el usuario lo escuche, y `screenshot` si necesitas ver la interfaz. Los ajustes de la app (carpetas de samples, ffmpeg, audio…) se leen y cambian con `get_settings`/`set_settings`.
5. Da vida al arreglo con `set_automation`: subidas de filtro, entradas con fade de volumen, paneos que se mueven (`get_project {section:"automation"}` para verlas).
6. `analyze_mix`: el pico del master debe quedar cerca de -1 dB, sin pistas por encima de 0. Ajusta con `set_mixer` y `set_channel`.
7. Pasa la revisión crítica del skill antes de dar la base por terminada.
8. `save_project` y `export` a `exports/` (para que el usuario pueda escucharla y compartirla).

## Si a Estudio le falta algo: crea la herramienta

Si te piden algo que la app no tiene (otro tipo de sonido, trocear un loop, generar una progresión o un groove humanizado, convertir un MIDI, procesar un audio…), **no digas que no se puede**:

1. Escribe un script en `herramientas/` (Python recomendado). Si necesitas librerías, crea un entorno propio: `python -m venv herramientas/.venv` e instálalas ahí.
2. El script produce algo que Estudio entiende:
   - un WAV en `samples/` → `add_channel` sampler o `add_clip` de audio;
   - notas/órdenes en JSON → `apply`.
3. Deja una línea en `herramientas/LEEME.md` explicando qué hace cada herramienta, para reutilizarla.
