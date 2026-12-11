use crate::dsp::effects::FxUnit;
use crate::dsp::sampler::{SampleCache, SampleVoice};
use crate::dsp::Voice;
use crate::project::*;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum PlayMode {
    Pattern { id: u32 },
    Song,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Meter {
    /// Linear, since the last `meters()` call.
    pub peak: f32,
    pub rms: f32,
}

/// Frames per scheduling slice. Events inside a slice are still sample-accurate (voice delay).
const SUB: usize = 64;
const MAX_VOICES: usize = 128;

struct Active {
    voice: Voice,
    /// Channel id, or `None` for audio clips.
    channel: Option<u32>,
    mixer: usize,
    /// Frames of silence before the voice starts.
    delay: u32,
    /// Frames until note-off (synth) or cut (audio clip).
    off_in: Option<u32>,
    cut: bool,
    /// Playlist track it was started from (song mode): muting the track silences it at once.
    track: Option<usize>,
    /// Not yet matched against the note it may take over (mono channels).
    fresh: bool,
    /// Frames until a newer note on its mono channel takes over; then it fades out.
    kill_in: Option<u32>,
    gain: f32,
    fade: f32,
}

/// Crossfade when a mono note takes over another (frames).
const XFADE: f32 = 96.0;
/// 808 slide time between overlapping notes (seconds).
const GLIDE_808: f32 = 0.09;

/// Mono channels and their glide: the 808 slides between overlapping notes; a synth with glide too.
fn mono_glide(inst: &Instrument) -> Option<f32> {
    match inst {
        Instrument::Drum { kind: DrumKind::Bass808, .. } => Some(GLIDE_808),
        Instrument::Synth(s) if s.glide > 0.0 => Some(s.glide),
        _ => None,
    }
}

#[derive(Clone, Copy, Default)]
struct ChanMix {
    id: u32,
    mixer: usize,
    vol: f32,
    pan: f32,
    gl: f32,
    gr: f32,
    mute: bool,
}

#[derive(Default, Clone, Copy)]
struct Acc {
    peak: f32,
    sum: f64,
    n: u32,
}

pub struct Renderer {
    sr: u32,
    p: Arc<Project>,
    samples: Arc<SampleCache>,
    mode: PlayMode,
    tick: f64,
    playing: bool,
    resync: bool,
    voices: Vec<Active>,
    chans: Vec<ChanMix>,
    fx: Vec<Vec<FxUnit>>,
    bus: Vec<[[f32; SUB]; 2]>,
    acc: Vec<Acc>,
    plugins: crate::plugins::Instances,
    /// MIDI for plugin instruments in this slice: (channel, event, frame).
    midi: Vec<(u32, vst3_host::midi::MidiEvent, i32)>,
    pio: vst3_host::AudioBuffers,
    /// Mixer track (volume, pan) after automation.
    tvp: Vec<(f32, f32)>,
    /// Last value applied per automation lane (NaN = re-apply).
    auto_last: Vec<f32>,
}

fn pan_gains(vol: f32, pan: f32) -> (f32, f32) {
    (vol * (1.0 - pan).min(1.0), vol * (1.0 + pan).min(1.0))
}

impl Renderer {
    pub fn new(sr: u32) -> Self {
        let mut r = Renderer {
            sr,
            p: Arc::new(Project::empty()),
            samples: Arc::new(SampleCache::default()),
            mode: PlayMode::Song,
            tick: 0.0,
            playing: false,
            resync: false,
            voices: Vec::with_capacity(MAX_VOICES),
            chans: vec![],
            fx: vec![],
            bus: vec![],
            acc: vec![],
            plugins: Default::default(),
            midi: Vec::with_capacity(256),
            pio: vst3_host::AudioBuffers::new(2, 2, SUB, sr as f64),
            tvp: vec![],
            auto_last: vec![],
        };
        let p = r.p.clone();
        r.set_project(p, r.samples.clone());
        r
    }

    /// Swap in a new project. Keeps position, voices and effect tails.
    pub fn set_project(&mut self, p: Arc<Project>, samples: Arc<SampleCache>) {
        let sr = self.sr as f32;
        self.chans = p
            .channels
            .iter()
            .map(|c| {
                let (gl, gr) = pan_gains(c.volume, c.pan);
                ChanMix { id: c.id, mixer: c.mixer_track.min(p.mixer.len() - 1), vol: c.volume, pan: c.pan, gl, gr, mute: c.mute }
            })
            .collect();
        self.voices.retain(|v| v.channel.is_none_or(|id| p.channel(id).is_some()));
        for v in &mut self.voices {
            if let Some(c) = v.channel.and_then(|id| p.channel(id)) {
                v.mixer = c.mixer_track.min(p.mixer.len() - 1);
            }
            v.mixer = v.mixer.min(p.mixer.len() - 1);
        }
        self.fx.resize_with(p.mixer.len(), Vec::new);
        for (units, track) in self.fx.iter_mut().zip(&p.mixer) {
            units.truncate(track.effects.len());
            for (i, e) in track.effects.iter().enumerate() {
                match units.get_mut(i) {
                    Some(u) => u.update(e, p.tempo),
                    None => units.push(FxUnit::new(e, sr, p.tempo)),
                }
            }
        }
        self.tvp = p.mixer.iter().map(|m| (m.volume, m.pan)).collect();
        self.auto_last = vec![f32::NAN; p.automation.len()];
        self.bus.resize(p.mixer.len(), [[0.0; SUB]; 2]);
        self.acc.resize(p.mixer.len(), Acc::default());
        self.p = p;
        self.samples = samples;
    }

    pub fn set_plugins(&mut self, p: crate::plugins::Instances) {
        self.plugins = p;
    }

    pub fn set_mode(&mut self, m: PlayMode) {
        self.mode = m;
    }
    pub fn mode(&self) -> PlayMode {
        self.mode
    }
    pub fn play(&mut self) {
        if self.mode == PlayMode::Song && self.tick >= self.p.song_len_ticks() as f64 {
            self.tick = 0.0;
        }
        self.playing = true;
        self.resync = true;
    }
    /// Stops the transport and releases every note (drum and synth tails ring out). Samples have no
    /// release and can last minutes, so they stop here.
    pub fn stop(&mut self) {
        self.playing = false;
        for v in &mut self.voices {
            v.voice.note_off();
            if v.channel.is_none() || matches!(v.voice, Voice::Sample(_)) {
                v.cut = true;
            }
        }
    }
    pub fn seek(&mut self, tick: f64) {
        self.tick = tick.max(0.0);
        self.resync = true;
        self.voices.retain(|v| v.channel.is_some() && !matches!(v.voice, Voice::Sample(_)));
    }
    pub fn tick(&self) -> f64 {
        self.tick
    }
    pub fn playing(&self) -> bool {
        self.playing
    }

    fn ticks_per_frame(&self) -> f64 {
        self.p.tempo as f64 / 60.0 * PPQ as f64 / self.sr as f64
    }

    pub fn meters(&mut self) -> Vec<Meter> {
        self.acc
            .iter_mut()
            .map(|a| {
                let m = Meter { peak: a.peak, rms: if a.n > 0 { (a.sum / a.n as f64).sqrt() as f32 } else { 0.0 } };
                *a = Acc::default();
                m
            })
            .collect()
    }

    fn start_voice(&mut self, voice: Voice, channel: Option<u32>, mixer: usize, delay: u32, off_in: Option<u32>, track: Option<usize>) {
        if self.voices.len() >= MAX_VOICES {
            self.voices.remove(0);
        }
        self.voices.push(Active { voice, channel, mixer, delay, off_in, cut: false, track, fresh: true, kill_in: None, gain: 1.0, fade: 0.0 });
    }

    /// Schedules notes of `pat` whose (swung) start falls in local ticks [a, b).
    /// `base` = absolute tick of local 0; frame offset computed from `t0`.
    /// `chase`: also start samples whose note began before `a`, part-way through (after play or a jump,
    /// so a long sample keeps sounding from where the song is).
    #[allow(clippy::too_many_arguments)]
    fn schedule_pattern(&mut self, pat: &Pattern, a: f64, b: f64, base: f64, t0: f64, limit: Option<f64>, track: Option<usize>, chase: bool) {
        let tpf = self.ticks_per_frame();
        let sr = self.sr as f32;
        let swing = self.p.swing as f64 * STEP as f64 / 2.0;
        let p = self.p.clone();
        for n in &pat.notes {
            let mut s = n.start as f64;
            if n.start % STEP == 0 && (n.start / STEP) % 2 == 1 {
                s += swing;
            }
            let late = s < a;
            if (late && !(chase && matches!(p.channel(n.channel).map(|c| &c.instrument), Some(Instrument::Sampler { .. })))) || s >= b || limit.is_some_and(|l| s >= l) {
                continue;
            }
            let Some(ch) = p.channel(n.channel) else { continue };
            let Some(mut v) = Voice::new(&ch.instrument, n.key, n.velocity, sr, &self.samples) else { continue };
            if late {
                let Voice::Sample(sv) = &mut v else { continue };
                sv.skip((t0 - (base + s)) / tpf);
                if sv.done() {
                    continue;
                }
            }
            let delay = ((base + s - t0) / tpf).max(0.0) as u32;
            let off = (n.len as f64 / tpf) as u32;
            self.start_voice(v, Some(ch.id), ch.mixer_track.min(p.mixer.len() - 1), delay, Some(off), track);
        }
    }

    /// Schedules everything starting in absolute ticks [t0, t1).
    fn schedule(&mut self, t0: f64, t1: f64) {
        let p = self.p.clone();
        match self.mode {
            PlayMode::Pattern { id } => {
                let Some(pat) = p.pattern(id) else { return };
                let len = (pat.length_steps * STEP) as f64;
                let base = (t0 / len).floor() * len;
                let (a, b) = (t0 - base, t1 - base);
                self.schedule_pattern(pat, a, b.min(len), base, t0, None, None, false);
                if b > len {
                    self.schedule_pattern(pat, 0.0, b - len, base + len, t0, None, None, false);
                }
            }
            PlayMode::Song => {
                let tpf = self.ticks_per_frame();
                let sr = self.sr as f32;
                let resync = std::mem::take(&mut self.resync);
                for c in &p.clips {
                    if p.tracks.get(c.track).is_none_or(|t| t.mute) {
                        continue;
                    }
                    let (cs, ce) = (c.start as f64, c.start as f64 + c.len as f64);
                    if ce <= t0 || cs >= t1 {
                        continue;
                    }
                    match &c.source {
                        ClipSource::Pattern { pattern } => {
                            let Some(pat) = p.pattern(*pattern) else { continue };
                            let len = (pat.length_steps * STEP) as f64;
                            let la = (t0 - cs).max(0.0);
                            let lb = t1 - cs;
                            let mut rep = (la / len).floor();
                            while rep * len < lb {
                                let rb = rep * len;
                                let chase = resync && rb <= la;
                                self.schedule_pattern(pat, (la - rb).max(0.0), (lb - rb).min(len), cs + rb, t0, Some(c.len as f64 - rb), Some(c.track), chase);
                                rep += 1.0;
                            }
                        }
                        ClipSource::Audio { path, offset } => {
                            let starts_here = cs >= t0;
                            if !(starts_here || resync) {
                                continue;
                            }
                            let Some(s) = self.samples.get(path) else { continue };
                            let mut v = SampleVoice::new(s, 60, 60, 1.0, sr);
                            let delay = ((cs - t0) / tpf).max(0.0) as u32;
                            let into = (t0 - cs).max(0.0) + *offset as f64;
                            v.skip(into / tpf);
                            let off = ((ce - t0.max(cs)) / tpf) as u32;
                            let mixer = (c.track + 1).min(p.mixer.len() - 1);
                            self.start_voice(Voice::Sample(v), None, mixer, delay, Some(off), Some(c.track));
                        }
                    }
                }
            }
        }
    }

    /// Fills interleaved stereo `out`. When stopped, only tails sound.
    /// Applies every automation lane at the current tick (only lanes whose value moved).
    fn automate(&mut self) {
        let p = self.p.clone();
        for (k, a) in p.automation.iter().enumerate() {
            let v = a.value_at(self.tick);
            if self.auto_last[k] == v {
                continue;
            }
            self.auto_last[k] = v;
            let chan = |id: u32, chans: &mut Vec<ChanMix>, f: &dyn Fn(&mut ChanMix)| {
                if let Some(c) = chans.iter_mut().find(|c| c.id == id) {
                    f(c);
                    (c.gl, c.gr) = pan_gains(c.vol, c.pan);
                }
            };
            match &a.target {
                AutoTarget::TrackVolume { track } => if let Some(t) = self.tvp.get_mut(*track) { t.0 = v },
                AutoTarget::TrackPan { track } => if let Some(t) = self.tvp.get_mut(*track) { t.1 = v },
                AutoTarget::ChannelVolume { channel } => chan(*channel, &mut self.chans, &|c| c.vol = v),
                AutoTarget::ChannelPan { channel } => chan(*channel, &mut self.chans, &|c| c.pan = v),
                AutoTarget::Effect { track, index, param } => {
                    let (Some(e), Some(u)) = (p.mixer.get(*track).and_then(|m| m.effects.get(*index)), self.fx.get_mut(*track).and_then(|f| f.get_mut(*index))) else { continue };
                    let mut e = e.clone();
                    if let Some(x) = param_mut(&mut e, param) {
                        *x = v;
                        u.update(&e, p.tempo);
                    }
                }
            }
        }
    }

    pub fn process(&mut self, out: &mut [f32]) {
        for chunk in out.chunks_mut(SUB * 2) {
            self.process_sub(chunk);
        }
    }

    fn process_sub(&mut self, out: &mut [f32]) {
        let n = out.len() / 2;
        let tpf = self.ticks_per_frame();
        if self.playing {
            let t0 = self.tick;
            let mut t1 = t0 + n as f64 * tpf;
            if self.mode == PlayMode::Song {
                let end = self.p.song_len_ticks() as f64;
                if t0 >= end {
                    self.playing = false;
                    t1 = t0;
                }
            }
            if t1 > t0 {
                self.schedule(t0, t1);
                self.tick = t1;
            }
        }
        self.automate();
        for b in &mut self.bus {
            b[0][..n].fill(0.0);
            b[1][..n].fill(0.0);
        }
        let chans = &self.chans;
        // Mono channels: a note starting in this block takes over the one already sounding there:
        // sliding from it if that note is still held, cutting it in any case.
        for j in 0..self.voices.len() {
            if !self.voices[j].fresh || self.voices[j].delay >= n as u32 {
                continue;
            }
            self.voices[j].fresh = false;
            let Some(ch) = self.voices[j].channel else { continue };
            let Some(glide) = self.p.channel(ch).and_then(|c| mono_glide(&c.instrument)) else { continue };
            let d = self.voices[j].delay;
            for k in 0..self.voices.len() {
                let o = &self.voices[k];
                if k == j || o.channel != Some(ch) || o.fresh || o.cut || o.kill_in.is_some() || o.fade < 0.0 {
                    continue;
                }
                let held = o.off_in.is_some_and(|off| off > d);
                let state = o.voice.mono_state();
                self.voices[k].kill_in = Some(d);
                if let (true, Some((hz, level))) = (held, state) {
                    self.voices[j].voice.slide_from(hz, level, glide);
                    self.voices[j].gain = 0.0;
                    self.voices[j].fade = 1.0 / XFADE;
                }
            }
        }
        let tracks = &self.p.tracks;
        for v in &mut self.voices {
            let cm = v.channel.and_then(|id| chans.iter().find(|c| c.id == id).copied());
            let (gl, gr, mute) = match cm {
                Some(c) => (c.gl, c.gr, c.mute),
                None => (1.0, 1.0, false),
            };
            let mute = mute || v.track.is_some_and(|t| tracks.get(t).is_some_and(|t| t.mute));
            let bus = &mut self.bus[v.mixer];
            for i in 0..n {
                if v.delay > 0 {
                    v.delay -= 1;
                    continue;
                }
                if let Some(o) = &mut v.off_in {
                    if *o == 0 {
                        v.off_in = None;
                        v.voice.note_off();
                        if v.channel.is_none() {
                            v.cut = true;
                        }
                    } else {
                        *o -= 1;
                    }
                }
                if v.cut {
                    break;
                }
                if let (Voice::Midi(m), Some(ch)) = (&mut v.voice, v.channel) {
                    use vst3_host::midi::{MidiChannel, MidiEvent};
                    let (note, velocity) = (m.key.min(127), (m.velocity * 127.0).round().clamp(1.0, 127.0) as u8);
                    match m.stage {
                        0 if !mute => self.midi.push((ch, MidiEvent::NoteOn { channel: MidiChannel::Ch1, note, velocity }, i as i32)),
                        2 => self.midi.push((ch, MidiEvent::NoteOff { channel: MidiChannel::Ch1, note, velocity: 0 }, i as i32)),
                        _ => {}
                    }
                    m.stage = match m.stage { 0 => 1, 2 => 3, s => s };
                    continue;
                }
                if let Some(k) = &mut v.kill_in {
                    if *k == 0 {
                        v.kill_in = None;
                        v.fade = -1.0 / XFADE;
                    } else {
                        *k -= 1;
                    }
                }
                let (mut sl, mut sr) = v.voice.next_stereo();
                if v.fade != 0.0 {
                    v.gain = (v.gain + v.fade).clamp(0.0, 1.0);
                    sl *= v.gain;
                    sr *= v.gain;
                    if v.gain >= 1.0 {
                        v.fade = 0.0;
                    } else if v.gain <= 0.0 && v.fade < 0.0 {
                        v.cut = true;
                        break;
                    }
                }
                if !mute {
                    bus[0][i] += sl * gl;
                    bus[1][i] += sr * gr;
                }
            }
        }
        self.voices.retain(|v| v.delay > 0 || !(v.cut || v.voice.done()));

        // Plugin instruments: one block each with this slice's MIDI, into their mixer track.
        for c in &self.chans {
            let Some(pl) = self.plugins.get(&c.id) else { continue };
            for ch in self.pio.inputs.iter_mut().chain(self.pio.outputs.iter_mut()) {
                ch[..n].fill(0.0);
            }
            self.pio.block_size = n;
            let id = c.id;
            if crate::plugins::run(pl, &mut self.pio, self.midi.iter().filter(|m| m.0 == id).map(|m| (m.1, m.2))) && !c.mute {
                let bus = &mut self.bus[c.mixer];
                for i in 0..n {
                    bus[0][i] += self.pio.outputs[0][i] * c.gl;
                    bus[1][i] += self.pio.outputs[1][i] * c.gr;
                }
            }
        }
        self.midi.clear();

        let p = &self.p;
        let any_solo = p.mixer.iter().skip(1).any(|m| m.solo);
        for t in (0..p.mixer.len()).rev() {
            let m = &p.mixer[t];
            let silent = t > 0 && (m.mute || (any_solo && !m.solo));
            let (gl, gr) = pan_gains(self.tvp[t].0, self.tvp[t].1);
            let mut bus = self.bus[t];
            for fx in &mut self.fx[t] {
                match fx.plugin_id().and_then(|id| self.plugins.get(&id)) {
                    Some(pl) => {
                        self.pio.block_size = n;
                        for c in 0..2 {
                            self.pio.inputs[c][..n].copy_from_slice(&bus[c][..n]);
                            self.pio.outputs[c][..n].fill(0.0);
                        }
                        if crate::plugins::run(pl, &mut self.pio, std::iter::empty()) {
                            for c in 0..2 {
                                bus[c][..n].copy_from_slice(&self.pio.outputs[c][..n]);
                            }
                        }
                    }
                    None => {
                        for i in 0..n {
                            (bus[0][i], bus[1][i]) = fx.process(bus[0][i], bus[1][i]);
                        }
                    }
                }
            }
            let acc = &mut self.acc[t];
            for i in 0..n {
                let (mut l, mut r) = (bus[0][i], bus[1][i]);
                l *= gl;
                r *= gr;
                if silent {
                    l = 0.0;
                    r = 0.0;
                }
                if t == 0 {
                    l = l.clamp(-1.0, 1.0);
                    r = r.clamp(-1.0, 1.0);
                }
                bus[0][i] = l;
                bus[1][i] = r;
                let pk = l.abs().max(r.abs());
                acc.peak = acc.peak.max(pk);
                acc.sum += (pk * pk) as f64;
                acc.n += 1;
            }
            if t > 0 {
                for i in 0..n {
                    self.bus[0][0][i] += bus[0][i];
                    self.bus[0][1][i] += bus[1][i];
                }
            } else {
                for i in 0..n {
                    out[i * 2] = bus[0][i];
                    out[i * 2 + 1] = bus[1][i];
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: u32 = 44100;

    fn base() -> Project {
        let mut p = Project::new_default();
        p.patterns[0].notes.clear();
        p
    }

    fn step(p: &mut Project, ch: usize, step: u32) {
        let channel = p.channels[ch].id;
        p.patterns[0].notes.push(Note { channel, start: step * STEP, len: STEP, key: 60, velocity: 1.0 });
    }

    fn renderer(p: Project) -> Renderer {
        let mut r = Renderer::new(SR);
        let id = p.patterns[0].id;
        r.set_project(Arc::new(p), Arc::new(SampleCache::default()));
        r.set_mode(PlayMode::Pattern { id });
        r.play();
        r
    }

    fn run(r: &mut Renderer, frames: usize) -> Vec<f32> {
        let mut out = vec![0.0; frames * 2];
        for chunk in out.chunks_mut(1024) {
            r.process(chunk);
        }
        out.chunks(2).map(|f| f[0].abs().max(f[1].abs())).collect()
    }

    fn first_sound(x: &[f32], from: usize) -> usize {
        x.iter().skip(from).position(|s| *s > 0.02).map(|i| i + from).unwrap_or(usize::MAX)
    }

    #[test]
    fn step_zero_sounds_at_frame_zero() {
        let mut p = base();
        step(&mut p, 0, 0);
        let out = run(&mut renderer(p), 1000);
        assert!(first_sound(&out, 0) < 64);
    }

    #[test]
    fn step_timing_at_120bpm() {
        let mut p = base();
        p.tempo = 120.0;
        step(&mut p, 0, 4);
        let out = run(&mut renderer(p), 30000);
        let at = first_sound(&out, 0);
        assert!(at >= 22050 - 64 && at < 22050 + 64, "{at}");
    }

    #[test]
    fn pattern_loops() {
        let mut p = base();
        p.tempo = 120.0;
        p.channels[0].instrument = Instrument::Drum { kind: DrumKind::HatClosed, tune: 1.0, decay: 1.0 };
        step(&mut p, 0, 0);
        let out = run(&mut renderer(p), 100000);
        let second = first_sound(&out, 80000);
        assert!(second >= 88200 - 64 && second < 88200 + 64, "{second}");
    }

    #[test]
    fn mute_and_solo() {
        let mut p = base();
        step(&mut p, 0, 0);
        p.channels[0].mute = true;
        assert_eq!(first_sound(&run(&mut renderer(p.clone()), 5000), 0), usize::MAX);
        p.channels[0].mute = false;
        p.mixer[2].solo = true; // kick goes to track 1
        assert_eq!(first_sound(&run(&mut renderer(p), 5000), 0), usize::MAX);
    }

    #[test]
    fn tempo_change_keeps_tick() {
        let mut p = base();
        step(&mut p, 0, 0);
        let mut r = renderer(p.clone());
        run(&mut r, 44100);
        let t = r.tick();
        p.tempo = 280.0;
        r.set_project(Arc::new(p), Arc::new(SampleCache::default()));
        assert_eq!(r.tick(), t);
        run(&mut r, 441);
        assert!(r.tick() > t);
    }

    #[test]
    fn dangling_refs_render_silence() {
        let mut p = base();
        p.patterns[0].notes.push(Note { channel: 999, start: 0, len: 24, key: 60, velocity: 1.0 });
        p.clips.push(Clip { id: 500, track: 0, start: 0, len: 384, source: ClipSource::Pattern { pattern: 999 } });
        p.clips.push(Clip { id: 501, track: 1, start: 0, len: 384, source: ClipSource::Audio { path: "no_existe.wav".into(), offset: 0 } });
        let mut r = renderer(p.clone());
        r.set_mode(PlayMode::Song);
        r.seek(0.0);
        r.play();
        let mut out = vec![0.0; 20000];
        r.process(&mut out);
        assert!(out.iter().all(|s| s.is_finite()));
    }

    #[test]
    fn song_mode_stops_at_end() {
        let mut p = base();
        p.tempo = 120.0;
        step(&mut p, 0, 0);
        let pat = p.patterns[0].id;
        p.clips.push(Clip { id: 500, track: 0, start: 0, len: 16 * STEP, source: ClipSource::Pattern { pattern: pat } });
        let mut r = renderer(p);
        r.set_mode(PlayMode::Song);
        r.play();
        run(&mut r, 44100);
        assert!(r.playing());
        run(&mut r, 50000); // 16 steps at 120 bpm = 2 s = 88200 frames
        assert!(!r.playing());
    }

    #[test]
    fn play_after_song_end_restarts() {
        let mut p = base();
        p.tempo = 240.0;
        step(&mut p, 0, 0);
        let pat = p.patterns[0].id;
        p.clips.push(Clip { id: 500, track: 0, start: 0, len: 16 * STEP, source: ClipSource::Pattern { pattern: pat } });
        let mut r = renderer(p);
        r.set_mode(PlayMode::Song);
        r.play();
        run(&mut r, 60000); // song is 1 s
        assert!(!r.playing());
        r.play();
        run(&mut r, 1024);
        assert!(r.playing());
        assert!(r.tick() < 100.0, "{}", r.tick());
    }

    #[test]
    fn song_mode_plays_clip_at_offset() {
        let mut p = base();
        p.tempo = 120.0;
        step(&mut p, 0, 0);
        let pat = p.patterns[0].id;
        p.clips.push(Clip { id: 500, track: 0, start: PPQ, len: 16 * STEP, source: ClipSource::Pattern { pattern: pat } });
        let mut r = renderer(p);
        r.set_mode(PlayMode::Song);
        r.play();
        let at = first_sound(&run(&mut r, 30000), 0);
        assert!(at >= 22050 - 64 && at < 22050 + 64, "{at}");
    }

    #[test]
    fn meters_report_master() {
        let mut p = base();
        step(&mut p, 0, 0);
        let mut r = renderer(p);
        run(&mut r, 5000);
        let m = r.meters();
        assert_eq!(m.len(), 9);
        assert!(m[0].peak > 0.05 && m[1].peak > 0.05 && m[3].peak == 0.0);
    }

    /// Song with one sampler channel playing a 10 s tone from a single 1/16 note, on playlist track 0.
    fn long_sample_song() -> Renderer {
        let mut p = base();
        let path = std::path::PathBuf::from("tono-largo.wav");
        p.channels[0].instrument = Instrument::Sampler { path: path.clone(), root_key: 60 };
        step(&mut p, 0, 0);
        let pat = p.patterns[0].id;
        p.clips.push(Clip { id: 900, track: 0, start: 0, len: 64 * STEP, source: ClipSource::Pattern { pattern: pat } });
        let mut cache = SampleCache::default();
        cache.insert(&path, Arc::new(crate::dsp::sampler::Sample { data: (0..SR as usize * 10).map(|i| (i as f32 * 0.05).sin() * 0.5).collect(), side: Vec::new(), sr: SR }));
        let mut r = Renderer::new(SR);
        r.set_project(Arc::new(p), Arc::new(cache));
        r.set_mode(PlayMode::Song);
        r.play();
        r
    }

    #[test]
    fn stereo_samples_keep_their_stereo_image() {
        // A real stereo WAV with sound only on the left: it must stay on the left.
        let path = std::env::temp_dir().join(format!("estudio-izquierda-{}.wav", std::process::id()));
        let spec = hound::WavSpec { channels: 2, sample_rate: SR, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(&path, spec).unwrap();
        for i in 0..SR as usize {
            w.write_sample(((i as f32 * 0.05).sin() * 16000.0) as i16).unwrap();
            w.write_sample(0i16).unwrap();
        }
        w.finalize().unwrap();
        let mut p = base();
        p.channels[0].instrument = Instrument::Sampler { path: path.clone(), root_key: 60 };
        step(&mut p, 0, 0);
        let mut cache = SampleCache::default();
        cache.ensure(&path).unwrap();
        let mut r = Renderer::new(SR);
        let id = p.patterns[0].id;
        r.set_project(Arc::new(p), Arc::new(cache));
        r.set_mode(PlayMode::Pattern { id });
        r.play();
        let mut out = vec![0.0; 8192];
        r.process(&mut out);
        let (l, rr): (f32, f32) = out.chunks(2).fold((0.0, 0.0), |(a, b), f| (a.max(f[0].abs()), b.max(f[1].abs())));
        let _ = std::fs::remove_file(&path);
        assert!(l > 0.1, "el canal izquierdo suena: {l}");
        assert!(rr < l * 0.05, "el derecho debe quedar en silencio: L {l} R {rr}");
    }

    fn loud(x: &[f32]) -> bool {
        x.iter().any(|s| *s > 0.02)
    }

    #[test]
    fn stop_silences_long_samples() {
        let mut r = long_sample_song();
        assert!(loud(&run(&mut r, 20000)));
        r.stop();
        let after = run(&mut r, 20000);
        assert!(!loud(&after[2000..]), "sigue sonando tras parar");
    }

    #[test]
    fn seek_silences_long_samples() {
        let mut r = long_sample_song();
        assert!(loud(&run(&mut r, 20000)));
        r.stop();
        r.seek(0.0);
        assert!(!loud(&run(&mut r, 20000)[2000..]), "sigue sonando tras volver atrás");
    }

    #[test]
    fn muting_a_playlist_track_silences_what_is_already_playing() {
        let mut r = long_sample_song();
        assert!(loud(&run(&mut r, 20000)));
        let mut p = (*r.p).clone();
        p.tracks[0].mute = true;
        r.set_project(Arc::new(p.clone()), r.samples.clone());
        assert!(!loud(&run(&mut r, 20000)[2000..]), "la pista silenciada sigue sonando");
        p.tracks[0].mute = false;
        r.set_project(Arc::new(p), r.samples.clone());
        assert!(loud(&run(&mut r, 20000)), "al quitar el silencio vuelve a sonar");
    }

    #[test]
    fn resuming_mid_song_picks_up_long_samples() {
        let mut r = long_sample_song();
        run(&mut r, 20000);
        r.stop();
        r.seek(PPQ as f64 * 6.0); // mid-bar: the 10 s note is still going, the next trigger is far
        r.play();
        let out = run(&mut r, 4000);
        assert!(first_sound(&out, 0) < 128, "el sample no continúa al reanudar: {}", first_sound(&out, 0));
    }

    /// Left channel as rendered (signed), for pitch checks.
    fn raw(r: &mut Renderer, frames: usize) -> Vec<f32> {
        let mut out = vec![0.0; frames * 2];
        for chunk in out.chunks_mut(1024) {
            r.process(chunk);
        }
        out.chunks(2).map(|f| f[0]).collect()
    }

    /// Hz from upward zero crossings between `a` and `b` seconds.
    fn hz_between(x: &[f32], a: f32, b: f32) -> f32 {
        let w = &x[(a * SR as f32) as usize..(b * SR as f32) as usize];
        w.windows(2).filter(|p| p[0] < 0.0 && p[1] >= 0.0).count() as f32 / (b - a)
    }

    /// Energy of `hz` between `a` and `b` seconds (Goertzel), normalized by the window length.
    fn energy(x: &[f32], hz: f32, a: f32, b: f32) -> f32 {
        let w = &x[(a * SR as f32) as usize..(b * SR as f32) as usize];
        let c = 2.0 * (std::f32::consts::TAU * hz / SR as f32).cos();
        let (mut s1, mut s2) = (0.0f32, 0.0f32);
        for (i, v) in w.iter().enumerate() {
            let hann = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / w.len() as f32).cos();
            let s0 = v * hann + c * s1 - s2;
            s2 = s1;
            s1 = s0;
        }
        (s1 * s1 + s2 * s2 - c * s1 * s2).sqrt() / w.len() as f32
    }

    /// Hz from the gap between the two upward zero crossings that follow `t` seconds.
    fn hz_at(x: &[f32], t: f32) -> f32 {
        let from = (t * SR as f32) as usize;
        let ups: Vec<usize> = (from..x.len() - 1).filter(|&i| x[i] < 0.0 && x[i + 1] >= 0.0).take(2).collect();
        SR as f32 / (ups[1] - ups[0]) as f32
    }

    /// 120 BPM (1 s = 192 ticks): C2 from 0 s to 1 s, G2 from 0.5 s to 1.5 s, so they overlap.
    fn overlapping_c2_g2(inst: Instrument) -> Renderer {
        let mut p = base();
        p.tempo = 120.0;
        p.channels[0].instrument = inst;
        let ch = p.channels[0].id;
        p.patterns[0].notes = vec![
            Note { channel: ch, start: 0, len: 192, key: 36, velocity: 1.0 },
            Note { channel: ch, start: 96, len: 192, key: 43, velocity: 1.0 },
        ];
        renderer(p)
    }

    #[test]
    fn bass808_slides_into_an_overlapping_note() {
        let out = raw(&mut overlapping_c2_g2(Instrument::Drum { kind: DrumKind::Bass808, tune: 1.0, decay: 4.0 }), SR as usize);
        let (a, b) = (hz_between(&out, 0.2, 0.45), hz_between(&out, 0.75, 0.95));
        assert!((a - 65.4).abs() < 5.0, "primera nota C2: {a}");
        assert!((b - 98.0).abs() < 5.0, "tras el slide, G2: {b}");
        let (c2, g2) = (energy(&out, 65.4, 0.75, 0.95), energy(&out, 98.0, 0.75, 0.95));
        assert!(c2 < g2 * 0.05, "la nota vieja sigue sonando debajo: C2 {c2} vs G2 {g2}");
    }

    #[test]
    fn bass808_stops_when_its_note_ends() {
        let mut p = base();
        p.tempo = 120.0;
        p.channels[0].instrument = Instrument::Drum { kind: DrumKind::Bass808, tune: 1.0, decay: 4.0 };
        let ch = p.channels[0].id;
        p.patterns[0].notes = vec![Note { channel: ch, start: 0, len: 48, key: 36, velocity: 1.0 }];
        let out = run(&mut renderer(p), SR as usize / 2);
        assert!(out[..SR as usize / 5].iter().any(|s| *s > 0.1), "no suena");
        assert!(out[(SR as f32 * 0.4) as usize..].iter().all(|s| *s < 0.01), "sigue sonando tras acabar la nota");
    }

    #[test]
    fn synth_glide_slides_overlapping_notes() {
        let synth = SynthParams { osc1: Wave::Sine, osc2: Wave::Sine, osc_mix: 0.0, attack: 0.001, sustain: 1.0, cutoff: 18000.0, resonance: 0.0, glide: 0.1, ..SynthParams::default() };
        let out = raw(&mut overlapping_c2_g2(Instrument::Synth(synth)), SR as usize);
        let mid = hz_at(&out, 0.515);
        assert!(mid > 68.0 && mid < 94.0, "durante el glide la altura va de C2 a G2: {mid}");
        let (c2, g2) = (energy(&out, 65.4, 0.75, 0.95), energy(&out, 98.0, 0.75, 0.95));
        assert!(c2 < g2 * 0.05, "la nota vieja sigue sonando debajo: C2 {c2} vs G2 {g2}");
        let end = hz_between(&out, 0.75, 0.95);
        assert!((end - 98.0).abs() < 5.0, "tras el glide, solo G2: {end}");
    }
}
