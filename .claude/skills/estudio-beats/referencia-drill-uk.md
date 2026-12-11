# Referencia: UK drill (léela entera antes de hacer drill o trap oscuro)

Esto es una base de drill UK escrita nota a nota. Úsala como **referencia de cómo suena el género**: copia la estructura, el groove y las reglas, y luego haz tu propia versión (otra tonalidad, otra melodía, otros detalles). No la entregues tal cual.

**El listón**: tiene que sonar a un tipo beat que un rapero compraría, no a una demo. Lo que más separa lo uno de lo otro, por orden:
1. **la melodía** (un gancho que se queda en la cabeza);
2. **los sonidos** (instrumentos grabados de verdad, nunca el sinte interno como protagonista);
3. **el volumen final** (un beat profesional suena fuerte y apretado);
4. **el groove**.

Si uno de los cuatro falla, el beat suena "a IA" aunque los demás estén bien.

## Qué hace que suene a drill (y no a "trap genérico de IA")

1. **Medio tiempo a 140–146 BPM**: la caja cae **una vez por compás** y no en el mismo sitio. En el compás 1 cae en el tiempo 3 y en el compás 2 en el tiempo 4. Ese retraso es "el tirón" del drill. Nunca hagas caja en 2 y 4.
2. **Hats en 3-3-2** (tresillo: golpe, dos huecos, golpe, dos huecos, golpe, un hueco), con redobles en tresillo antes de la caja y al final de cada 2 compases. No son semicorcheas seguidas.
3. **El kick no va en cada tiempo**: va sincopado (1/16 sueltos) y deja huecos al 808.
4. **El 808 desliza** (slide): una nota que empieza antes de que acabe la anterior sube o baja de tono hasta la nueva. Un drill sin slides no es drill. Haz **1 o 2 slides cada 2 compases**, no en todas las notas: uno que sube (a la octava o a la 5ª) y otro que vuelve a la tónica.
5. **Melodía oscura y con huecos**: menor natural o armónica, a veces con la 2ª bemol para que suene más fría. Piano, cuerdas pizzicato, campanas o coro. Un motivo corto que se repite, no un piano tocando acordes todo el rato.
6. **Paradas**: el 808 y el kick se cortan medio compás antes de cada estribillo, y en el compás 8 de cada bloque pasa algo (un hueco, un redoble, un 808 que sube).

## Los sonidos

- **Batería de verdad, no la interna.** Pack gratuito de MusicRadar (SampleRadar, libre de derechos para usar en tus temas; no se puede redistribuir el pack): https://cdn.mos.musicradar.com/audio/samples/musicradar-trap-samples.zip (106 MB).
  - Descárgalo en `samples/`.
  - Extrae solo los golpes: `C:\Windows\System32\tar.exe -xf musicradar-trap-samples.zip "musicradar-trap-samples/Drum_Hits/*"`.
  - Luego borra el zip.
  - Cada golpe va en su propio canal, como sampler con `root_key` 60, tocado en key 60. Para subir o bajar el tono de un golpe, toca otra key.
  - Buenos de partida:
    - **kick corto** `Kick_02.wav` (los Kick_03…09 llevan cola de 808 larga y chocan con el 808);
    - **caja** `Snare_04.wav` + **clap** `Clap_03.wav` a la vez en la caja principal;
    - **hats** `ClosedHat_01.wav` / `ClosedHat_02.wav`;
    - **hat abierto** `OpenHat_03.wav`;
    - **aro/perc** `Rimshot_01.wav` y `Perc_01.wav`.
  - Escucha otros y elige con criterio.
  - Para más color británico, el pack UK Urban (https://cdn.mos.musicradar.com/audio/samples/musicradar-uk-urban-samples.zip, 330 MB, carpeta `UK Urban/Drum Kits/`) tiene 5 kits más.
- **808**: el interno (`{"type":"drum","kind":"bass808","tune":1,"decay":3}`), en un canal propio.
  - Es **mono**: suena mientras dure la nota.
  - Si una nota empieza antes de que acabe la anterior, desliza hasta ella.
  - Saturación en su pista para que se oiga en móviles: `distortion` drive 0.35, mix 0.35.
- **Melodía y armonía: orquesta grabada de verdad** (VSCO 2 Community Edition, CC0, de Versilian Studios). Es el sonido de cuerdas, flautas y campanas del drill. El script `vsco.py` (en la carpeta de este skill) baja los instrumentos que elijas y les crea su `.sfz`, que ya toca la nota correcta:
  ```
  python .claude/skills/estudio-beats/vsco.py samples "Strings/Violin Section/Spic" "Strings/Cello Section/spic" "Strings/Violin Section/Trem" "Woodwinds/Flute/susvib" "Percussion/Glock"
  ```
  Escribe la ruta de cada `.sfz`: cárgala con `add_channel` y `{"type":"sampler","path":...}`. Tarda unos 10 s por instrumento.

  | Carpeta | Para qué en drill | Rango útil (keys) |
  |---|---|---|
  | `Strings/Violin Section/Spic` | **stabs de cuerda** cortos y agresivos, el sonido más típico | 55–96 |
  | `Strings/Violin Section/Pizz`, `Strings/Viola Section/pizz` | pizzicato oscuro para melodías saltarinas | 55–90 |
  | `Strings/Cello Section/spic`, `Strings/Cello Section/pizzT` | los mismos stabs una octava abajo, da cuerpo | 36–72 |
  | `Strings/Violin Section/Trem`, `Strings/Violin Section/susVib`, `Strings/Cello Section/susvib` | colchón de cuerdas largo, tensión de película | 36–90 |
  | `Strings/Solo Violin/Arco Vib` | violín solo, melodía triste y expresiva | 55–100 |
  | `Woodwinds/Flute/susvib`, `Woodwinds/Flute/stac` | **flauta de drill** (melodía principal muy usada) | 60–96 |
  | `Strings/Harp` | arpegios en intro y puentes | 24–100 |
  | `Percussion/Glock` | campana que dobla la melodía una octava arriba, muy baja | 67–108 |

  Combinaciones que funcionan:
  - stabs de violín y chelo + flauta de melodía + trémolo de colchón;
  - o piano (FreePats) de melodía + pizzicato contestando + trémolo.

  El sinte interno no sirve como protagonista: úsalo solo para barridos o efectos.

## La referencia, nota a nota

142 BPM, Fa menor. Ticks: 96 por negra, 1/16 = 24, compás = 384. "v" = velocity.

La batería es un bloque de **2 compases** (0–767) que se repite. La melodía y el 808 son un bloque de **4 compases** (0–1535). Variación obligatoria en los compases 4 y 8 (abajo).

**Kick** (key 60): 0 v1.0 · 336 v0.9 · 384 v1.0 · 456 v0.85 · 528 v0.9 · 720 v0.9

**Caja + clap** (la misma posición en los dos canales): 192 v1.0 · 672 v1.0. Ponla 2–4 ticks tarde (194, 675) para que empuje.

**Aro/ghosts** (Rimshot o caja muy floja): 312 v0.3 · 600 v0.25 · 744 v0.3

**Hats cerrados** (len 12, alterna fuerte/débil ±0.08 al azar, ±2 ticks de humanización):
- compás 1: 0 v0.8 · 72 v0.55 · 144 v0.7 · 192 v0.6 · 264 v0.55 · 336 v0.75
- compás 2: 384 v0.8 · 456 v0.55 · 528 v0.7 · 576 v0.6 · **tresillo** 624 v0.45 · 640 v0.5 · 656 v0.55 · 672 v0.7 · 720 v0.6 · **redoble 1/32** 744 v0.5 · 756 v0.6
- En la repetición cambia el redoble de sitio: tresillos de 1/16 (pasos de 16 ticks) antes de la caja del compás 1 (144, 160, 176) o redobles de 1/32 al final (pasos de 12 ticks). Varía la key de los redobles (58, 60, 62, 64) para que suban de tono.

**Hat abierto** (len 48): 600 v0.5, solo cada 4 compases.

**808**, compases 1 y 2 (keys reales: F1 = 29, Ab1 = 32, C2 = 36, Db2 = 37, G2 = 43, F2 = 41):

| start | len | key | qué hace |
|---|---|---|---|
| 0 | 324 | 29 (F1) | tónica larga, deja aire antes del kick 336 |
| 336 | 40 | 29 | golpe corto con el kick |
| 384 | 64 | 32 (Ab1) | |
| 456 | 64 | 32 | |
| 528 | 180 | 36 (C2) | se mantiene hasta 708 |
| 680 | 64 | 41 (F2) | **empieza antes de que acabe C2: slide hacia arriba**, llega con la caja del 672 |
| 720 | 48 | 29 (F1) | **empieza antes de que acabe F2 (744): slide de vuelta a la tónica** |

Compases 3 y 4 (768–1535): el 808 sigue la armonía (Db y C), así que **no copies los compases 1–2**:

| start | len | key | qué hace |
|---|---|---|---|
| 768 | 324 | 37 (Db2) | raíz de Db |
| 1104 | 40 | 37 | golpe con el kick |
| 1152 | 120 | 36 (C2) | raíz de C |
| 1248 | 96 | 43 (G2) | **slide hacia arriba** a la 5ª |
| 1320 | 200 | 29 (F1) | **slide hacia abajo** a la tónica: vuelve al Fa antes del compás 1 |

El slide del final de la frase (C → G → F) es lo que hace que el loop "caiga" otra vez en el 1 con fuerza.

### La parte melódica: 4 capas, cada una con su función

Armonía de 4 compases: **Fm – Fm – Db – C**. La C mayor es la V de la menor armónica, con el Mi natural, la nota más fría y la más de drill.

**1. Stabs de cuerda** (Violin Section Spic, y Cello Section spic una octava abajo, en canales distintos)
- Acordes cortos (len 40–60) con **el mismo ritmo 3-3-2 que los hats**: 0, 72, 144, 192, 264, 336 en cada compás.
- Es el motor rítmico de la melodía.
- Voces:

  | Acorde | Violines | Chelos |
  |---|---|---|
  | Fm | 65 68 72 | 41 53 |
  | Db | 65 68 73 | 37 49 |
  | C | 64 67 72 | 36 48 |

- Velocidades 0.85 en el 0 y el 192, y 0.6 en el resto.
- Suenan en el estribillo. En las estrofas, solo en los compases 3–4 de cada 4 (deja sitio a la voz).

**2. Gancho** (flauta `Woodwinds/Flute/susvib`, o piano). Es la melodía que se recuerda.
- compás 1: 0 C5(72) len 60 · 72 C5 len 60 · 144 Db5(73) len 40 · 192 C5 len 60 · 264 Ab4(68) len 100
- compás 2: 0 G4(67) len 130 · 144 Ab4 len 40 · 192 Bb4(70) len 60 · 264 Ab4 len 40 · 312 G4 len 70
- compás 3: igual que el 1
- compás 4: 0 G4 len 60 · 72 F4(65) len 60 · 144 **E4(64) len 230**: la sensible, sola, sin resolver. Resuelve en el Fa del compás siguiente.

Fíjate en cómo está hecho:
- el ritmo es el 3-3-2 de los hats;
- la frase de los compases 1–2 **pregunta** (acaba en Sol) y la de 3–4 **contesta** (acaba en Mi, con tensión);
- se mueve casi por grados y no pasa de una 6ª de registro;
- el Reb (2ª bemol de Do) y el Mi le dan el color oscuro.

**3. Colchón** (Violin Section Trem o susVib, y Cello susvib)
- Acordes largos de 1 compás, muy bajos (volumen de canal 0.3–0.4).
- Entra en el estribillo y en el puente; en la intro, solo los chelos.

**4. Brillo** (Glock)
- Dobla el gancho **una octava arriba**, solo en los estribillos, a volumen 0.25–0.3.
- Es lo que hace que el estribillo "abra".

**Intro y puente**: el arpa toca el acorde arpegiado en semicorcheas de tresillo (pasos de 16 ticks), subiendo, y el gancho entra con el filtro cerrado.

## Cómo escribir un gancho con esencia (no copies el de arriba: escribe el tuyo)

1. **Empieza por la melodía**, no por la batería. Si el gancho no engancha tocado solo, la batería no lo va a salvar.
2. **El ritmo antes que las notas**: elige un ritmo de 2 compases con síncopa (3-3-2, notas que empiezan en semicorcheas impares) y repítelo. Un gancho es un ritmo reconocible con 3–5 alturas distintas.
3. **Pregunta y respuesta**: los compases 1–2 acaban en una nota inestable (5ª, 2ª, 7ª) y los 3–4 cambian solo el final.
4. **Notas de color**: 2ª bemol, 6ª menor, sensible (menor armónica). Una por frase, en sitio fuerte y larga, es lo que da miedo y tristeza.
5. **Deja aire**: al menos un tiempo de silencio cada 2 compases, para la voz del rapero.
6. **Escribe 3 ganchos distintos** en `herramientas/` antes de elegir. Para cada uno, comprueba:
   - el ritmo se repite y es reconocible;
   - el registro no pasa de una 10ª;
   - hay al menos una nota de color;
   - deja silencio;
   - se podría tararear.

   Quédate el que cumpla más y explica por qué en la entrega.
7. **Capas que se contestan**, no capas que tocan lo mismo: los stabs marcan el ritmo, el gancho canta, el colchón da la armonía y el glock solo brilla en el estribillo.
## Arreglo (unos 2:30 a 142 BPM, unos 88 compases)

| Compases | Sección | Qué suena |
|---|---|---|
| 1–8 | Intro | Solo la melodía (filtrada con `low_pass` que se abre por automatización) y el pad. Hats a partir del 5. En el compás 8 todo se para salvo un redoble de hats. |
| 9–24 | Estribillo (hook) | Todo: kick, caja+clap, hats, 808 con slides, melodía + contramelodía. |
| 25–40 | Estrofa | Sin contramelodía y la melodía más baja de volumen o filtrada, para dejar sitio a la voz. 808 más sencillo (menos slides). Variación cada 4 compases. |
| 41–56 | Estribillo | Como el primero, con un redoble distinto. |
| 57–72 | Estrofa 2 | Cambia algo: hats a medio tiempo o con más tresillos, otra variación del 808. |
| 73–80 | Puente/breakdown | Sin kick ni 808, solo la melodía, el pad y hats sueltos. El último medio compás, silencio. |
| 81–88 | Estribillo final y salida | El estribillo y luego el loop se va quitando: primero el 808, luego la batería. |

Antes de cada estribillo, en la última mitad del compás anterior, para el kick y el 808 (deja solo hats o nada). Es el "drop".

## Mezcla de referencia

| Elemento | Volumen | Proceso |
|---|---|---|
| 808 | ~0.85, el más fuerte junto al kick | `distortion` drive 0.35, mix 0.35 |
| Kick | ~0.8 | corto, encima del 808 |
| Caja + clap | ~0.75 | reverb corta (room) al 10–15 % |
| Hats | 0.45–0.55 | `high_pass` 300 Hz, pan ligeramente a un lado |
| Stabs de cuerda | 0.55–0.65 | `high_pass` 150 Hz (violines) / 60 Hz (chelos), reverb de sala al 15 % |
| Gancho (flauta o piano) | 0.6–0.7, lo más presente después de la batería | reverb grande y oscura (Dragonfly Hall) al 20–30 %, delay de 3/4 de tiempo al 15 % |
| Colchón | 0.3–0.4 | `high_pass` 200 Hz, `low_pass` 5 kHz, reverb al 35 % |
| Glock | 0.25–0.3 | reverb al 30 % |

**Imagen estéreo** (un beat en mono suena pequeño y barato). Los samples estéreo ya suenan abiertos; además:
- violines de los stabs en pan −0.3 y chelos en +0.2;
- hats en +0.15 y aro/percs en −0.25;
- glock en +0.35;
- colchón y reverbs abiertos;
- kick, caja, 808 y gancho **en el centro**.

**Master (volumen profesional)**:
- `compressor` threshold −12, ratio 2, attack 30 ms, release 150 ms;
- después `limiter` ceiling_db −1, release_ms 80 y **gain_db 5–8**.

Sube gain_db hasta que `analyze_mix` dé un **RMS del master entre −10 y −8 dB en el estribillo** (es el volumen de un drill publicado) con el pico en −1 dB. Si el 808 se ensucia al subir, baja el volumen del 808 o su distortion antes que el gain_db.

Comprueba con `analyze_audio`:
- el 808 y el kick dominan los graves (la tónica del 808 por debajo de 60 Hz);
- la caja corta claramente cada compás;
- las partes calladas están limpias, sin ruido de fondo.
