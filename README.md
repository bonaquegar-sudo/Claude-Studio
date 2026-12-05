# Estudio

DAW estilo FL Studio escrito en Rust y controlado al 100 % por Claude Code (MCP). Lo puedes usar a mano y, a la vez, Claude puede hacerlo todo: crear canales, escribir notas, arreglar, mezclar y exportar.

## Instalar

Necesitas Rust (1.91 o superior) y ffmpeg en el PATH (para MP3 y MP4).

```powershell
cargo install --path .
```

Esto deja `estudio.exe` en `%USERPROFILE%\.cargo\bin`.

## Una canción = una carpeta

```powershell
estudio nuevo "C:\Musica\mi-trap"
```

Crea la carpeta con `proyecto.estudio`, `samples/`, `herramientas/`, `plugins/`, `exports/`, `CLAUDE.md`, el skill de géneros y un `.mcp.json` que conecta Claude Code con Estudio. Abre Claude Code en esa carpeta y pídele lo que quieras ("hazme un beat boom bap a 90", "pásalo a trap", "expórtalo a MP3"). La primera vez, Claude Code te pedirá aprobar el servidor `estudio` del proyecto.

Cada carpeta es independiente: las herramientas y los sonidos que Claude crea para una canción no se mezclan con los de otra.

## Usarlo a mano

`estudio` (o `estudio <carpeta>`) abre la app.

- Espacio: play/stop · Ctrl+Z / Ctrl+Y: deshacer/rehacer · Ctrl+S: guardar
- F5: canción · F6: channel rack · F7: piano roll · F9: mezclador

Los ajustes (tema, colores, escala, audio, carpetas de samples, ffmpeg, puerto) están en el menú Ajustes y se guardan en `%APPDATA%\estudio\settings.json`.

## Conectar Claude fuera de una carpeta de proyecto

```powershell
claude mcp add estudio -- "$env:USERPROFILE\.cargo\bin\estudio.exe" mcp
```

## Desarrollo

```powershell
cargo test
```

`cargo test -- --include-ignored` incluye la exportación con ffmpeg.
