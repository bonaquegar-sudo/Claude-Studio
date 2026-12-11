use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub struct Sample {
    /// Mono mix (mid), what analysis and waveforms use.
    pub data: Vec<f32>,
    /// Stereo: (L - R) / 2 per frame, so L = data + side and R = data - side. Empty for mono files.
    pub side: Vec<f32>,
    pub sr: u32,
}

/// Loaded samples, and multisampled instruments (`.sfz`) by their file.
#[derive(Clone, Default)]
pub struct SampleCache(HashMap<PathBuf, Arc<Sample>>, HashMap<PathBuf, Arc<Sfz>>);

fn is_sfz(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("sfz"))
}

impl SampleCache {
    pub fn ensure(&mut self, path: &Path) -> Result<(), String> {
        if is_sfz(path) {
            if !self.1.contains_key(path) {
                let k = parse_sfz(path)?;
                self.1.insert(path.to_path_buf(), Arc::new(k));
            }
        } else if !self.0.contains_key(path) {
            let s = decode_file(path)?;
            self.0.insert(path.to_path_buf(), Arc::new(s));
        }
        Ok(())
    }
    /// A voice for `key` from a sample (pitched from `root_key`) or from the matching zone of an `.sfz`.
    pub fn voice(&self, path: &Path, root_key: u8, key: u8, velocity: f32, sr: f32) -> Option<SampleVoice> {
        if !is_sfz(path) {
            return Some(SampleVoice::new(self.get(path)?, root_key, key, velocity, sr));
        }
        static SEQ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed).wrapping_mul(2654435761);
        let rnd = (n >> 8) as f32 / (1u32 << 24) as f32;
        let vel = (velocity * 127.0).round().clamp(1.0, 127.0) as u8;
        let r = self.1.get(path)?.regions.iter().find(|r| (r.lokey..=r.hikey).contains(&key) && (r.lovel..=r.hivel).contains(&vel) && r.lorand <= rnd && rnd < r.hirand)?;
        let mut v = SampleVoice::new(r.sample.clone(), 60, 60, r.gain * (1.0 - r.veltrack + r.veltrack * velocity), sr);
        v.rate *= 2f64.powf((key as f64 - r.center) / 12.0);
        v.release = Some(1.0 / (r.release.max(0.001) * sr));
        Some(v)
    }
    pub fn insert(&mut self, path: &Path, s: Arc<Sample>) {
        self.0.insert(path.to_path_buf(), s);
    }
    pub fn has(&self, path: &Path) -> bool {
        self.0.contains_key(path) || self.1.contains_key(path)
    }
    pub fn get(&self, path: &Path) -> Option<Arc<Sample>> {
        self.0.get(path).cloned()
    }
}

/// Decodes any format symphonia supports, downmixed to mono.
pub fn decode_file(path: &Path) -> Result<Sample, String> {
    use symphonia::core::{codecs::audio::AudioDecoderOptions, formats::probe::Hint, formats::{FormatOptions, TrackType}, io::MediaSourceStream, meta::MetadataOptions};
    let err = |e: &dyn std::fmt::Display| format!("no se pudo leer {}: {e}", path.display());
    let file = std::fs::File::open(path).map_err(|e| err(&e))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let mut format = symphonia::default::get_probe()
        .probe(&hint, mss, FormatOptions::default(), MetadataOptions::default())
        .map_err(|e| err(&e))?;
    let track = format.default_track(TrackType::Audio).ok_or_else(|| err(&"sin pista de audio"))?;
    let track_id = track.id;
    let params = track.codec_params.as_ref().and_then(|c| c.audio()).ok_or_else(|| err(&"sin pista de audio"))?;
    let mut dec = symphonia::default::get_codecs()
        .make_audio_decoder(params, &AudioDecoderOptions::default())
        .map_err(|e| err(&e))?;
    let (mut data, mut side, mut sr, mut buf) = (Vec::new(), Vec::new(), 44100, Vec::<f32>::new());
    while let Ok(Some(packet)) = format.next_packet() {
        if packet.track_id != track_id {
            continue;
        }
        let Ok(ab) = dec.decode(&packet) else { continue };
        sr = ab.spec().rate();
        let ch = ab.spec().channels().count().max(1);
        buf.resize(ab.samples_interleaved(), 0.0);
        ab.copy_to_slice_interleaved(&mut buf);
        data.extend(buf.chunks(ch).map(|f| f.iter().sum::<f32>() / ch as f32));
        if ch >= 2 {
            side.extend(buf.chunks(ch).map(|f| (f[0] - f[1]) / 2.0));
        }
    }
    if data.is_empty() {
        return Err(err(&"archivo vacío"));
    }
    if side.len() != data.len() {
        side.clear();
    }
    Ok(Sample { data, side, sr })
}

/// One zone of an `.sfz`: which keys, velocities and random range play `sample`.
pub struct Region {
    sample: Arc<Sample>,
    lokey: u8,
    hikey: u8,
    /// Key at which the sample plays at its own pitch (tune included), fractional.
    center: f64,
    lovel: u8,
    hivel: u8,
    lorand: f32,
    hirand: f32,
    release: f32,
    gain: f32,
    /// 0..1: how much velocity changes the level (SFZ amp_veltrack / 100).
    veltrack: f32,
}

pub struct Sfz {
    regions: Vec<Region>,
}

/// SFZ note value: a number or a name like c4, f#3, eb2 (c4 = 60).
fn sfz_key(v: &str) -> Option<u8> {
    if let Ok(n) = v.parse::<i32>() {
        return u8::try_from(n.clamp(0, 127)).ok();
    }
    let v = v.to_ascii_lowercase();
    let mut c = v.chars();
    let base = match c.next()? { 'c' => 0, 'd' => 2, 'e' => 4, 'f' => 5, 'g' => 7, 'a' => 9, 'b' => 11, _ => return None };
    let rest: String = c.collect();
    let (acc, oct) = match rest.chars().next()? { '#' => (1, &rest[1..]), 'b' if rest.len() > 1 => (-1, &rest[1..]), _ => (0, &rest[..]) };
    u8::try_from((12 * (oct.parse::<i32>().ok()? + 1) + base + acc).clamp(0, 127)).ok()
}

/// Reads the parts of SFZ that sample libraries use: key/lokey/hikey/pitch_keycenter, lovel/hivel,
/// lorand/hirand, tune, transpose, volume, amp_veltrack, ampeg_release, default_path. Release-trigger
/// regions are skipped and loops are ignored (samples play to their end or their release).
pub fn parse_sfz(path: &Path) -> Result<Sfz, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("no se pudo leer {}: {e}", path.display()))?;
    let dir = path.parent().unwrap_or(Path::new("."));
    // Scopes in order: control, global, master, group, region.
    let mut sc: [HashMap<String, String>; 5] = Default::default();
    let mut in_region = false;
    let mut cache: HashMap<PathBuf, Arc<Sample>> = HashMap::new();
    let mut regions = vec![];
    let mut flush = |sc: &[HashMap<String, String>; 5], regions: &mut Vec<Region>| -> Result<(), String> {
        let get = |k: &str| sc.iter().rev().find_map(|m| m.get(k)).map(String::as_str);
        let num = |k: &str, d: f64| get(k).and_then(|v| v.parse::<f64>().ok()).unwrap_or(d);
        let Some(sample) = get("sample") else { return Ok(()) };
        if get("trigger").is_some_and(|t| t != "attack") {
            return Ok(());
        }
        let file = dir.join(get("default_path").unwrap_or("")).join(sample.replace('\\', "/"));
        let s = match cache.get(&file) {
            Some(s) => s.clone(),
            None => {
                let s = Arc::new(decode_file(&file)?);
                cache.insert(file, s.clone());
                s
            }
        };
        let key = get("key").and_then(sfz_key);
        let lokey = get("lokey").and_then(sfz_key).or(key).unwrap_or(0);
        let hikey = get("hikey").and_then(sfz_key).or(key).unwrap_or(127);
        let center = get("pitch_keycenter").and_then(sfz_key).or(key).unwrap_or(60) as f64 - num("tune", 0.0) / 100.0 - num("transpose", 0.0);
        regions.push(Region {
            sample: s,
            lokey,
            hikey,
            center,
            lovel: num("lovel", 0.0).clamp(0.0, 127.0) as u8,
            hivel: num("hivel", 127.0).clamp(0.0, 127.0) as u8,
            lorand: num("lorand", 0.0) as f32,
            hirand: if num("hirand", 1.0) >= 1.0 { 1.01 } else { num("hirand", 1.0) as f32 },
            release: num("ampeg_release", 0.001) as f32,
            gain: 10f32.powf(num("volume", 0.0) as f32 / 20.0),
            veltrack: (num("amp_veltrack", 100.0) / 100.0).clamp(0.0, 1.0) as f32,
        });
        Ok(())
    };
    for line in text.lines() {
        let line = line.split("//").next().unwrap_or("");
        let mut rest = line;
        while !rest.trim().is_empty() {
            let t = rest.trim_start();
            if let Some(h) = t.strip_prefix('<') {
                let (name, after) = h.split_once('>').ok_or_else(|| format!("{}: cabecera sin cerrar", path.display()))?;
                if in_region {
                    flush(&sc, &mut regions)?;
                }
                let level = match name.trim() { "control" => 0, "global" => 1, "master" => 2, "group" => 3, "region" => 4, _ => 5 };
                for m in sc.iter_mut().skip(level.min(4)) {
                    m.clear();
                }
                in_region = level == 4;
                rest = after;
                continue;
            }
            // opcode=value; the value runs to the next opcode or header (it may contain spaces).
            let Some((k, after)) = t.split_once('=') else { break };
            let mut end = after.len();
            for (i, _) in after.match_indices(' ') {
                let next = after[i..].trim_start();
                if next.starts_with('<') || next.split_once('=').is_some_and(|(w, _)| !w.is_empty() && w.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')) {
                    end = i;
                    break;
                }
            }
            let slot = if in_region { 4 } else { sc.iter().rposition(|m| !m.is_empty()).unwrap_or(3).max(1) };
            sc[slot].insert(k.trim().to_string(), after[..end].trim().to_string());
            rest = &after[end..];
        }
    }
    if in_region {
        flush(&sc, &mut regions)?;
    }
    if regions.is_empty() {
        return Err(format!("{}: no tiene zonas con sample", path.display()));
    }
    Ok(Sfz { regions })
}

/// Sample playback: a plain sample plays to its end and ignores note-off; an `.sfz` zone fades
/// out over its release when the note ends.
pub struct SampleVoice {
    s: Arc<Sample>,
    pos: f64,
    rate: f64,
    gain: f32,
    /// Fade step per frame after note-off (None: one-shot).
    release: Option<f32>,
    env: f32,
    releasing: bool,
}

impl SampleVoice {
    pub fn new(s: Arc<Sample>, root_key: u8, key: u8, velocity: f32, sr: f32) -> Self {
        let rate = 2f64.powf((key as f64 - root_key as f64) / 12.0) * s.sr as f64 / sr as f64;
        SampleVoice { s, pos: 0.0, rate, gain: velocity, release: None, env: 1.0, releasing: false }
    }
    /// Jump ahead by `frames` output frames (start an audio clip mid-way).
    pub fn skip(&mut self, frames: f64) {
        self.pos += frames * self.rate;
    }
    pub fn note_off(&mut self) {
        self.releasing = self.release.is_some();
    }
    pub fn next(&mut self) -> f32 {
        let (l, r) = self.next_stereo();
        (l + r) / 2.0
    }
    pub fn next_stereo(&mut self) -> (f32, f32) {
        if self.releasing {
            self.env -= self.release.unwrap_or(1.0);
            if self.env <= 0.0 {
                self.pos = self.s.data.len() as f64;
                return (0.0, 0.0);
            }
        }
        let i = self.pos as usize;
        let d = &self.s.data;
        if i + 1 >= d.len() {
            self.pos = d.len() as f64;
            return (0.0, 0.0);
        }
        let f = (self.pos - i as f64) as f32;
        self.pos += self.rate;
        let lerp = |x: &[f32]| x[i] + (x[i + 1] - x[i]) * f;
        let g = self.gain * self.env;
        let mid = lerp(d) * g;
        let side = if self.s.side.is_empty() { 0.0 } else { lerp(&self.s.side) * g };
        (mid + side, mid - side)
    }
    pub fn done(&self) -> bool {
        self.pos as usize + 1 >= self.s.data.len()
    }
}
