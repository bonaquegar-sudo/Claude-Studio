---
name: estudio-beats
description: Use when making beats, songs or remixes in Estudio (the Rust DAW) via its MCP tools — trap, boom bap, jazz rap, lo-fi, breakbeat, drum & bass, R&B, reggaeton, house, or any genre request.
---

# Hacer música en Estudio

## Unidades (las de `apply`)

- Ticks: 96 por negra. Paso de 1/16 = 24. Compás 4/4 = 384. Pasos 0..15 en un patrón de 16.
- Notas MIDI: 60 = C4. `toggle_step` crea una nota key 60 de 1/16 (los drums suenan a su tono con key 60).
- El `bass808` toca la nota real: escríbelo con `add_notes` en keys 24..48 y notas largas (len 96–384).
- Volumen lineal (0.8 por defecto ≈ -2 dB). Pan -1..1.

## Flujo

1. `new_project` o `get_project`. El proyecto nuevo trae Kick(1), Snare(2), Clap(3), Hat(4) y Synth(5), cada uno en su pista del mezclador (1–5), y el Patrón 1.
2. `set_tempo` y `set_swing` del género.
3. Batería en el Patrón 1 (`toggle_step`, o `add_notes` con velocidades variadas para humanizar: hats entre 0.5 y 0.9).
4. Canales nuevos con `add_channel` usando los presets de `list_sounds` (Bajo, Sub, 808, Keys, Pad, Pluck, Lead). Pon cada uno en una pista libre del mezclador (`mixer_track`).
5. Bajo, acordes y melodía en patrones aparte (`add_pattern`), para poder arreglar.
6. Arreglo en la playlist con `add_clip`: intro (4–8 compases), estrofa, estribillo… Una pista por elemento (0 batería, 1 bajo, 2 acordes, 3 melodía).
7. Mezcla (un `peak_db` de 0.0 en el master = está saturando: baja volúmenes de canales o del master): reverb y delay en las pistas melódicas, compresor en la batería, EQ cortando graves (`low_db` negativo) en todo lo que no sea kick o bajo. `analyze_mix` y ajusta hasta tener el master con pico ≈ -1 dB.
8. Automatiza para que el tema respire (`set_automation`): filtro paso bajo que se abre en la intro (efecto filter, param `cutoff` de 300 a 16000 en 4–8 compases), fade de volumen de la pista en las entradas, y `limiter` (ceiling_db -1) en el master al final de la cadena.
9. `transport` con `{"action":"play","mode":{"mode":"song"}}`, luego `save_project` y `export` si te lo piden.

## Recetas por género

Pasos de 0 a 15 (1/16). "K" kick, "S" snare/clap, "H" hat cerrado, "O" hat abierto.

### Trap (130–150 BPM, ritmo a medio tiempo, swing 0)
- K: 0, 7, 10 (variar por compás) · S/clap: 8 · H: todos los pasos, con redobles de 1/32 (notas len 12) al final del compás · O: 14.
- 808: notas largas siguiendo al kick; tónica y quinta, glissandos cortos con notas solapadas.
- Acordes menores oscuros (Pad o Keys), melodía simple con Pluck o Lead. Ej. en La menor: Am (57, 60, 64) – F (53, 57, 60) – C (48, 52, 55) – G (55, 59, 62).

### Boom bap (85–95 BPM, swing 0.3–0.5)
- K: 0, 10 (y 7 a veces) · S: 4, 12 · H: pasos pares, velocidades alternas 0.8/0.55.
- Bajo: Bajo o Sub siguiendo al kick. Sample troceado o Keys con acordes de séptima (Dm7: 50, 53, 57, 60).
- Mezcla: un poco de distorsión suave en la batería (drive 0.2, mix 0.3) para el color de vinilo.

### Jazz rap / Lo-fi (75–90 BPM, swing 0.4–0.6)
- Batería como el boom bap, pero más suave: snare con velocidad 0.6–0.7, hats 0.4–0.7.
- Acordes extendidos con Keys: maj7, m9 (Fmaj7: 53, 57, 60, 64; Em9: 52, 55, 59, 62, 66). ii–V–I: Dm9 – G13 – Cmaj9.
- Efectos: filtro low_pass ~4–6 kHz en el master, reverb mix 0.2–0.3 en las Keys.

### R&B (65–80 BPM, o 130–160 a medio tiempo, swing 0.2)
- K: 0, 3, 10 · clap: 8 en medio tiempo, o 4 y 12 · H: semicorcheas suaves con huecos.
- Acordes con Pad y Keys (maj9, m11), bajo Sub con notas largas. Mucha reverb en el pad.

### Breakbeat (125–140 BPM, swing 0.1)
- K: 0, 10 · S: 4, 12, con notas fantasma en 7 y 15 (velocidad 0.35) · H: corcheas con O en 6.
- Bajo sincopado con Bajo (resonancia alta, cutoff bajo), stabs con Pluck.

### Drum & bass (170–176 BPM)
- K: 0, 10 · S: 4, 12 · H: corcheas rápidas. Sub largo y Pad atmosférico.

### Reggaeton (88–100 BPM)
- Dembow: K 0, 4, 8, 12 · S/clap 3, 6, 11, 14 · H corcheas. Bajo con Sub; acordes menores con Pluck.

### House (120–128 BPM)
- K: 0, 4, 8, 12 · clap: 4, 12 · O: 2, 6, 10, 14 · H cerrado en semicorcheas suaves.
- Bajo en contratiempo, acordes con Pad (filtro low_pass que se abre en el arreglo).

## Remix de una canción del usuario ("pásame esta canción a trap")

1. Copia la canción a `samples/` del proyecto (si te da otra ruta) y llama a `analyze_audio` con su ruta absoluta: te da `bpm`, `first_beat_s` y `key` (tonalidad).
   - El BPM puede salir a la mitad o al doble del real: elige el que encaje con el género (trap 130–150 o medio tiempo 65–75, boom bap 85–95…).
   - Estudio aún no cambia el tempo del audio: el proyecto va al BPM de la canción (o a su doble/mitad, que cuadra igual).
2. `separate_stems` con la misma ruta: devuelve `drums`, `bass`, `other` y `vocals` (WAV en `samples/stems/`). La primera vez instala Demucs y tarda varios minutos; avisa al usuario.
3. `set_tempo` al BPM elegido. Pon los stems que quieras conservar como clips de audio desde el compás 0, alineados con la rejilla: `offset` = `first_beat_s × bpm / 60 × 96` ticks (salta la entrada hasta el primer pulso) y `len` = la duración en ticks (`duration_s × bpm / 60 × 96`).
   - Remix típico: conserva `vocals` (y a veces `other` para la armonía); sustituye `drums` y `bass` por los del género nuevo.
4. Construye el género nuevo encima con la receta de arriba, en la tonalidad de `key`: tónica `key.tonic` (0 = Do … 9 = La), menor si `key.minor`. El bajo y los acordes, en esa escala.
5. Mezcla con `analyze_mix`: baja un poco los stems originales (volumen 0.7–0.8) y deja hueco a la voz con EQ en lo demás.
