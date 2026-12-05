# Estudio Música IA: diseño

## Intención

Un DAW de escritorio estilo FL Studio, escrito en Rust, que el usuario usa a mano
como un FL normal y que Claude Code puede controlar al 100% desde cualquier
sesión. Objetivo final: pedirle a Claude "hazme un beat boom bap", "pásame esta
canción a trap" y que Claude lo construya dentro de la app mientras el usuario lo
ve y lo puede retocar.

## Objetivos

- Look muy cercano a FL Studio (oscuro, denso, knobs, channel rack), con un toque
  propio pequeño.
- Todo lo que el usuario puede hacer, Claude también (y al revés).
- Rápido: UI fluida y audio sin cortes.
- Muy personalizable en Ajustes.
- Exportar WAV, MP3 y MP4.

## No-objetivos (por ahora)

- Cargar plugins VST/CLAP.
- Grabar audio o MIDI desde micro/teclado.
- macOS/Linux (no se bloquea, pero solo se prueba en Windows).

## Anti-objetivos (sería un fracaso aunque funcione)

- Que exista una acción en la UI que Claude no pueda hacer.
- Clics o cortes de audio al editar mientras suena.
- Que Claude tenga que "mirar la pantalla" para operar: opera por órdenes.

## Enfoques considerados

- **A. Rust puro: egui + cpal + MCP (elegido).** Todo Rust, widgets a medida
  fáciles (piano roll, knobs), muy rápido. Coste: más trabajo de pulido visual.
- B. Tauri (motor Rust + UI web): más fácil de embellecer, pero la UI no es Rust y
  rinde peor en vistas densas.
- C. Rust con iced: Rust puro y estructurado, pero los widgets a medida son más
  lentos de construir.

El usuario eligió A.

## Arquitectura

Un solo binario `estudio`:

- `estudio` abre la app (ventana egui).
- `estudio mcp` es un servidor MCP por stdio que Claude Code registra
  (`claude mcp add estudio -- estudio mcp`). Reenvía cada llamada a la app abierta
  por TCP local (`127.0.0.1`, puerto en Ajustes, JSON por línea). Si la app no
  está abierta, la lanza.

### Órdenes: la pieza central

- `enum Command` (serde, JSON etiquetado): `SetTempo`, `AddChannel`,
  `SetStep`, `AddNote`, `RemoveNote`, `PlaceClip`, `SetMixerParam`, `AddEffect`,
  `Play`, `Stop`, `Export`, `Undo`, etc.
- La UI **solo** cambia el proyecto emitiendo `Command`s. Claude emite los mismos.
  Un único `apply(&mut Project, Command)`.
- Deshacer: pila de copias de `Project` antes de cada orden que lo modifica
  (tope configurable). Claude puede mandar un lote de órdenes y cuenta como un
  único paso de deshacer.

### Proyecto (`Project`, guardado como JSON `.estudio`)

- Tempo, compás, swing.
- Canales (channel rack): instrumento + parámetros + pista de mezclador destino.
- Patrones: por canal, pasos (step sequencer) y notas (piano roll).
- Playlist: pistas con clips de patrón y clips de audio, en compases/ticks.
- Mezclador: pistas con volumen, pan, mute/solo y cadena de efectos; master.
- Automatización: fase 2.

### Motor de audio

- `cpal` para la salida. El hilo de audio recibe copias nuevas del proyecto por
  canal sin bloqueos; nunca espera a la UI.
- Una función `render(project, desde, frames) -> buffer` usada **igual** para
  sonar en directo y para exportar: lo exportado suena idéntico.
- Instrumentos integrados: sinte sustractivo (2 osciladores, ADSR, filtro),
  batería sintetizada (kick, snare, clap, hats, 808), sampler (WAV/MP3/FLAC vía
  `symphonia`).
- Efectos: EQ, compresor, reverb, delay, distorsión, filtro.
- Librería de sonidos inicial: presets generados + carpeta de samples del
  usuario que aparece en el navegador.

### Interfaz (estilo FL)

```
┌ Menú | Transporte ▶ ■ ● | BPM 140 | Patrón 1 ▾ | CPU | vúmetro master ┐
├ Navegador ─┬ Playlist (pistas × compases, clips de colores) ───────────┤
│ samples    │                                                            │
│ presets    │  [ventanas flotantes: Channel rack, Piano roll, Mezclador] │
│ proyectos  │                                                            │
└────────────┴────────────────────────────────────────────────────────────┘
```

Paleta gris oscura tipo FL; el toque propio es un color de acento distinto
(configurable) y algún detalle tipográfico. Barra de estado que muestra cuándo
Claude está ejecutando órdenes.

### Un proyecto = una carpeta (petición del usuario)

Cada canción vive en su propia carpeta y en su propia sesión de Claude Code, sin
mezclarse con otras. `estudio nuevo <carpeta>` crea:

```
<carpeta>/
  proyecto.estudio        el proyecto
  samples/                sonidos del proyecto (aparecen en el navegador)
  herramientas/           scripts que Claude crea cuando a la app le falta algo
  plugins/                reservado para plugins externos (fase VST)
  exports/                WAV/MP3/MP4 exportados
  CLAUDE.md               reglas para Claude en esta carpeta
  .mcp.json               conecta Claude Code con Estudio al abrir la carpeta
  .claude/skills/estudio-beats/SKILL.md   recetas por género
```

- Abrir Claude Code en esa carpeta = Claude conectado a esa canción. El puente
  MCP abre el `proyecto.estudio` de su carpeta (guardando antes el que hubiera
  abierto) y la app autoguarda en ese archivo.
- "Si la app no tiene la herramienta, créala": Claude escribe scripts en
  `herramientas/` (con su propio entorno, p. ej. `.venv` de Python) que generan
  sonidos, MIDI o cálculos, y carga el resultado con las órdenes (`sampler`,
  `add_notes`…). Todo queda dentro de la carpeta.
- Plugins VST/CLAP externos: fase propia (alojar plugins es un subsistema
  grande); se instalarán en `plugins/` de cada carpeta.

### Ajustes

Tema y colores (acento, fondo, colores de clip), escala de la UI y fuente,
dispositivo de audio y tamaño de buffer, atajos de teclado, BPM por defecto,
autoguardado, carpetas de samples, ruta de ffmpeg, puerto de conexión con
Claude. Guardados en un JSON en la carpeta de configuración del usuario.

### Herramientas MCP para Claude

- `get_project`: estado completo (o una parte) en JSON.
- `apply`: lista de órdenes, devuelve resultado/errores.
- `list_sounds`: instrumentos, presets y samples disponibles.
- `transport`: play/stop/posición.
- `export`: WAV/MP3/MP4 a una ruta.
- `analyze_mix`: niveles por pista y en master (picos, RMS) para que Claude
  "escuche" la mezcla en números.

Se incluye un skill de Claude Code (`.claude/skills/`) con recetas por género
(BPM, swing, patrones de batería, progresiones, sonidos típicos) para trap,
boom bap, jazz rap, breakbeat, R&B…

### Exportación

WAV con `hound`. MP3 y MP4 con ffmpeg (ya instalado en esta máquina); el MP4 es
el audio con una imagen fija o forma de onda.

## Fases

1. **Núcleo:** órdenes + proyecto + motor + channel rack + piano roll + playlist
   + mezclador + guardar/abrir + exportar + conexión MCP + skill de géneros.
2. **Pulido:** Ajustes completos, temas, atajos, automatización, más efectos y
   presets.
3. **Plugins externos:** alojar VST3/CLAP desde `plugins/` de cada carpeta.
4. **Inteligencia:** importar canción, detectar BPM y tonalidad, separar pistas
   (modelo tipo Demucs), remix por género.

## Decisiones tomadas por Claude (corregibles)

- Un solo binario con subcomando `mcp` en vez de dos programas.
- Deshacer con copias del proyecto (simple; si pesa demasiado, pasar a diffs).
- MP3/MP4 vía ffmpeg en lugar de codificador propio.
- Nombre provisional del binario: `estudio`.

## Para quien lo construya

Elegir crates concretos de egui (dock/ventanas), formato exacto de cada
`Command`, diseño interno de los DSP, y la estructura de módulos.
