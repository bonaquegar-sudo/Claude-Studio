# Referencia: UK drill (léela entera antes de hacer drill o trap oscuro)

Esto es una base de drill UK escrita nota a nota. Úsala como **referencia de cómo suena el género**: copia la estructura, el groove y las reglas, y luego haz tu propia versión (otra tonalidad, otra melodía, otros detalles). No la entregues tal cual.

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
- **Melodía**:
  - piano Upright KW o Piano FB (FreePats, ver el skill), una octava arriba y con `low_pass` ~6 kHz;
  - o un pad/cuerdas oscuras con el sinte interno (attack lento, `low_pass`);
  - o campanas FM con Dexed.
  - Mejor dos capas que se contestan que una sola tocándolo todo.

## La referencia, nota a nota

142 BPM, Fa menor. Ticks: 96 por negra, 1/16 = 24, compás = 384. "v" = velocity.

Bloque de **2 compases** (0–767) que se repite. Variación obligatoria en los compases 4 y 8 (abajo).

**Kick** (key 60): 0 v1.0 · 336 v0.9 · 384 v1.0 · 456 v0.85 · 528 v0.9 · 720 v0.9

**Caja + clap** (la misma posición en los dos canales): 192 v1.0 · 672 v1.0. Ponla 2–4 ticks tarde (194, 675) para que empuje.

**Aro/ghosts** (Rimshot o caja muy floja): 312 v0.3 · 600 v0.25 · 744 v0.3

**Hats cerrados** (len 12, alterna fuerte/débil ±0.08 al azar, ±2 ticks de humanización):
- compás 1: 0 v0.8 · 72 v0.55 · 144 v0.7 · 192 v0.6 · 264 v0.55 · 336 v0.75
- compás 2: 384 v0.8 · 456 v0.55 · 528 v0.7 · 576 v0.6 · **tresillo** 624 v0.45 · 640 v0.5 · 656 v0.55 · 672 v0.7 · 720 v0.6 · **redoble 1/32** 744 v0.5 · 756 v0.6
- En la repetición cambia el redoble de sitio: tresillos de 1/16 (pasos de 16 ticks) antes de la caja del compás 1 (144, 160, 176) o redobles de 1/32 al final (pasos de 12 ticks). Varía la key de los redobles (58, 60, 62, 64) para que suban de tono.

**Hat abierto** (len 48): 600 v0.5, solo cada 4 compases.

**808** (keys reales: F1 = 29, Ab1 = 32, C2 = 36, Eb2 = 39, F2 = 41):

| start | len | key | qué hace |
|---|---|---|---|
| 0 | 324 | 29 (F1) | tónica larga, deja aire antes del kick 336 |
| 336 | 40 | 29 | golpe corto con el kick |
| 384 | 64 | 32 (Ab1) | |
| 456 | 64 | 32 | |
| 528 | 180 | 36 (C2) | se mantiene hasta 708 |
| 680 | 64 | 41 (F2) | **empieza antes de que acabe C2: slide hacia arriba**, llega con la caja del 672 |
| 720 | 48 | 29 (F1) | **empieza antes de que acabe F2 (744): slide de vuelta a la tónica** |

Repetición (768–1535): igual hasta el 528, pero el 808 baja en vez de subir: 528 len 150 key 39 (Eb2) y 640 len 120 key 34 (Bb1). Así **desliza hacia abajo**.

**Acordes** (1 por compás, medio tiempo): Fm – Dbmaj7 – Bbm – C (la V mayor de la menor armónica, muy de drill). Notas en el registro medio (Fm = 53 56 60, Db = 49 53 56 60, Bbm = 46 49 53, C = 48 52 55). Pad o cuerdas muy bajas de volumen, con attack lento.

**Motivo** (piano o campanas, 4 compases, una octava arriba):
- compás 1: 0 C5(72) len 72 · 96 Db5(73) len 48 · 144 C5 len 48 · 192 Ab4(68) len 144
- compás 2: 0 G4(67) len 96 · 144 Ab4 len 48 · 192 F4(65) len 192, y **hueco** hasta el final
- compás 3: igual que el 1, pero acabando en Bb4(70)
- compás 4: 0 C5 len 96 · 192 E4(64), **la sensible, la nota más fría**, len 192

Velocidades entre 0.55 y 0.8. Suelta o adelanta alguna nota 3–6 ticks para que no suene a máquina.

**Contramelodía** (opcional, en el estribillo): pizzicato o campana con notas sueltas en los huecos del motivo (Ab5, G5, F5), muy seca.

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
| Melodía | 0.5–0.6 | `low_pass` 6–8 kHz, reverb grande y oscura (Dragonfly Hall) al 20–30 % |
| Pad | 0.3 | `low_pass` 3–4 kHz, por debajo de todo |

Master: compresor suave y limitador, con picos a −1 dB.

Comprueba con `analyze_audio`:
- el 808 y el kick dominan los graves (la tónica del 808 por debajo de 60 Hz);
- la caja corta claramente cada compás;
- las partes calladas están limpias, sin ruido de fondo.
