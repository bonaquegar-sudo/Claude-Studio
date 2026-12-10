use crate::dsp::sampler::SampleCache;
use crate::project::Project;
use crate::render::{Meter, PlayMode, Renderer};
use crate::settings::Settings;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};

pub enum AudioMsg {
    Project(Arc<Project>, Arc<SampleCache>),
    Plugins(crate::plugins::Instances),
    Mode(PlayMode),
    Play,
    Stop,
    Seek(f64),
}

#[derive(Default)]
pub struct AudioStatus {
    /// f64 bits of the current tick.
    pub tick: AtomicU64,
    pub playing: AtomicBool,
    /// Accumulated by the audio thread (try_lock only), taken by the UI.
    pub meters: Mutex<Vec<Meter>>,
}

impl AudioStatus {
    pub fn tick(&self) -> f64 {
        f64::from_bits(self.tick.load(Ordering::Relaxed))
    }
    pub fn playing(&self) -> bool {
        self.playing.load(Ordering::Relaxed)
    }
    /// Takes the meters gathered since the last call.
    pub fn take_meters(&self) -> Vec<Meter> {
        self.meters.lock().map(|mut m| std::mem::take(&mut *m)).unwrap_or_default()
    }
}

pub struct Audio {
    pub tx: mpsc::Sender<AudioMsg>,
    pub status: Arc<AudioStatus>,
    pub sample_rate: u32,
    _stream: cpal::Stream,
}

impl Audio {
    pub fn devices() -> Vec<String> {
        let Ok(devs) = cpal::default_host().output_devices() else { return vec![] };
        devs.filter_map(|d| d.description().ok().map(|x| x.name().to_string())).collect()
    }

    pub fn start(s: &Settings) -> Result<Audio, String> {
        let host = cpal::default_host();
        let device = s
            .audio_device
            .as_ref()
            .and_then(|want| host.output_devices().ok()?.find(|d| d.description().is_ok_and(|x| x.name() == want)))
            .or_else(|| host.default_output_device())
            .ok_or("No hay dispositivo de audio de salida")?;
        let def = device.default_output_config().map_err(|e| e.to_string())?;
        let channels = def.channels() as usize;
        let sr = def.sample_rate();
        let config = cpal::StreamConfig { channels: def.channels(), sample_rate: sr, buffer_size: cpal::BufferSize::Fixed(s.buffer_size) };
        let (tx, rx) = mpsc::channel::<AudioMsg>();
        let status = Arc::new(AudioStatus::default());
        let st = status.clone();
        let mut r = Renderer::new(sr);
        let mut stereo: Vec<f32> = vec![0.0; 16384];
        let build = |config: &cpal::StreamConfig, rx: mpsc::Receiver<AudioMsg>, st: Arc<AudioStatus>, mut r: Renderer, mut stereo: Vec<f32>| {
            device.build_output_stream(
                *config,
                move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    while let Ok(m) = rx.try_recv() {
                        match m {
                            // ponytail: old Arc<Project> may be freed here, on the audio thread; move drops to a GC channel if clicks appear.
                            AudioMsg::Project(p, s) => r.set_project(p, s),
                            AudioMsg::Plugins(pl) => r.set_plugins(pl),
                            AudioMsg::Mode(m) => r.set_mode(m),
                            AudioMsg::Play => r.play(),
                            AudioMsg::Stop => r.stop(),
                            AudioMsg::Seek(t) => r.seek(t),
                        }
                    }
                    let frames = data.len() / channels;
                    if stereo.len() < frames * 2 {
                        stereo.resize(frames * 2, 0.0);
                    }
                    let buf = &mut stereo[..frames * 2];
                    r.process(buf);
                    for (f, o) in buf.chunks(2).zip(data.chunks_mut(channels)) {
                        for (c, s) in o.iter_mut().enumerate() {
                            *s = if c % 2 == 0 { f[0] } else { f[1] };
                        }
                    }
                    st.tick.store(r.tick().to_bits(), Ordering::Relaxed);
                    st.playing.store(r.playing(), Ordering::Relaxed);
                    if let Ok(mut m) = st.meters.try_lock() {
                        let new = r.meters();
                        if m.len() != new.len() {
                            *m = new;
                        } else {
                            for (a, b) in m.iter_mut().zip(new) {
                                a.peak = a.peak.max(b.peak);
                                a.rms = a.rms.max(b.rms);
                            }
                        }
                    }
                },
                |e| eprintln!("audio: {e}"),
                None,
            )
        };
        let stream = match build(&config, rx, st, r, stereo) {
            Ok(s) => s,
            Err(_) => {
                // Device refused the fixed buffer size: retry with its default.
                let (tx2, rx2) = mpsc::channel();
                let status2 = Arc::new(AudioStatus::default());
                r = Renderer::new(sr);
                stereo = vec![0.0; 16384];
                let cfg = cpal::StreamConfig { buffer_size: cpal::BufferSize::Default, ..config };
                let s = build(&cfg, rx2, status2.clone(), r, stereo).map_err(|e| e.to_string())?;
                s.play().map_err(|e| e.to_string())?;
                return Ok(Audio { tx: tx2, status: status2, sample_rate: sr, _stream: s });
            }
        };
        stream.play().map_err(|e| e.to_string())?;
        Ok(Audio { tx, status, sample_rate: sr, _stream: stream })
    }
}
