<div align="center">

# 🎛️ Claude Studio

### Un DAW estilo FL Studio, escrito en Rust, que Claude Code controla al 100 %

*Tú haces música con el ratón. Claude la hace con órdenes. En la misma ventana, a la vez.*

[![Descargar para Windows](https://img.shields.io/badge/Descargar-Windows%20x64-3dd6a8?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/bonaquegar-sudo/Claude-Studio/releases/latest/download/estudio-windows-x64.zip)

![Rust](https://img.shields.io/badge/Rust-100%25-b7410e?style=flat-square&logo=rust)
![MCP](https://img.shields.io/badge/MCP-Claude%20Code-d97757?style=flat-square)
![Formatos](https://img.shields.io/badge/exporta-WAV%20·%20MP3%20·%20MP4-3dd6a8?style=flat-square)
![Plataforma](https://img.shields.io/badge/Windows-10%20%2F%2011-0078d4?style=flat-square)

<img src="docs/img/estudio.png" alt="Claude Studio: navegador, playlist y channel rack" width="900">

<table>
  <tr>
    <td align="center"><img src="docs/img/piano.jpg" width="440" alt="Piano roll con acordes de jazz"><br><sub><b>Piano roll</b> · acordes Dm9 – G13 – Cmaj9</sub></td>
    <td align="center"><img src="docs/img/mixer.jpg" width="440" alt="Mezclador con reverb y EQ en la pista Keys"><br><sub><b>Mezclador</b> · faders, mute/solo y efectos por pista</sub></td>
  </tr>
</table>

</div>

---

> **"Hazme un beat boom bap a 90 BPM con acordes de jazz."**
> Claude crea los canales, programa la batería, escribe los acordes en el piano roll, arregla la canción en la playlist, mezcla mirando los niveles y te la exporta a MP3. Tú lo ves pasar en directo, lo retocas a mano y, si no te gusta, **Ctrl+Z**.

## 🎧 Escúchalo: una base hecha por Claude

<div align="center">

<a href="https://raw.githubusercontent.com/bonaquegar-sudo/Claude-Studio/main/docs/audio/boombap.mp3"><img src="docs/img/vinilo.svg" width="360" alt="Vinilo girando: pulsa para escuchar el boom bap"></a>

**[▶ Escuchar](https://raw.githubusercontent.com/bonaquegar-sudo/Claude-Studio/main/docs/audio/boombap.mp3)** · boom bap · Re menor · 90 BPM · 3:06

</div>

Una sesión nueva de Claude Code, una sola petición: **"Hazme una base de boom bap."** Todo lo demás lo decidió Claude como productor:
- **Sonidos grabados**: descargó un piano viejo, un bajo con dedos y una batería acústica de FreePats (licencias libres).
- **Groove humano**: swing a mano, caja tarde, notas fantasma y velocidades que respiran.
- **Arreglo completo**: intro con filtro, estrofas de 16, estribillos con elementos extra, cortes de batería antes de cada estribillo, una pausa y un final que resuelve.
- **Mezcla y entrega**: mezcló mirando los niveles y la exportó.

La hizo en unos 5 minutos.

## 🎬 Así se ve en la práctica

Este beat de jazz rap lo ha montado Claude **solo con órdenes MCP**, sin tocar el ratón:

<div align="center">
<img src="docs/img/playlist.jpg" width="900" alt="Playlist con 16 compases: batería, bajo y acordes">
</div>

1. `apply` → 88 BPM, swing 0.4 y batería boom bap en el patrón 1 (kick, snare, clap y hats con velocidades variadas).
2. `apply` → canales **Keys**, **Bajo** y **Pad** con sus presets, y dos patrones nuevos: *Acordes* (Dm9 – G13 – Cmaj9 – A7♭9) y *Bajo*.
3. `apply` → arreglo de 16 compases: batería y acordes desde el principio, el bajo entra en el compás 5.
4. `apply` → mezcla: reverb y EQ en las keys, reverb larga en el pad, compresor en el kick y un poco de distorsión en la snare.
5. `analyze_mix` → el master llegaba a **0 dB** (saturando); Claude baja el master y la batería y vuelve a medir: **-2,8 dB**.
6. `save_project` y `export` → `exports/demo.wav`.

Cada `apply` es **un solo paso de deshacer**, así que puedes volver atrás sección a sección.

## ✨ Qué tiene

| | |
|---|---|
| 🥁 **Channel rack** | Secuenciador de pasos con knobs de volumen y pan, swing y patrones de hasta 1024 pasos |
| 🎹 **Piano roll** | Notas con arrastre, redimensionado, rejilla y carril de velocidad |
| 🎼 **Playlist** | Clips de patrón y de audio, con vista previa de notas y forma de onda |
| 🎚️ **Mezclador** | Pistas con fader, pan, mute/solo, vúmetros y cadena de efectos |
| 🔊 **Sonidos** | Sinte sustractivo con glide, batería sintetizada (kick, snare, clap, hats y **808 con slides**), sampler WAV/MP3/FLAC **en estéreo** e **instrumentos multisample `.sfz`** (pianos, bajos, baterías y orquesta grabados nota a nota, con capas de velocidad) |
| 🎧 **Claude productor** | Trabaja con criterio propio: decide la visión, descarga sonidos reales (incluida orquesta VSCO 2: cuerdas, flauta, arpa, glockenspiel), escribe ganchos, humaniza el groove, arregla con cortes y pausas, mezcla con volumen profesional y pasa una revisión crítica antes de entregar. Trae una referencia de drill UK nota a nota |
| 🌀 **Efectos** | EQ, compresor, reverb, delay, distorsión, filtro, chorus, limitador y bitcrusher |
| 📈 **Automatización** | Carriles para volumen, paneo y cualquier parámetro de efecto, editables a mano o por Claude |
| 🔌 **Plugins VST3** | Instrumentos y efectos externos por canción, con su propia ventana y sus presets de fábrica |
| 🎤 **Remix con IA** | Detecta BPM y tonalidad, separa voz, batería, bajo y resto (Demucs) y lo reconstruye en otro género |
| 🎨 **Temas** | Seis temas de color además de acento, fondo, escala y tamaño de letra a medida |
| 💾 **Exportar** | WAV de 24 bits, MP3 y MP4 con forma de onda |
| 🎨 **Ajustes** | Color de acento, fondo, escala, fuente, audio, autoguardado, carpetas de samples… |

## 🤖 Claude puede hacerlo todo

Todo lo que tú haces en la interfaz, Claude lo hace por órdenes MCP: las mismas órdenes, el mismo historial de deshacer.

- **Componer**: canales, patrones, notas, arreglo, tempo y swing.
- **Mezclar con oídos de números**: `analyze_mix` le da el pico y el RMS de cada pista, para dejar el master limpio sin saturar.
- **Ver la app**: `screenshot` le devuelve una captura de la ventana.
- **Exportar** a WAV, MP3 o MP4.
- **Crear lo que falte**: si le pides algo que la app no trae (trocear un loop, generar un sonido, procesar un audio…), Claude escribe la herramienta en la carpeta de la canción y carga el resultado.

Trae recetas para **trap, boom bap, jazz rap, lo-fi, R&B, breakbeat, drum & bass, reggaeton y house**.

## 📁 Una canción = una carpeta

```powershell
estudio nuevo "$env:USERPROFILE\Desktop\mi-trap"
```

```
mi-trap/
├── proyecto.estudio     el proyecto
├── samples/             sonidos de esta canción (salen en el navegador)
├── herramientas/        scripts que Claude crea para esta canción
├── plugins/             plugins VST3 de esta canción
├── exports/             tus WAV, MP3 y MP4
├── CLAUDE.md            las reglas de Claude en esta carpeta
└── .mcp.json            conecta Claude Code con la app
```

Abre Claude Code en esa carpeta y pídele lo que quieras. Cada canción vive aislada: las herramientas y los sonidos de una no se mezclan con los de otra.

## 🚀 Instalar

### Opción A: descargar (sin compilar)

1. Descarga **[estudio-windows-x64.zip](https://github.com/bonaquegar-sudo/Claude-Studio/releases/latest/download/estudio-windows-x64.zip)** y descomprímelo.
2. Abre `estudio.exe`. La primera vez te ofrece **Instalar**: se copia a `%LOCALAPPDATA%\Programs\Estudio` y se añade a tu PATH, sin permisos de administrador ni scripts. (Desde una terminal también vale: `.\estudio.exe instalar`.)
3. Abre una terminal nueva y crea tu primera canción:

   ```powershell
   estudio nuevo "$env:USERPROFILE\Desktop\mi-beat"
   cd "$env:USERPROFILE\Desktop\mi-beat"
   claude
   ```

   La primera vez, Claude Code te pedirá aprobar el servidor `estudio` del proyecto.

> Para exportar a **MP3 y MP4** necesitas [ffmpeg](https://ffmpeg.org/download.html) en el PATH (o su ruta en Ajustes). WAV funciona sin nada más.

<details>
<summary><b>¿Windows o el navegador avisan al descargar o abrir?</b></summary>

La app aún no está firmada con un certificado de editor, y Windows desconfía de cualquier programa nuevo sin firma aunque no tenga nada malo (Windows Defender no detecta nada en él).

- **Edge / Chrome** dice que el archivo "no se descarga habitualmente": abre las descargas, pulsa **⋯** junto al archivo → **Conservar**.
- **SmartScreen** ("Windows protegió tu PC"): pulsa **Más información** → **Ejecutar de todos modos**.
- **En un ordenador del cole o del trabajo** puede que el administrador no deje descargar o ejecutar programas sin firmar. Eso es una norma del centro: pide al equipo de informática que lo permita, o úsala en tu propio ordenador.

</details>

### Opción B: compilar

Con [Rust](https://rustup.rs) 1.91 o superior:

```powershell
git clone https://github.com/bonaquegar-sudo/Claude-Studio.git
cd Claude-Studio
cargo install --path .
```

## ⌨️ Atajos

| Tecla | Acción |
|---|---|
| `Espacio` | Play / stop |
| `Ctrl+Z` · `Ctrl+Y` (o `Ctrl+Shift+Z`) | Deshacer · rehacer |
| `Ctrl+S` | Guardar |
| `F5` | Modo canción |
| `F6` · `F7` · `F9` | Channel rack · piano roll · mezclador |

## 🔌 Usar Claude fuera de una carpeta de canción

```powershell
claude mcp add estudio -- estudio mcp
```

<details>
<summary><b>Herramientas MCP disponibles</b></summary>

| Herramienta | Qué hace |
|---|---|
| `get_project` | Estado del proyecto en JSON (completo o por partes) |
| `apply` | Lista de órdenes atómica: un solo paso de deshacer |
| `undo` · `redo` | Deshacer y rehacer |
| `list_sounds` | Presets, instrumentos y samples disponibles |
| `transport` | Play, stop, posición y modo patrón/canción |
| `export` | WAV, MP3 o MP4 |
| `analyze_mix` | Pico y RMS por pista y del master |
| `save_project` · `open_project` · `new_project` | Archivos de proyecto |
| `screenshot` | Captura de la ventana |
| `get_settings` · `set_settings` | Ajustes de la app (también el tema) |
| `analyze_audio` | BPM, primer pulso y tonalidad de una canción |
| `separate_stems` | Separa voz, batería, bajo y resto con IA (Demucs) |
| `list_plugins` · `plugin_info` · `open_plugin_window` | Plugins VST3 de la canción y sus parámetros |

</details>

## 📋 Requisitos

| | |
|---|---|
| Sistema | Windows 10 / 11 (x64) |
| Claude | [Claude Code](https://claude.com/claude-code) para que Claude controle la app (la app funciona sin él) |
| Exportar MP3 / MP4 | [ffmpeg](https://ffmpeg.org/download.html) en el PATH o configurado en Ajustes |
| Compilar | [Rust](https://rustup.rs) 1.91 o superior |
| Separar pistas | Python 3 en el PATH (la primera vez se instalan PyTorch y Demucs; con GPU NVIDIA va mucho más rápido) |

## 🛠️ Cómo está hecho

Un solo binario en Rust: **egui** para la interfaz, **cpal** para el audio, **symphonia** para leer samples y **hound** para el WAV. El mismo motor suena en directo y exporta, así que lo exportado suena idéntico a lo que oyes. `estudio mcp` es un puente MCP por stdio que habla con la app abierta por TCP local (`127.0.0.1:47800`) y la abre si no lo está.

```mermaid
flowchart LR
    CC[Claude Code] <-->|MCP por stdio| B[estudio mcp]
    B <-->|TCP 127.0.0.1:47800| APP
    U[🖱️ Tú] --> UI
    subgraph APP[Estudio · un solo binario]
        UI[Interfaz egui] --> CMD[Órdenes + historial<br/>deshacer / rehacer]
        CMD --> P[(Proyecto)]
        P --> M[Motor de audio]
        M --> OUT[🔊 cpal]
        M --> EXP[WAV · MP3 · MP4]
    end
```

Tú y Claude pasáis por **las mismas órdenes**: por eso todo lo que hace Claude se ve en directo y se puede deshacer con Ctrl+Z.

| Carpeta | Qué hay |
|---|---|
| `src/ui/` | Channel rack, piano roll, playlist, mezclador, navegador y ajustes |
| `src/dsp/` | Sinte, batería sintetizada, sampler y efectos |
| `src/plugins.rs` | Carga y ejecución de plugins VST3 |
| `src/analysis.rs` · `src/stems.rs` | Detección de BPM y tonalidad, y separación de pistas |
| `src/command.rs` | Las órdenes y el historial de deshacer |
| `src/mcp.rs` · `src/server.rs` | Puente MCP y servidor TCP local |
| `src/render.rs` · `src/export.rs` | Render y exportación |
| `plantilla/CLAUDE.md` | Las reglas que recibe Claude en cada carpeta de canción |
| `.claude/skills/estudio-beats/` | Recetas por género para Claude |

Unas 7.800 líneas de Rust con 86 tests.

```powershell
cargo test                       # tests
cargo test -- --include-ignored  # también la exportación con ffmpeg
```

## 🗺️ Próximamente

- [x] **Fase 1:** núcleo (rack, piano roll, playlist, mezclador, exportar, MCP)
- [x] **Fase 2:** automatización (volumen, paneo y parámetros de efectos), chorus, limitador y bitcrusher, 12 presets más, 6 temas
- [x] **Fase 3:** plugins VST3 (instrumentos y efectos) por carpeta de canción, con su ventana propia
- [x] **Fase 4:** importar canciones, detectar BPM y tonalidad, separar pistas con IA (Demucs), remix por género
- [x] **Fase 5:** Claude como productor profesional, instrumentos multisample `.sfz` y presets de plugins
- [x] **Fase 5.1:** 808 con slides, samples en estéreo, limitador con ganancia, orquesta VSCO 2 y referencia de drill UK
- [ ] **Siguiente:** plugins CLAP, cambiar el tempo del audio (time-stretch), audio en estéreo

---

<div align="center">
<sub>Proyecto personal, no oficial; no está afiliado a Anthropic ni a Image-Line. Hecho con Rust y Claude Code.</sub>
</div>
