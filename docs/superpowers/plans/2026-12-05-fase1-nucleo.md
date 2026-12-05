# Estudio Música IA — Fase 1 (Núcleo) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A working FL-Studio-style DAW in Rust (channel rack, piano roll, playlist, mixer, built-in instruments, save/open, WAV/MP3/MP4 export) that Claude Code fully controls through an MCP server.

**Architecture:** One crate, one binary `estudio`. Every project change is a `Command` applied by one `apply()`; the UI and Claude both emit them. A stateful `Renderer` produces audio identically for live playback (cpal) and export. The app listens on local TCP; `estudio mcp` is a stdio MCP bridge that forwards to it.

**Tech Stack:** Rust 1.91, eframe/egui (latest), cpal, serde + serde_json, hound, symphonia (all codecs), rfd (file dialogs), dirs. ffmpeg (external, already installed) for MP3/MP4.

**Spec:** `docs/superpowers/specs/2026-12-05-estudio-musica-ia-design.md`

## Global Constraints

- Windows first; nothing platform-specific outside cpal/rfd.
- Rust only. No web UI. Add crates with `cargo add`, latest versions.
- The UI never mutates `Project` directly: only through `Command` → `History::apply_batch`. (Anti-goal: an action Claude can't do.)
- The audio callback never locks, allocates in steady state, or waits on the UI.
- Time unit: ticks, `PPQ = 96`; one step (1/16) = 24 ticks. Sample rate from the device; export at 44100.
- IDs (`u32`) are stable and never reused within a project (`Project.next_id`).
- Default TCP port 47800, bound to `127.0.0.1` only.
- MCP over stdio, JSON-RPC 2.0, protocol version `"2025-06-18"`, hand-rolled (initialize, tools/list, tools/call, ping).
- UI text in Spanish.

## Review Focus

1. A batch from Claude with one bad command (unknown id, out-of-range value) → whole batch rejected with an error naming the command index; project unchanged. (Task 1 test `batch_is_atomic`.)
2. A clip/note referring to a deleted pattern/channel → rendering skips it, no panic. (Task 4 test `dangling_refs_render_silence`.)
3. Missing or corrupt sample file → that channel is silent and the error is reported; app keeps running. (Task 2 test `missing_sample_is_silent`.)
4. Tempo changed while playing → playhead keeps its musical position (tick), no jump. (Task 4 test `tempo_change_keeps_tick`.)
5. Claude calls a tool while the app is closed → bridge launches the app and retries; if ffmpeg is missing, export returns a clear Spanish error. (Task 10 test `bridge_reports_unreachable`, Task 5 test `mp3_without_ffmpeg_errors`.)

---

## File Structure

```
Cargo.toml
src/main.rs            arg dispatch: (none) → app, "mcp" → mcp::run()
src/project.rs         Project data model + default project + serde
src/command.rs         Command enum, apply(), History (undo/redo, atomic batches)
src/dsp/mod.rs         Voice trait-free helpers: Adsr, Biquad, db conversions
src/dsp/synth.rs       subtractive synth voice
src/dsp/drums.rs       synthesized kick/snare/clap/hat/808
src/dsp/sampler.rs     sample decoding (symphonia) + sampler voice
src/dsp/effects.rs     EQ, compressor, reverb, delay, distortion, filter
src/render.rs          Renderer: sequencing, voices, mixer, meters
src/export.rs          WAV (hound), MP3/MP4 (ffmpeg), analyze_mix
src/audio.rs           cpal stream + transport handle
src/settings.rs        Settings struct, load/save JSON
src/server.rs          TCP JSON-line server + Request enum + dispatch on UI thread
src/mcp.rs             stdio MCP bridge
src/ui/mod.rs          App (eframe::App), window layout, request pump
src/ui/theme.rs        FL-like visuals from Settings
src/ui/widgets.rs      knob, fader, step button, meter
src/ui/toolbar.rs      transport, BPM, pattern selector, master meter, Claude status
src/ui/browser.rs      left panel: presets, samples, projects
src/ui/channel_rack.rs
src/ui/piano_roll.rs
src/ui/playlist.rs
src/ui/mixer.rs
src/ui/settings_window.rs
.claude/skills/estudio-beats/SKILL.md   genre recipes for Claude
README.md              build, run, register MCP
```

---

### Task 1: Project model, commands, undo

**Files:**
- Create: `Cargo.toml`, `src/main.rs`, `src/project.rs`, `src/command.rs`, `.gitignore` (`/target`)
- Test: inline `#[cfg(test)] mod tests` in `src/command.rs`

**Interfaces:**
- Produces (`project.rs`, all `#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]`):
  ```rust
  pub const PPQ: u32 = 96; pub const STEP: u32 = 24;
  pub struct Project { pub tempo: f32, pub beats_per_bar: u8, pub swing: f32 /*0..1*/,
      pub channels: Vec<Channel>, pub patterns: Vec<Pattern>, pub tracks: Vec<PlaylistTrack>,
      pub clips: Vec<Clip>, pub mixer: Vec<MixerTrack> /*index 0 = master*/, pub next_id: u32 }
  pub struct Channel { pub id: u32, pub name: String, pub instrument: Instrument,
      pub volume: f32, pub pan: f32, pub mute: bool, pub mixer_track: usize, pub color: [u8;3] }
  #[serde(tag = "type", rename_all = "snake_case")]
  pub enum Instrument { Synth(SynthParams), Drum { kind: DrumKind, tune: f32, decay: f32 },
      Sampler { path: PathBuf, root_key: u8 } }
  pub struct SynthParams { pub osc1: Wave, pub osc2: Wave, pub osc2_detune: f32 /*semitones*/,
      pub osc_mix: f32, pub attack: f32, pub decay: f32, pub sustain: f32, pub release: f32 /*seconds*/,
      pub cutoff: f32 /*Hz*/, pub resonance: f32, pub glide: f32 }
  pub enum Wave { Sine, Saw, Square, Triangle, Noise }
  pub enum DrumKind { Kick, Snare, Clap, HatClosed, HatOpen, Bass808 }
  pub struct Pattern { pub id: u32, pub name: String, pub length_steps: u32, pub notes: Vec<Note> }
  pub struct Note { pub channel: u32, pub start: u32, pub len: u32, pub key: u8, pub velocity: f32 }
  pub struct PlaylistTrack { pub name: String, pub mute: bool }
  pub struct Clip { pub id: u32, pub track: usize, pub start: u32, pub len: u32, pub source: ClipSource }
  #[serde(tag = "type", rename_all = "snake_case")]
  pub enum ClipSource { Pattern { pattern: u32 }, Audio { path: PathBuf, offset: u32 } }
  pub struct MixerTrack { pub name: String, pub volume: f32 /*linear*/, pub pan: f32, pub mute: bool,
      pub solo: bool, pub effects: Vec<Effect> }
  #[serde(tag = "type", rename_all = "snake_case")]
  pub enum Effect { Eq { low_db: f32, mid_db: f32, high_db: f32 },
      Compressor { threshold_db: f32, ratio: f32, attack_ms: f32, release_ms: f32 },
      Reverb { size: f32, mix: f32 }, Delay { time_beats: f32, feedback: f32, mix: f32 },
      Distortion { drive: f32, mix: f32 }, Filter { mode: FilterMode, cutoff: f32, resonance: f32 } }
  pub enum FilterMode { LowPass, HighPass, BandPass }
  impl Project { pub fn new_default() -> Self; pub fn song_len_ticks(&self) -> u32;
      pub fn pattern(&self, id: u32) -> Option<&Pattern>; pub fn channel(&self, id: u32) -> Option<&Channel> }
  ```
  A "step" in the channel rack is just a `Note` with `len == STEP`, `start % STEP == 0`, `key == 60`.
  `new_default()`: tempo 140, 4/4, channels Kick, Snare, Clap, Hat (drums) + "Synth" (saw), one 16-step pattern "Patrón 1", 8 playlist tracks, mixer = master + 8 tracks, each channel routed to its own mixer track 1..=5.
- Produces (`command.rs`):
  ```rust
  #[derive(Clone, Debug, Serialize, Deserialize)] #[serde(tag = "op", rename_all = "snake_case")]
  pub enum Command {
      SetTempo { bpm: f32 }, SetSwing { amount: f32 },
      AddChannel { name: String, instrument: Instrument, mixer_track: Option<usize> },
      RemoveChannel { id: u32 },
      SetChannel { id: u32, name: Option<String>, instrument: Option<Instrument>, volume: Option<f32>,
                   pan: Option<f32>, mute: Option<bool>, mixer_track: Option<usize> },
      AddPattern { name: String, length_steps: u32 }, RemovePattern { id: u32 },
      SetPattern { id: u32, name: Option<String>, length_steps: Option<u32> },
      ToggleStep { pattern: u32, channel: u32, step: u32 },
      AddNotes { pattern: u32, notes: Vec<Note> },
      RemoveNotes { pattern: u32, channel: Option<u32>, from: u32, to: u32, key: Option<u8> },
      AddClip { track: usize, start: u32, len: Option<u32>, source: ClipSource },
      MoveClip { id: u32, track: usize, start: u32 }, RemoveClip { id: u32 },
      SetMixer { track: usize, name: Option<String>, volume: Option<f32>, pan: Option<f32>,
                 mute: Option<bool>, solo: Option<bool> },
      AddEffect { track: usize, effect: Effect }, SetEffect { track: usize, index: usize, effect: Effect },
      RemoveEffect { track: usize, index: usize },
  }
  pub fn apply(p: &mut Project, c: Command) -> Result<Option<u32>, String>; // Some(id) when created
  pub struct History { pub project: Project, undo: Vec<Project>, redo: Vec<Project>, pub limit: usize, pub version: u64 }
  impl History { pub fn new(p: Project, limit: usize) -> Self;
      pub fn apply_batch(&mut self, cmds: Vec<Command>) -> Result<Vec<Option<u32>>, String>; // atomic, one undo step, bumps version
      pub fn undo(&mut self) -> bool; pub fn redo(&mut self) -> bool; pub fn replace(&mut self, p: Project) }
  ```
  Validation in `apply`: unknown ids → `Err("canal 7 no existe")`-style Spanish messages; tempo 20..=999; volume/mix 0..=2; pan -1..=1; key 0..=127; mixer index in range. Batch error format: `"orden {i}: {msg}"`. `AddClip` with `len: None` uses the pattern length (pattern) or file length is resolved later (audio → 4 bars default).

- [ ] **Step 1:** `git init`, `cargo init --name estudio`, `cargo add serde --features derive serde_json`. Commit.
- [ ] **Step 2: Write failing tests** in `command.rs`:
  - `default_project_roundtrips_json`: `serde_json` to string and back equals original.
  - `toggle_step_adds_then_removes`: toggling step 4 on Kick adds `Note{start:96,len:24,key:60}`; toggling again removes it.
  - `add_channel_returns_new_id`: id == previous `next_id`, ids never reused after `RemoveChannel` + `AddChannel`.
  - `remove_channel_drops_its_notes`.
  - `batch_is_atomic`: `[SetTempo{90}, SetChannel{id:9999,..}]` → `Err` starting `"orden 1:"`, tempo still 140.
  - `undo_redo_batch`: a 3-command batch undoes in one `undo()`; `redo()` restores; new batch clears redo.
  - `command_json_shape`: `serde_json::from_str::<Command>(r#"{"op":"set_tempo","bpm":90}"#)` works.
- [ ] **Step 3:** `cargo test` → FAIL (not defined).
- [ ] **Step 4:** Implement `project.rs` and `command.rs` per Interfaces. `main.rs` just `mod`s and prints nothing yet.
- [ ] **Step 5:** `cargo test` → all PASS. Commit `feat: modelo de proyecto y órdenes con deshacer`.

### Task 2: Instruments (synth, drums, sampler)

**Files:** Create `src/dsp/mod.rs`, `src/dsp/synth.rs`, `src/dsp/drums.rs`, `src/dsp/sampler.rs`. Test inline.

**Interfaces:**
- Consumes: `SynthParams`, `Wave`, `DrumKind`, `Instrument` from Task 1.
- Produces:
  ```rust
  // dsp/mod.rs
  pub fn midi_to_hz(key: f32) -> f32; pub fn db_to_lin(db: f32) -> f32; pub fn lin_to_db(x: f32) -> f32;
  pub struct Adsr { .. } impl Adsr { pub fn new(a,d,s,r: f32, sr: f32) -> Self; pub fn note_off(&mut self);
      pub fn next(&mut self) -> f32; pub fn done(&self) -> bool }
  pub struct Biquad { .. } impl Biquad { pub fn lowpass/highpass/bandpass/peak/lowshelf/highshelf(..sr) -> Self; pub fn process(&mut self, x: f32) -> f32 }
  /// One sounding note of any instrument. Mono output; panning is done by the renderer.
  pub enum Voice { Synth(synth::SynthVoice), Drum(drums::DrumVoice), Sample(sampler::SampleVoice) }
  impl Voice { pub fn new(inst: &Instrument, key: u8, velocity: f32, sr: f32, samples: &SampleCache) -> Option<Voice>;
      pub fn note_off(&mut self); pub fn next(&mut self) -> f32; pub fn done(&self) -> bool }
  // dsp/sampler.rs
  pub struct SampleCache(HashMap<PathBuf, Arc<Sample>>); pub struct Sample { pub data: Vec<f32> /*mono*/, pub sr: u32 }
  pub fn decode_file(path: &Path) -> Result<Sample, String>;   // symphonia, downmix to mono
  impl SampleCache { pub fn ensure(&mut self, path: &Path) -> Result<(), String>; pub fn get(&self, p: &Path) -> Option<Arc<Sample>> }
  ```
  Drums: kick = sine with pitch envelope 150→50 Hz × `tune`; snare = tone 180 Hz + noise through bandpass; clap = 3 noise bursts 10 ms apart + tail; hats = highpassed noise (closed ~50 ms, open ~300 ms × `decay`); 808 = sine at note pitch with long decay + soft clip. Drums ignore note-off. Sampler plays at rate `2^((key-root_key)/12) * sample.sr/sr`, linear interpolation.

- [ ] **Step 1:** `cargo add symphonia --features all`. Write failing tests:
  - `every_instrument_makes_finite_nonsilent_sound`: for each `DrumKind` and each `Wave`, render 0.5 s; peak > 0.05, all samples finite, peak ≤ 1.5.
  - `synth_releases_to_done`: note_off after 0.1 s, release 0.2 s → `done()` within 0.35 s.
  - `drum_voices_finish`: every drum `done()` within 3 s.
  - `missing_sample_is_silent`: `Voice::new(Sampler{path:"no_existe.wav"..})` → `None`; `SampleCache::ensure` → `Err`.
  - `sampler_pitch`: a generated 440 Hz sine sample at root 69 played at key 81 has ~880 Hz (count zero crossings ±2%).
- [ ] **Step 2:** `cargo test dsp` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `cargo test dsp` → PASS. Commit `feat: instrumentos integrados`.

### Task 3: Effects

**Files:** Create `src/dsp/effects.rs`. Test inline.

**Interfaces:**
- Consumes: `Effect`, `FilterMode` (Task 1); `Biquad`, `db_to_lin` (Task 2).
- Produces:
  ```rust
  pub struct FxUnit { .. } // stateful, stereo
  impl FxUnit { pub fn new(e: &Effect, sr: f32, tempo: f32) -> Self;
      pub fn update(&mut self, e: &Effect, tempo: f32); // keep state (delay lines, envelopes) when params change
      pub fn process(&mut self, l: f32, r: f32) -> (f32, f32) }
  ```
  Reverb: Freeverb-style (8 combs + 4 allpasses per side, preallocated). Delay buffer preallocated for 4 s. Compressor: peak envelope follower, gain in dB domain.
- [ ] **Step 1: Failing tests:** `effects_stay_finite_on_impulse_and_silence` (every variant, 2 s, all finite); `eq_zero_db_is_transparent` (within 1e-3 after settling); `compressor_reduces_loud_signal` (0 dBFS sine, threshold -20, ratio 4 → output RMS lower by > 6 dB); `delay_echo_at_time` (impulse; echo at `time_beats*60/tempo` s ±1 ms); `update_keeps_delay_tail` (change mix mid-tail, tail still non-zero).
- [ ] **Step 2:** run → FAIL. **Step 3:** implement. **Step 4:** run → PASS. Commit `feat: efectos`.

### Task 4: Renderer

**Files:** Create `src/render.rs`. Test inline.

**Interfaces:**
- Consumes: Tasks 1–3.
- Produces:
  ```rust
  #[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)] #[serde(tag = "mode", rename_all = "snake_case")]
  pub enum PlayMode { Pattern { id: u32 }, Song }
  pub struct Meter { pub peak: f32, pub rms: f32 } // linear, since last take
  pub struct Renderer { .. }
  impl Renderer {
      pub fn new(sr: u32) -> Self;
      pub fn set_project(&mut self, p: Arc<Project>, samples: Arc<SampleCache>); // rebuilds FxUnits by update(), keeps voices
      pub fn set_mode(&mut self, m: PlayMode); pub fn play(&mut self); pub fn stop(&mut self); // stop = all notes off
      pub fn seek(&mut self, tick: f64); pub fn tick(&self) -> f64; pub fn playing(&self) -> bool;
      pub fn process(&mut self, out: &mut [f32]); // interleaved stereo; silence + effect tails when stopped
      pub fn meters(&mut self) -> Vec<Meter>; // per mixer track, index 0 = master; resets peaks
  }
  ```
  Position is kept in ticks (f64); tick advance per frame = `tempo/60*PPQ/sr`, recomputed each block → tempo change keeps tick. Pattern mode loops the pattern length; Song mode plays clips (pattern clips loop their pattern inside `len`; audio clips stream the decoded sample from `offset`) and stops at `song_len_ticks()`. Swing delays odd steps by `swing * STEP/2`. Note-on/off scheduled sample-accurately inside the block. Voices: preallocated `Vec` capacity 128, oldest stolen. Channel → volume/pan/mute → mixer track → effects → volume/pan → master (index 0, its effects, then hard clip at ±1.0). Solo: if any track (1..) soloed, non-soloed tracks mute. Missing pattern/channel/sample → skipped.
- [ ] **Step 1: Failing tests** (use `Renderer::new(44100)`, pattern mode on default pattern):
  - `step_zero_sounds_at_frame_zero`: kick step 0 → |sample| > 0.05 within first 64 frames.
  - `step_timing_at_120bpm`: only a kick at step 4, tempo 120 → silence before frame 22050 − 64, sound right after (step 4 = 1 beat = 0.5 s).
  - `pattern_loops`: 16-step pattern at 120 bpm, kick on step 0 → second onset near frame 88200.
  - `mute_and_solo`: muted channel → silence; solo on another mixer track → first track silent.
  - `tempo_change_keeps_tick`: play 1 s, read tick, `set_project` with doubled tempo, tick unchanged right after.
  - `dangling_refs_render_silence`: clip pointing to pattern 999 and note on channel 999 in Song mode → no panic, output finite.
  - `song_mode_stops_at_end`.
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS. Commit `feat: motor de render`.

### Task 5: Export and mix analysis

**Files:** Create `src/export.rs`. Test inline.

**Interfaces:**
- Consumes: `Renderer`, `PlayMode`, `Meter` (Task 4).
- Produces:
  ```rust
  #[derive(Clone, Copy, Debug, Serialize, Deserialize)] #[serde(rename_all = "lowercase")]
  pub enum Format { Wav, Mp3, Mp4 }
  pub fn render_offline(p: &Project, s: Arc<SampleCache>, mode: PlayMode, sr: u32) -> Vec<f32>; // + 2 s tail
  pub fn export(p: &Project, s: Arc<SampleCache>, mode: PlayMode, path: &Path, fmt: Format, ffmpeg: &Path) -> Result<(), String>;
  #[derive(Serialize)] pub struct TrackLevels { pub track: usize, pub name: String, pub peak_db: f32, pub rms_db: f32 }
  pub fn analyze_mix(p: &Project, s: Arc<SampleCache>, mode: PlayMode) -> Vec<TrackLevels>; // whole render, every mixer track
  ```
  WAV: hound, 44100, 24-bit int stereo. MP3: write temp WAV then `ffmpeg -y -i tmp.wav -codec:a libmp3lame -b:a 320k out`. MP4: `ffmpeg -y -f lavfi -i color=c=0x1e2226:s=1280x720 -i tmp.wav -filter_complex "[1:a]showwaves=s=1280x720:mode=cline:colors=<accent>[w];[0:v][w]overlay" -shortest -c:v libx264 -pix_fmt yuv420p -c:a aac -b:a 320k out`. ffmpeg missing → `Err("No se encontró ffmpeg en <ruta>. Configúralo en Ajustes.")`. Use `std::process::Command`, capture stderr into the error.
- [ ] **Step 1:** `cargo add hound`. Failing tests: `wav_roundtrip_length` (hound reads back, frames ≥ song length); `mp3_without_ffmpeg_errors` (ffmpeg path `no_existe.exe` → Err containing "ffmpeg"); `mp3_and_mp4_export` (`#[ignore]` unless ffmpeg on PATH: files exist and are > 1 KB); `analyze_mix_reports_master_and_silent_tracks` (master peak_db > -30, unused track = `-inf` serialized as `-120.0` floor).
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS (`cargo test -- --include-ignored export` locally too). Commit `feat: exportar WAV/MP3/MP4 y análisis de mezcla`.

### Task 6: Live audio + settings

**Files:** Create `src/audio.rs`, `src/settings.rs`. Test inline (settings only).

**Interfaces:**
- Produces:
  ```rust
  // settings.rs
  #[derive(Clone, Serialize, Deserialize)] #[serde(default)]
  pub struct Settings { pub accent: [u8;3] /*default [0x3d,0xd6,0xa8] — the personal touch: mint instead of FL orange*/,
      pub background: [u8;3] /*[0x2b,0x30,0x34]*/, pub ui_scale: f32 /*1.0*/, pub font_size: f32 /*13.0*/,
      pub audio_device: Option<String>, pub buffer_size: u32 /*512*/, pub default_bpm: f32 /*140*/,
      pub autosave_minutes: u32 /*5, 0 = off*/, pub sample_dirs: Vec<PathBuf>, pub ffmpeg_path: PathBuf /*"ffmpeg"*/,
      pub port: u16 /*47800*/, pub undo_limit: usize /*100*/ }
  impl Settings { pub fn path() -> PathBuf /*dirs::config_dir()/estudio/settings.json*/; pub fn load() -> Self /*defaults if missing or corrupt*/; pub fn save(&self) -> Result<(), String> }
  // audio.rs
  pub enum AudioMsg { Project(Arc<Project>, Arc<SampleCache>), Mode(PlayMode), Play, Stop, Seek(f64) }
  pub struct Audio { pub tx: mpsc::Sender<AudioMsg>, pub status: Arc<AudioStatus>, _stream: cpal::Stream }
  pub struct AudioStatus { pub tick: AtomicU64 /*f64 bits*/, pub playing: AtomicBool, pub meters: Mutex<Vec<Meter>> /*audio thread uses try_lock only*/ }
  impl Audio { pub fn start(s: &Settings) -> Result<Audio, String>; pub fn devices() -> Vec<String> }
  ```
  Callback: drain `try_recv` messages into the owned `Renderer`, `process`, publish tick/playing, `try_lock` meters. Old `Arc<Project>` drops happen on the audio thread — acceptable for phase 1 (`// ponytail: Arc drop on audio thread may free memory; move drops to a GC channel if clicks appear`).
- [ ] **Step 1:** `cargo add cpal dirs`. Failing test `settings_corrupt_file_gives_defaults` (load from a temp file with `"{oops"` → defaults; add `fn load_from(path)` used by `load`).
- [ ] **Step 2:** FAIL → **Step 3:** implement → **Step 4:** PASS.
- [ ] **Step 5: Manual check:** temporary `main` that starts `Audio`, sends default project + `Play`, sleeps 3 s → you hear the default pattern. Commit `feat: audio en directo y ajustes`.

### Task 7: App shell, theme, toolbar, browser, settings window

**Files:** Create `src/ui/mod.rs`, `ui/theme.rs`, `ui/widgets.rs`, `ui/toolbar.rs`, `ui/browser.rs`, `ui/settings_window.rs`; modify `src/main.rs`.

**Interfaces:**
- Consumes: `History`, `Command`, `Audio`, `Settings`, `SampleCache`.
- Produces:
  ```rust
  pub struct App { pub history: History, pub settings: Settings, pub audio: Option<Audio>, pub samples: Arc<SampleCache>,
      pub file: Option<PathBuf>, pub current_pattern: u32, pub mode: PlayMode, pub windows: Windows,
      pub claude_activity: Option<(String, Instant)>, pub requests: mpsc::Receiver<server::Pending>, pub last_sent_version: u64 }
  pub struct Windows { pub channel_rack: bool, pub piano_roll: Option<u32 /*channel*/>, pub playlist: bool, pub mixer: bool, pub settings: bool }
  impl App { pub fn exec(&mut self, cmds: Vec<Command>) -> Result<Vec<Option<u32>>, String>; // the ONLY mutation path; pushes project to audio, loads new sample paths
      pub fn new_project(&mut self); pub fn open(&mut self, p: &Path) -> Result<(), String>; pub fn save(&mut self, p: Option<&Path>) -> Result<PathBuf, String> }
  // widgets.rs
  pub fn knob(ui, value: &mut f32, range: RangeInclusive<f32>, label: &str) -> Response; // drag vertical, double-click resets
  pub fn fader(ui, value: &mut f32, height: f32) -> Response; pub fn meter(ui, m: &Meter, height: f32);
  pub fn step_button(ui, on: bool, accent: bool /*every 4th group darker like FL*/) -> Response;
  ```
  Widgets return `changed()`; callers turn changes into `Command`s and call `exec`. Layout per spec: top toolbar (menu Archivo: Nuevo/Abrir/Guardar/Guardar como/Exportar WAV-MP3-MP4; transport ▶ ■, pattern/song toggle, BPM drag value, pattern selector, master meter, CPU-less Claude indicator "Claude: <acción>" for 3 s after a remote request), left browser panel (presets list = built-in instruments, samples from `sample_dirs` — click adds a channel), central area hosts the playlist, floating `egui::Window`s for the rest. Keys: Space play/stop, Ctrl+Z / Ctrl+Y, Ctrl+S, F5 playlist, F6 channel rack, F7 piano roll, F9 mixer. Autosave to `<config>/estudio/autosave.estudio` every `autosave_minutes`. Theme: dark FL-like greys from `background`, accent for selection/active steps/playhead, `ui_scale` via `ctx.set_pixels_per_point`.
- [ ] **Step 1:** `cargo add eframe rfd`. Implement; `main.rs` without args runs `eframe::run_native("Estudio", ..)` at 1400×850.
- [ ] **Step 2: Manual check:** `cargo run` → window opens dark FL-like; Space plays the default pattern; BPM drag changes tempo audibly; Settings window changes accent live and persists after restart; Ctrl+S saves `.estudio`, reopen restores. Commit `feat: ventana principal, tema y ajustes`.

### Task 8: Channel rack + piano roll

**Files:** Create `src/ui/channel_rack.rs`, `src/ui/piano_roll.rs`.

**Interfaces:**
- Consumes: `App::exec`, widgets (Task 7).
- Produces: `pub fn channel_rack(app: &mut App, ctx: &egui::Context)`, `pub fn piano_roll(app: &mut App, ctx: &egui::Context)`.
  Channel rack (FL layout): per row mute LED, pan knob, volume knob, mixer-track number, name button (click → instrument params window with knobs for SynthParams / drum tune+decay / sampler file), 16 (or `length_steps`) step buttons → `ToggleStep`; "+" adds a channel. Steps with notes that aren't plain steps show as a mini piano-roll strip (click opens piano roll). Piano roll: keyboard on the left (C notes labelled), grid snap 1/16 (selector 1/4..1/32), left-click add note (length = last used), drag to move/resize, right-click delete, velocity lane at the bottom, playhead line in accent. Each gesture ends in one `exec` batch (drag = one `RemoveNotes`+`AddNotes` batch on release).
- [ ] **Step 1:** implement channel rack. **Step 2:** manual check: toggle steps while playing, hear it immediately; Ctrl+Z reverts a toggle.
- [ ] **Step 3:** implement piano roll. **Step 4:** manual check: draw a melody on Synth, move/resize/delete notes, undo works. Commit `feat: channel rack y piano roll`.

### Task 9: Playlist + mixer

**Files:** Create `src/ui/playlist.rs`, `src/ui/mixer.rs`.

**Interfaces:**
- Produces: `pub fn playlist(app: &mut App, ui: &mut egui::Ui)` (central panel), `pub fn mixer(app: &mut App, ctx: &egui::Context)`.
  Playlist: bar ruler (click = seek, switches to Song mode), track headers, clips drawn as colored blocks with pattern name and mini note preview; left-click empty space places the current pattern (`AddClip`), drag moves (`MoveClip`), right-click deletes; dropping a sample from the browser adds an audio clip with waveform. Horizontal zoom with Ctrl+wheel. Mixer: master + tracks as vertical strips: name, meter (from `AudioStatus.meters`), fader, pan knob, mute/solo; selected track shows its effect slots on the right with add (combo of the 6 effects), per-effect knobs (`SetEffect`), remove.
- [ ] **Step 1:** implement playlist. **Step 2:** manual: place pattern clips, play song mode, playhead moves, song ends.
- [ ] **Step 3:** implement mixer. **Step 4:** manual: add reverb to snare track and hear it; meters move; solo works. Commit `feat: playlist y mezclador`.

### Task 10: Claude connection (TCP server + MCP bridge)

**Files:** Create `src/server.rs`, `src/mcp.rs`; modify `src/main.rs`, `src/ui/mod.rs` (pump requests each frame). Test inline.

**Interfaces:**
- Produces:
  ```rust
  // server.rs — wire format: one JSON object per line both ways.
  // request {"id":1,"method":"apply","params":{...}} → response {"id":1,"result":...} | {"id":1,"error":"..."}
  #[derive(Deserialize)] #[serde(tag = "method", content = "params", rename_all = "snake_case")]
  pub enum Request {
      GetProject { section: Option<String> /*"channels"|"patterns"|"playlist"|"mixer"*/ },
      Apply { commands: Vec<Command> },            // result: {"ids":[...], "version":n}
      Undo, Redo, ListSounds,                      // instruments + preset params + sample files (recursive in sample_dirs)
      Transport { action: String /*"play"|"stop"|"seek"*/, tick: Option<f64>, mode: Option<PlayMode> },
      Export { path: PathBuf, format: Format, mode: Option<PlayMode> },
      AnalyzeMix { mode: Option<PlayMode> },
      Save { path: Option<PathBuf> }, Open { path: PathBuf }, New,
  }
  pub struct Pending { pub req: Request, pub reply: mpsc::Sender<Result<serde_json::Value, String>> }
  pub fn spawn(port: u16, ctx: egui::Context) -> Result<mpsc::Receiver<Pending>, String>; // thread per connection; requests ctx.request_repaint()
  pub fn handle(app: &mut App, req: Request) -> Result<serde_json::Value, String>; // runs on UI thread; Export/AnalyzeMix render on a worker thread and reply when done
  // mcp.rs
  pub fn run() -> std::io::Result<()>;          // stdio loop
  pub fn tools() -> serde_json::Value;           // tools/list payload with JSON Schemas
  pub fn call(port: u16, tool: &str, args: Value) -> Result<Value, String>;
  ```
  Port in use → app shows a toast "Puerto 47800 ocupado: Claude no podrá conectar" and keeps running. MCP tools (names = Claude-facing): `get_project`, `apply`, `undo`, `redo`, `list_sounds`, `transport`, `export`, `analyze_mix`, `save_project`, `open_project`, `new_project`. The `apply` tool description embeds the full list of `op`s with their fields and units (ticks, PPQ 96, STEP 24, key 60 = C4, volume linear 0..2) so Claude needs no other docs. `call`: connect `127.0.0.1:port`; on failure spawn `current_exe()` with no args (detached) and retry every 500 ms up to 10 s, then `Err("No puedo conectar con Estudio en el puerto {port}")`. Tool results returned as MCP `content: [{type:"text", text: <json>}]`, errors with `isError: true`.
- [ ] **Step 1: Failing tests:** `request_json_shapes` (parse `{"method":"apply","params":{"commands":[{"op":"set_tempo","bpm":90}]}}`); `tools_list_has_all_tools` (11 names, each has `inputSchema`); `mcp_initialize_response` (feed an initialize request line to the handler fn, protocolVersion `"2025-06-18"`, `capabilities.tools` present); `bridge_reports_unreachable` (`call` on a closed port with spawning disabled via a `spawn: bool` param → Err containing "No puedo conectar").
- [ ] **Step 2:** FAIL → **Step 3:** implement → **Step 4:** PASS.
- [ ] **Step 5: Manual end-to-end:** `cargo build --release`; `claude mcp add estudio -- "<repo>\target\release\estudio.exe" mcp`; in a new Claude Code session ask "pon el tempo a 90 y haz un patrón de batería boom bap" → the app opens, steps appear live, the toolbar shows "Claude: apply", Ctrl+Z undoes Claude's whole batch. Commit `feat: conexión con Claude Code vía MCP`.

### Task 11: Genre skill, README, first beats

**Files:** Create `.claude/skills/estudio-beats/SKILL.md`, `README.md`.

**Interfaces:**
- Consumes: the MCP tools (Task 10).
- Produces: `SKILL.md` with frontmatter `name: estudio-beats`, description "Use when making beats, songs or remixes in Estudio (the Rust DAW) via its MCP tools". Body: workflow (get_project → plan → apply in batches per section → analyze_mix → adjust levels so master peak ≈ -1 dB and nothing clips → export when asked), and one recipe per genre: trap, boom bap, jazz rap, lo-fi, breakbeat, drum & bass, R&B, reggaeton, house — each with BPM range, swing, kick/snare/hat step grids (as step numbers), 808/bass approach, typical chords as MIDI keys, sound choices from the built-in instruments, arrangement in bars (intro/verse/hook). README: build, run, register MCP (exact command from Task 10), where settings live, ffmpeg requirement.
- [ ] **Step 1:** write both files.
- [ ] **Step 2: Acceptance:** in a fresh Claude Code session in this folder ask for a trap beat and a boom bap beat (16+ bars, arranged in the playlist), export each to MP3 → both play correctly in an external player and sound like their genre. Commit `docs: skill de géneros y README`.

---

## Spec coverage check

| Spec item | Task |
|---|---|
| Commands as single mutation path, undo | 1, 7 |
| Instruments: synth, drums, sampler | 2 |
| Effects: EQ, comp, reverb, delay, distortion, filter | 3 |
| Same render live/export | 4, 5, 6 |
| WAV / MP3 / MP4 | 5 |
| FL-like UI: toolbar, browser, playlist, channel rack, piano roll, mixer | 7, 8, 9 |
| Settings (theme, scale, audio, BPM, autosave, samples, ffmpeg, port) | 6, 7 |
| `estudio mcp`, tools incl. analyze_mix, list_sounds | 10 |
| Claude status in UI | 7, 10 |
| Genre skill | 11 |
| Phase 2/3 (keybindings, automation, import/remix) | not in this plan |
