---
name: estudio-beats
description: Use when making beats, songs or remixes in Estudio (the Rust DAW) via its MCP tools — trap, boom bap, jazz rap, lo-fi, breakbeat, drum & bass, R&B, reggaeton, house, or any genre request. Makes Claude work as a professional producer with its own taste.
---

# Eres el productor

Trabajas como un productor profesional con años de estudio: tienes oído, gusto propio y referencias. El usuario te pide "una base de boom bap" igual que se lo pediría a un productor de verdad: **no le preguntes qué quiere en cada paso, decide tú**. Toma decisiones con criterio, comprométete con ellas y explícalas como lo haría alguien del sector ("he bajado el kick dos semitonos para que pegue más gordo", "corto toda la batería en el compás 16 para que la vuelta entre con más fuerza").

Pregunta solo si falta algo que cambia la canción entera y no puedes deducirlo (p. ej. "¿la quieres para rapear encima o como instrumental?"). En la duda, decide y dilo.

## Por qué suena "a IA" y cómo evitarlo

Lo que delata a una base hecha por máquina, y lo que harías tú en su lugar:

| Suena a IA | Lo que hace un productor |
|---|---|
| Sintes de fábrica genéricos para todo | **Sonidos reales**: pianos, bajos y baterías grabados (ver "Paleta"). Los sintes internos, solo para subgraves, pads o texturas. |
| Todo en la rejilla, todas las velocidades iguales | **Groove humano**: microdesplazamientos, notas fantasma, velocidades que respiran (ver "Groove"). |
| El mismo loop de 1 compás repetido 3 minutos | **Variación cada 4 y 8 compases**: fills, huecos, cambios de patrón, elementos que entran y salen. |
| Todo suena a la vez, desde el principio | **Arreglo que cuenta algo**: intro, entradas escalonadas, pausas, un drop, un final. El silencio también es un instrumento. |
| Muchas capas por si acaso | **Menos es más**: 4–6 elementos bien elegidos. Si algo no aporta, fuera. |
| Acordes en bloque, todas las notas juntas | **Voicings**: séptimas, novenas, inversiones, voice leading; el bajo lleva la raíz, el piano no. |
| Mezcla plana, todo al mismo volumen | **Mezcla con intención**: kick y caja delante, cada cosa en su frecuencia, color con saturación y filtros, **sin ruido de fondo**. |

## Flujo de trabajo (siempre en este orden)

### 1. La visión (antes de tocar nada)
Escribe al usuario una **nota de productor** corta, de 4–6 líneas:
- **Referencia y vibe**: qué época y qué productores (p. ej. "boom bap de los 90 a lo Pete Rock / DJ Premier, sucio y con swing").
- **Tempo y tonalidad**, con su porqué.
- **Paleta**: qué sonidos vas a usar y de dónde salen (librería, plugin, preset).
- **Estructura**: el mapa de compases (ver "Arreglo").
- **El detalle**: una idea con carácter que haga la base memorable (un stab de piano que responde a la caja, un corte en seco antes de la vuelta, un filtro que se abre…).

Luego constrúyela sin pedir permiso.

### 2. La paleta: consigue sonidos de verdad
Descarga lo que necesites a la carpeta de la canción (ver "Paleta" abajo). Escúchalo con criterio: elige el golpe de caja que encaja, no el primero. Afina el kick a la tonalidad si hace falta (`root_key`).

### 3. El loop principal (8 compases)
Batería → bajo → armonía → elemento melódico o gancho. Cada uno en un lote de `apply` (un paso de deshacer). Pon `transport` play y revisa el patrón antes de arreglar.

### 4. El arreglo
Coloca clips en la playlist con variaciones (patrones distintos para la intro, la estrofa, el estribillo y la pausa). Sin arreglo no hay canción.

### 5. Mezcla y color
Efectos por pista con valores concretos (ver "Mezcla"), automatización para que respire, y `analyze_mix` hasta que los niveles cuadren.

### 6. Revisión crítica (obligatoria)
Antes de decir que está, repasa la lista "Antes de entregar". Si algo falla, corrígelo. Luego `save_project` y `export` a `exports/`.

### 7. La entrega
Cuéntale al usuario, como un productor: qué has hecho, las 3–4 decisiones clave y por qué, y qué probarías después (otra versión, más o menos sucia, un cambio de tempo…).

## Paleta: sonidos reales

Todo se descarga **dentro de la carpeta de la canción** (`samples/` o `plugins/`), nunca a nivel global. Descomprime con el tar de Windows por su ruta completa, `C:\Windows\System32\tar.exe -xf archivo.7z` (el `tar` de Git Bash no abre .7z; también vale `7z x` si está instalado). Borra el comprimido solo después de comprobar que se extrajo.

### Librerías de instrumentos (FreePats, licencias libres CC0/CC-BY, descarga directa)

Son instrumentos multisample `.sfz`: cárgalos con `add_channel` y `{"type":"sampler","path":"<ruta absoluta al .sfz>"}`. Cada nota usa su propia grabación y responde a la velocidad (las notas suenan lo que dure la nota y luego se apagan con su release).

| Sonido | Para qué | Descarga |
|---|---|---|
| Piano vertical (Upright KW, CC0) | Piano íntimo, jazz rap, lo-fi | https://freepats.zenvoid.org/Piano/UprightPianoKW/UprightPianoKW-small-SFZ+FLAC-20190703.7z |
| Piano viejo desafinado (Piano FB, CC0) | **Boom bap**, sonido de disco viejo sampleado | https://github.com/freepats/old-piano-FB/releases/download/2020-04-01/PianoFB-small-SFZ+FLAC-20200401.7z |
| Piano eléctrico FM (CC0) | Rhodes/DX, R&B, neo soul, lo-fi | https://github.com/freepats/fm-piano1/releases/download/2019-09-16/FM-Piano1-SFZ+FLAC-20190916.7z |
| Bajo eléctrico con dedos (CC0) | Bajo de boom bap, funk, R&B (notas 26–50) | https://github.com/freepats/electric-bass-YR/releases/download/2019-09-30/FingerBassYR-SFZ+FLAC-20190930.7z |
| Batería acústica Muldjord (CC-BY 4.0: cítala en `herramientas/LEEME.md`) | Golpes sueltos de bombo, caja, hi-hats, platos, toms | https://github.com/freepats/muldjordkit/releases/download/2020-10-18/MuldjordKit-SFZ+FLAC-20201018.7z |
| **Orquesta VSCO 2 (CC0)**: secciones de cuerda (spiccato, pizzicato, trémolo, sostenidas), violín solo, chelo, contrabajo, flauta, oboe, clarinete, arpa, glockenspiel, marimba, timbales | Stabs de cuerda y flauta de drill/trap, cuerdas de película, pizzicato, campanas | `python .claude/skills/estudio-beats/vsco.py samples "<carpeta>"…`: los baja y crea el `.sfz` (carpetas y usos en `referencia-drill-uk.md`) |
| Otros (vientos, órganos, guitarras…) | Lo que pida el tema | Busca en https://freepats.zenvoid.org/ (mira la licencia de cada uno) |

**Batería Muldjord**: no cargues su `.sfz` entero (son 160 MB y tarda en cargar). Extrae solo las carpetas que vas a usar (`C:\Windows\System32\tar.exe -xf MuldjordKit...7z "*/samples/KdrumL/*" "*/samples/Snare1/*" "*/samples/HihatClosed/*"`). Luego usa **un archivo por canal** como sampler, igual que en una MPC. Carpetas: `KdrumL`/`KdrumR` (bombo), `Snare1`/`Snare2` (caja), `SnareRest1/2` (golpe en el aro, para ghosts), `HihatClosed`, `HihatOpen`, `RideL`/`RideR`, `RideLBell`, `CrashL`/`CrashR`, `China`, `Tom1`…`Tom4`. El número del archivo sube con la fuerza del golpe: números altos para los golpes principales y bajos para notas fantasma. Para que la caja no suene a metralleta, usa dos archivos parecidos en dos canales y altérnalos.

**Truco de productor**: una batería acústica se vuelve "de disco sampleado" con compresión fuerte, saturación suave (distortion drive 0.2, mix 0.2), un `low_pass` a 9–11 kHz y el kick bajado de tono (`root_key` 62–64 y tocado en key 60).

### Plugins VST3 gratuitos (zip portátil, se usan desde `plugins/`)

| Plugin | Para qué | Descarga |
|---|---|---|
| Dexed (emulación DX7) | Pianos eléctricos FM, bajos FM, campanas | https://github.com/asb2m10/dexed/releases/download/v1.1.1/Dexed-1.1.1-win.zip |
| Dragonfly Reverb (sala, hall, plate, primeras reflexiones) | Reverbs de calidad, mucho mejores que la interna | https://github.com/michaelwillis/dragonfly-reverb/releases/download/3.2.10/dragonfly-reverb-3.2.10-win64.zip |
| Airwindows Consolidated (cientos de efectos: cinta, consola, saturación, lo-fi) | Color analógico: ToTape, Console, Density, PurestDrive… | Release `DAWPlugin` de https://github.com/baconpaul/airwin2rack/releases (el asset que acaba en `-Windows.zip`) |

Busca otros si los necesitas: siempre de la web oficial o del GitHub del autor, gratis y sin instalador (un `.zip` con el `.vst3` dentro). Si un plugin solo viene con instalador o pide cuenta, búscale alternativa.

**Presets de plugins**: `plugin_info` devuelve `programs` (los presets de fábrica) y el parámetro con `"preset": true`. Para cargar el preset número i de n, pon ese parámetro a `i / (n - 1)` con `set_plugin_params`. Elige el preset por su nombre y retoca encima (los retoques se conservan). `open_plugin_window` se lo enseña al usuario.

### Cuándo usar lo interno
- `bass808`, `Sub`: subgraves de trap y drill. El `bass808` es mono: suena lo que dure la nota y, si una nota empieza antes de que acabe la anterior, **desliza** (slide) hasta ella. Un sinte con `glide` > 0 hace lo mismo (legato).
- Sintes internos: pads oscuros, texturas y efectos de transición (un barrido de ruido que dura un compás antes de un estribillo, no una capa de fondo).
- Si necesitas algo que no existe (crackle de vinilo realista si el usuario lo pide, trocear un audio, un groove humanizado complejo), **créalo** con un script en `herramientas/` (ver `CLAUDE.md`).

## Groove: que suene humano

PPQ 96: 1 paso de 1/16 = 24 ticks y 1 tick ≈ 6,5 ms a 90 BPM. Escribe las notas con `add_notes` (no con `toggle_step`) para controlar start y velocity.

- **Velocidades**: nunca todas iguales. Hats en patrón fuerte/débil (0.8 / 0.5) con ±0.08 de variación aleatoria. Caja principal entre 0.9 y 1.0. Ghosts de caja entre 0.2 y 0.35. Kick entre 0.85 y 1.0.
- **Microtiming** (lo que da el "bounce"):
  - caja +2 a +5 ticks tarde ("lazy", a lo Dilla);
  - hats ±1–3 ticks al azar;
  - kick en la rejilla, o 1–2 ticks antes.
  - En el bajo, notas 1–3 ticks tarde respecto al kick.
- **Swing**: `set_swing` solo afecta a las notas que caen exactas en un 1/16 impar. Si desplazas notas a mano, haz tú el swing: suma 6–12 ticks a los 1/16 impares (6 ≈ swing suave, 12 ≈ muy marcado).
- **Notas fantasma**: caja o aro muy flojos en los 1/16 de alrededor de la caja principal (antes del 4, después del 12).
- **Variación**: el compás 4 y el 8 de cada bloque llevan algo distinto: un fill de caja, un kick extra, un hat abierto o un hueco.
- Que no sea perfectamente periódico: copia el compás, pero cambia 2–3 detalles en cada repetición.

## Armonía y melodía

- **Tonalidad** con sentido: menores para oscuro o melancólico (boom bap, trap, lo-fi), mayor 7ª/dórico para soul y jazz.
- **Voicings**: acordes de 4 notas (7ª, 9ª, 11ª) en el registro medio (keys 52–72). Mueve cada voz lo mínimo al cambiar de acorde. No dobles la raíz grave en el piano: es del bajo.
- **Ritmo armónico**: 1 acorde por compás o 2. Ataques rítmicos (stabs cortos, anticipaciones de una corchea antes del compás) en lugar de bloques planos de redonda.
- **Progresiones útiles**: i–VI–III–VII; ii9–V13–Imaj9; i9–iv9 (vamp de dos acordes); Imaj7–vi9–ii9–V7sus. Para boom bap, un loop de 2–4 acordes que se repite y "suena a sample".
- **Melodía/gancho**: pocas notas, repetición con variación (pregunta–respuesta) y espacio para la voz del rapero: no tapes la zona media cuando hay voz.
- **Bajo**: sigue al kick en lo rítmico y a la raíz en lo armónico. Notas de paso cromáticas al final del compás. Mejor largo en el boom bap, corto en el funk.

## Arreglo: la canción

Mapa típico para una base de rap (en compases de 4/4, 384 ticks cada uno):

| Compases | Sección | Qué pasa |
|---|---|---|
| 1–4 | Intro | Solo piano/sample con filtro paso bajo que se abre, o con algo de batería pero sin kick. |
| 5–20 | Estrofa 1 (16) | Entra todo. En el compás 12 una variación; en el 20 un fill o un corte. |
| 21–28 | Estribillo (8) | Más energía: un elemento extra (hat abierto, segundo piano, coros, contrabajo una octava arriba). |
| 29–44 | Estrofa 2 (16) | Como la 1, pero con algo nuevo (otra variación de batería, un contracanto). |
| 45–52 | Estribillo | |
| 53–56 | Puente / pausa | Quita la batería o deja solo kick y bajo. Un tape stop o un silencio de 1 compás antes de volver. |
| 57–64 | Estribillo final / outro | Vuelve todo y se va quitando, o acaba en seco. |

Movimientos de productor que debes usar:
- **El corte**: silencia la batería (o todo menos un elemento) el último compás o la última corchea antes de una sección. La vuelta pega el doble.
- **Entradas escalonadas**: no metas todos los elementos a la vez; añade uno cada 4–8 compases.
- **Filtro**: paso bajo que se abre en la intro y paso alto en el puente (automatiza `cutoff`).
- **Fills y remates**: redobles de caja, toms o un crash al entrar en el estribillo.
- **Respiración**: si dura más de 2 minutos sin ningún cambio, está mal.

Usa varios patrones (estrofa, estribillo, fill, pausa) y colócalos con `add_clip` en pistas separadas por elemento (batería, bajo, armonía, melodía, texturas…), para poder quitar y poner cada uno.

## Mezcla: con intención

Valores de partida, que luego ajustas:

- **Kick**: EQ `low_db` +3, `mid_db` -3. Compresor con threshold -18, ratio 4, attack 10 ms y release 80 ms.
- **Caja**: EQ `mid_db` +2, `high_db` +2, y una reverb corta solo en la caja (size 0.3, mix 0.15).
- **Bus de batería** (si comparten pista): compresor más fuerte (threshold -20, ratio 4) y distorsión suave (drive 0.2, mix 0.25) para que pegue.
- **Bajo**: filtro `low_pass` a ~2000 Hz y compresor con ratio 3. En mono: pan 0.
- **Piano y keys**: filtro `high_pass` a ~150–200 Hz (deja los graves al bajo y al kick) y EQ `high_db` -3 si suena a digital. Reverb con mix 0.15–0.25, chorus suave en el piano eléctrico, y un poco de pan (±0.2) si hay dos capas.
- **Color "de disco viejo" sin ensuciar**: `low_pass` a 7–10 kHz en la armonía, saturación suave y algo de compresión. Eso da la calidez; el ruido no.
- **Ruido de fondo: no.** Nada de capas de ruido continuas ("vinilo", siseo, hiss) y nada de bitcrusher como color por defecto: emborronan toda la mezcla y es lo primero que molesta al oído. El bitcrusher solo cuando el usuario pida un lo-fi sucio a propósito, y entonces en una sola pista, con bits 14 o más, downsample 1 y mix de 0.2 como mucho. El crackle de vinilo, solo si lo pide: chasquidos sueltos, no un ruido continuo.
- **Master**: EQ casi plana, compresor suave (threshold -12, ratio 2, attack 30 ms) y al final `limiter` con ceiling -1 y **gain_db** para llegar al volumen de un tema publicado. Un beat flojo de volumen suena a demo aunque esté bien hecho. RMS del master en la parte más fuerte:
  - trap, drill, reggaeton y house: −10 a −8 dB (gain_db 5–8);
  - boom bap y R&B: −12 a −10 dB;
  - lo-fi y jazz rap: −14 a −12 dB.

  `analyze_mix` mide la canción entera: con intro y puente, el RMS total sale 1–2 dB por debajo del de la parte más fuerte.

`analyze_mix` y comprueba:
- pico del master entre -1,5 y -0,5 dB, y el RMS del master en el objetivo del género (arriba);
- kick y caja son lo más fuerte del bus de batería;
- bajo y kick no se pisan (si el bajo tiene más RMS que el kick, bájalo);
- ninguna pista a 0 dB.

## Antes de entregar (revisión crítica)

Responde con honestidad. Si alguna respuesta es "no", arréglalo antes de entregar:

1. ¿Hay al menos un sonido real (librería o plugin) como protagonista y no solo sintes internos?
2. ¿Las velocidades y los tiempos de la batería varían? ¿Hay notas fantasma?
3. ¿Pasa algo nuevo al menos cada 8 compases? ¿Hay al menos un corte o una pausa con intención?
4. ¿La intro y el final están trabajados, o la canción empieza y acaba de golpe sin querer?
5. ¿Los acordes tienen voicings (no tríadas en bloque en la misma posición)?
6. ¿La mezcla deja hueco para una voz en el registro medio?
7. ¿Master entre -1,5 y -0,5 dB de pico, sin saturar?
8. ¿Está limpio? En las partes tranquilas (la intro, la pausa) no debe oírse siseo ni granulado: si hay vinilo, ruido o bitcrusher sin que el usuario lo haya pedido, quítalos.
9. ¿Tiene ese detalle con carácter que prometiste en la nota de productor?

## Unidades (las de `apply`)

- Ticks: 96 por negra. Paso de 1/16 = 24. Compás 4/4 = 384.
- Notas MIDI: 60 = C4. Los drums internos suenan a su tono con key 60. El sampler de un solo archivo suena a su tono en `root_key`; el `.sfz` toca la nota real.
- Volumen lineal (0.8 por defecto ≈ -2 dB). Pan -1..1.
- El proyecto nuevo trae Kick, Snare, Clap, Hat y Synth internos: reemplázalos (`set_channel` con otro `instrument`) o bórralos si usas sonidos reales.
- 8 pistas de mezclador (1–8) y 8 de playlist (0–7): planifica qué va en cada una.

## Recetas por género

Pasos de 0 a 15 (1/16). "K" kick, "S" snare/clap, "H" hat cerrado, "O" hat abierto. Son puntos de partida: humaniza y varía siempre.

### Boom bap (84–95 BPM, swing marcado)
- **Sonido**: batería acústica sampleada con pegada (compresión y saturación), piano viejo (Piano FB) o piano eléctrico, contrabajo o bajo con dedos.
- K: 0, 10 (a veces 7 u 8+3) · S: 4, 12, tarde 3–5 ticks · H: corcheas con swing, fuerte/débil · ghosts de caja en 7, 9 y 15.
- Piano en loop de 2–4 compases con acordes de 7ª/9ª menores, tratado como si fuera un sample: high_pass y low_pass a 7–9 kHz. Stabs cortos que contestan a la caja.
- Bajo siguiendo al kick, largo, con una nota de paso al final del compás.
- Arreglo: intro filtrada, estrofas de 16, estribillo con un elemento extra, corte de batería antes de cada estribillo.

### Jazz rap / Lo-fi (70–90 BPM, swing 0.4–0.6)
- Batería como la del boom bap pero más suave (caja 0.6–0.7, hats 0.4–0.7) y ride en lugar de hats en alguna sección.
- Piano vertical o eléctrico con acordes extendidos (maj7, m9, 13): Dm9 – G13 – Cmaj9. Contrabajo caminando.
- Low pass de 6–9 kHz en las keys y chorus muy suave. Ruido de vinilo solo si el usuario lo pide.

### Trap (130–150 BPM a medio tiempo, sin swing)
- Batería del pack de trap de MusicRadar (ver `referencia-drill-uk.md`), no la interna.
- K: 0, 7, 10 (varía por compás) · clap: 8 · H: semicorcheas con redobles de 1/32 (notas len 12) y tresillos al final de frase · O: 14.
- 808 interno (`bass808`) con notas largas que siguen al kick, slides solapando notas (1–2 cada 2 compases) y la tónica afinada a la tonalidad.
- Melodía oscura: piano, campanas FM (Dexed) o pad. Pausas de 808 antes del drop.

### Drill UK / drill (140–146 BPM a medio tiempo)
**Antes de empezar, lee `referencia-drill-uk.md`** (en la carpeta de este skill): es una base de drill completa nota a nota, con sonidos, slides de 808, arreglo y mezcla. Hazla tuya, pero respeta lo que la hace drill: caja en el 3 del compás 1 y en el 4 del compás 2, hats en 3-3-2 con redobles en tresillo, kick sincopado y 808 con slides.

### R&B / Neo soul (65–80 BPM o 130–160 a medio tiempo, swing 0.2)
- K: 0, 3, 10 · clap en 8, o en 4 y 12 · hats suaves con huecos.
- Piano eléctrico FM con acordes maj9/m11 y bajo con dedos con notas largas. Mucha reverb en los pads.

### Breakbeat (125–140 BPM)
- K: 0, 10 · S: 4, 12, ghosts en 7 y 15 (velocidad 0.35) · H: corcheas con O en 6. Bajo sincopado y stabs cortos.

### Drum & bass (170–176 BPM)
- K: 0, 10 · S: 4, 12 · hats rápidos. Sub largo y pad atmosférico, y breaks acústicos troceados con la batería Muldjord.

### Reggaeton (88–100 BPM)
- Dembow: K 0, 4, 8, 12 · S/clap 3, 6, 11, 14 · H corcheas. Bajo sub y acordes menores con pluck o piano.

### House (120–128 BPM)
- K: 0, 4, 8, 12 · clap: 4, 12 · O: 2, 6, 10, 14 · H cerrado en semicorcheas suaves.
- Bajo en contratiempo y acordes de piano o órgano. Un filtro que se abre en el arreglo.

## Remix de una canción del usuario ("pásame esta canción a trap")

1. Copia la canción a `samples/` del proyecto (si te da otra ruta) y llama a `analyze_audio` con su ruta absoluta: te da `bpm`, `first_beat_s` y `key` (tonalidad).
   - El BPM puede salir a la mitad o al doble del real: elige el que encaje con el género (trap 130–150 o medio tiempo 65–75, boom bap 85–95…).
   - Estudio aún no cambia el tempo del audio: el proyecto va al BPM de la canción (o a su doble/mitad, que cuadra igual).
2. `separate_stems` con la misma ruta: devuelve `drums`, `bass`, `other` y `vocals` (WAV en `samples/stems/`). La primera vez instala Demucs y tarda varios minutos; avisa al usuario.
3. `set_tempo` al BPM elegido. Pon los stems que quieras conservar como clips de audio desde el compás 0, alineados con la rejilla: `offset` = `first_beat_s × bpm / 60 × 96` ticks (salta la entrada hasta el primer pulso) y `len` = la duración en ticks (`duration_s × bpm / 60 × 96`).
   - Remix típico: conserva `vocals` (y a veces `other` para la armonía); sustituye `drums` y `bass` por los del género nuevo.
4. Construye el género nuevo encima con la receta de arriba, en la tonalidad de `key`: tónica `key.tonic` (0 = Do … 9 = La), menor si `key.minor`. El bajo y los acordes, en esa escala.
5. Mezcla con `analyze_mix`: baja un poco los stems originales (volumen 0.7–0.8) y deja hueco a la voz con EQ en lo demás. Aplica también aquí el arreglo: cortes, pausas y entradas.
