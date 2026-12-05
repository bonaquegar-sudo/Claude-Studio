use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub struct Sample {
    /// Mono.
    pub data: Vec<f32>,
    pub sr: u32,
}

#[derive(Clone, Default)]
pub struct SampleCache(HashMap<PathBuf, Arc<Sample>>);

impl SampleCache {
    pub fn ensure(&mut self, path: &Path) -> Result<(), String> {
        if !self.0.contains_key(path) {
            let s = decode_file(path)?;
            self.0.insert(path.to_path_buf(), Arc::new(s));
        }
        Ok(())
    }
    pub fn insert(&mut self, path: &Path, s: Arc<Sample>) {
        self.0.insert(path.to_path_buf(), s);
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
    let (mut data, mut sr, mut buf) = (Vec::new(), 44100, Vec::<f32>::new());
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
    }
    if data.is_empty() {
        return Err(err(&"archivo vacío"));
    }
    Ok(Sample { data, sr })
}

/// One-shot playback: plays to the end, ignores note-off.
pub struct SampleVoice {
    s: Arc<Sample>,
    pos: f64,
    rate: f64,
    gain: f32,
}

impl SampleVoice {
    pub fn new(s: Arc<Sample>, root_key: u8, key: u8, velocity: f32, sr: f32) -> Self {
        let rate = 2f64.powf((key as f64 - root_key as f64) / 12.0) * s.sr as f64 / sr as f64;
        SampleVoice { s, pos: 0.0, rate, gain: velocity }
    }
    /// Jump ahead by `frames` output frames (start an audio clip mid-way).
    pub fn skip(&mut self, frames: f64) {
        self.pos += frames * self.rate;
    }
    pub fn next(&mut self) -> f32 {
        let i = self.pos as usize;
        let d = &self.s.data;
        if i + 1 >= d.len() {
            self.pos = d.len() as f64;
            return 0.0;
        }
        let f = (self.pos - i as f64) as f32;
        self.pos += self.rate;
        (d[i] + (d[i + 1] - d[i]) * f) * self.gain
    }
    pub fn done(&self) -> bool {
        self.pos as usize + 1 >= self.s.data.len()
    }
}
