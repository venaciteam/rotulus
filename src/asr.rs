//! Écoute du micro et reconnaissance vocale locale (Kyutai STT 1B, français et
//! anglais, en continu). Tout tourne sur la machine : rien ne sort du PC.
//!
//! Deux fils : la capture audio (cpal) envoie des morceaux de son au fil de
//! reconnaissance, qui renvoie les mots à l'interface au fur et à mesure.

use anyhow::{Context, Result, anyhow};
use candle::{Device, Tensor};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const HF_REPO: &str = "kyutai/stt-1b-en_fr-candle";
const RATE: usize = 24_000;
/// 80 ms de son par pas du modèle.
const CHUNK: usize = 1920;

pub enum Event {
    Status(String),
    Ready(String),
    Word(String),
    Error(String),
}

/// Écoute en cours. L'arrêter = la lâcher (drop).
pub struct Listener {
    pub events: Receiver<Event>,
    /// Niveau du micro (0 à 1), pour l'indicateur.
    pub level: Arc<Mutex<f32>>,
    stop: Arc<AtomicBool>,
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Noms des micros disponibles.
pub fn input_names() -> Vec<String> {
    let host = cpal::default_host();
    host.input_devices()
        .map(|it| it.filter_map(|d| d.description().ok().map(|n| n.name().to_string())).collect())
        .unwrap_or_default()
}

/// Journal de l'écoute : `%LOCALAPPDATA%\Rotulus\rotulus.log`.
pub fn log(msg: &str) {
    use std::io::Write;
    let Some(dir) = std::env::var_os("LOCALAPPDATA").map(|d| std::path::PathBuf::from(d).join("Rotulus")) else {
        return;
    };
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("rotulus.log")) {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let _ = writeln!(f, "[{t}] {msg}");
    }
}

/// Démarre l'écoute du micro `mic` (ou celui par défaut).
pub fn listen(mic: Option<String>, repaint: impl Fn() + Send + Sync + 'static) -> Listener {
    let (tx, events) = mpsc::channel();
    let stop = Arc::new(AtomicBool::new(false));
    let level = Arc::new(Mutex::new(0.0));
    let repaint = Arc::new(repaint);
    {
        let (stop, level, repaint) = (stop.clone(), level.clone(), repaint.clone());
        std::thread::spawn(move || {
            let send = |e: Event| {
                match &e {
                    Event::Status(m) | Event::Ready(m) => log(m),
                    Event::Error(m) => log(&format!("ERREUR : {m}")),
                    Event::Word(_) => {}
                }
                let _ = tx.send(e);
                repaint();
            };
            if let Err(e) = run(mic, &stop, &level, &send) {
                send(Event::Error(format!("{e:#}")));
            }
        });
    }
    Listener { events, level, stop }
}

fn run(mic: Option<String>, stop: &AtomicBool, level: &Mutex<f32>, send: &dyn Fn(Event)) -> Result<()> {
    send(Event::Status("Chargement du modèle de reconnaissance…".into()));
    let mut model = Model::load(send)?;
    send(Event::Status("Ouverture du micro…".into()));
    let (audio_rx, _stream, rate, name) = open_mic(mic)?;
    send(Event::Ready(format!("{name} · {}", model.device_name())));

    let mut resampler = Resampler::new(rate);
    let mut buf: Vec<f32> = Vec::with_capacity(CHUNK * 4);
    while !stop.load(Ordering::Relaxed) {
        let block = match audio_rx.recv_timeout(Duration::from_millis(200)) {
            Ok(b) => b,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(_) => return Err(anyhow!("le micro s'est arrêté")),
        };
        let peak = block.iter().fold(0f32, |m, s| m.max(s.abs()));
        if let Ok(mut l) = level.lock() {
            *l = l.max(peak) * 0.9 + peak * 0.1;
        }
        resampler.push(&block, &mut buf);
        while buf.len() >= CHUNK {
            let chunk: Vec<f32> = buf.drain(..CHUNK).collect();
            for (w, _) in model.step(&chunk)? {
                send(Event::Word(w));
            }
        }
    }
    Ok(())
}

type Mic = (Receiver<Vec<f32>>, cpal::Stream, usize, String);

fn open_mic(wanted: Option<String>) -> Result<Mic> {
    let host = cpal::default_host();
    let device = match &wanted {
        Some(w) => host
            .input_devices()?
            .find(|d| d.description().is_ok_and(|n| n.name() == w))
            .or_else(|| host.default_input_device()),
        None => host.default_input_device(),
    }
    .context("aucun micro trouvé")?;
    let name = device.description().map(|n| n.name().to_string()).unwrap_or_else(|_| "micro".into());
    let supported = device.default_input_config().context("micro inutilisable")?;
    let channels = supported.channels() as usize;
    let rate = supported.sample_rate() as usize;
    let config: cpal::StreamConfig = supported.config();
    let (tx, rx) = mpsc::channel::<Vec<f32>>();
    let err = |e| eprintln!("micro : {e}");

    fn mono<T: cpal::Sample>(data: &[T], channels: usize) -> Vec<f32>
    where
        f32: cpal::FromSample<T>,
    {
        data.chunks(channels)
            .map(|f| f.iter().map(|s| <f32 as cpal::FromSample<T>>::from_sample_(*s)).sum::<f32>() / channels as f32)
            .collect()
    }
    use cpal::SampleFormat;
    let stream = match supported.sample_format() {
        SampleFormat::F32 => device.build_input_stream(config, move |d: &[f32], _| {
            let _ = tx.send(mono(d, channels));
        }, err, None)?,
        SampleFormat::I16 => device.build_input_stream(config, move |d: &[i16], _| {
            let _ = tx.send(mono(d, channels));
        }, err, None)?,
        SampleFormat::I32 => device.build_input_stream(config, move |d: &[i32], _| {
            let _ = tx.send(mono(d, channels));
        }, err, None)?,
        SampleFormat::U16 => device.build_input_stream(config, move |d: &[u16], _| {
            let _ = tx.send(mono(d, channels));
        }, err, None)?,
        f => return Err(anyhow!("format audio non géré : {f:?}")),
    };
    stream.play()?;
    Ok((rx, stream, rate, name))
}

/// Ré-échantillonnage vers 24 kHz : moyenne sur chaque intervalle (filtre
/// passe-bas grossier, suffisant pour la reconnaissance).
struct Resampler {
    step: f64,
    phase: f64,
    acc: f32,
    n: u32,
}

impl Resampler {
    fn new(rate: usize) -> Self {
        Self { step: RATE as f64 / rate as f64, phase: 0.0, acc: 0.0, n: 0 }
    }

    fn push(&mut self, input: &[f32], out: &mut Vec<f32>) {
        if (self.step - 1.0).abs() < 1e-9 {
            out.extend_from_slice(input);
            return;
        }
        for &s in input {
            if self.step < 1.0 {
                self.acc += s;
                self.n += 1;
                self.phase += self.step;
                if self.phase >= 1.0 {
                    self.phase -= 1.0;
                    out.push(self.acc / self.n as f32);
                    self.acc = 0.0;
                    self.n = 0;
                }
            } else {
                // Sur-échantillonnage (micro à 16 kHz) : on répète.
                self.phase += self.step;
                while self.phase >= 1.0 {
                    self.phase -= 1.0;
                    out.push(s);
                }
            }
        }
    }
}

#[derive(serde::Deserialize)]
struct SttConfig {
    audio_silence_prefix_seconds: f64,
    audio_delay_seconds: f64,
}

#[derive(serde::Deserialize)]
struct Config {
    mimi_name: String,
    tokenizer_name: String,
    card: usize,
    text_card: usize,
    dim: usize,
    n_q: usize,
    context: usize,
    max_period: f64,
    num_heads: usize,
    num_layers: usize,
    causal: bool,
    stt_config: SttConfig,
}

impl Config {
    fn model_config(&self) -> moshi::lm::Config {
        let lm_cfg = moshi::transformer::Config {
            d_model: self.dim,
            num_heads: self.num_heads,
            num_layers: self.num_layers,
            dim_feedforward: self.dim * 4,
            causal: self.causal,
            norm_first: true,
            bias_ff: false,
            bias_attn: false,
            layer_scale: None,
            context: self.context,
            max_period: self.max_period as usize,
            use_conv_block: false,
            use_conv_bias: true,
            cross_attention: None,
            gating: Some(candle_nn::Activation::Silu),
            norm: moshi::NormType::RmsNorm,
            positional_embedding: moshi::transformer::PositionalEmbedding::Rope,
            conv_layout: false,
            conv_kernel_size: 3,
            kv_repeat: 1,
            max_seq_len: 4096 * 4,
            shared_cross_attn: false,
        };
        moshi::lm::Config {
            transformer: lm_cfg,
            depformer: None,
            audio_vocab_size: self.card + 1,
            text_in_vocab_size: self.text_card + 1,
            text_out_vocab_size: self.text_card,
            audio_codebooks: self.n_q,
            conditioners: Default::default(),
            extra_heads: None,
        }
    }
}

pub struct Model {
    state: moshi::asr::State,
    tokenizer: sentencepiece::SentencePieceProcessor,
    dev: Device,
    /// Silence ajouté au début, comme le prévoit le modèle.
    prefix: usize,
    delay: usize,
}

impl Model {
    /// Charge le modèle (téléchargé une fois depuis Hugging Face, ~2 Go).
    pub fn load(send: &dyn Fn(Event)) -> Result<Self> {
        let dev = if crate::deps::cuda_ready() { Device::new_cuda(0)? } else { Device::Cpu };
        let api = hf_hub::api::sync::ApiBuilder::from_env().with_progress(false).build()?;
        let repo = api.model(HF_REPO.to_string());
        let cache = hf_hub::Cache::from_env().model(HF_REPO.to_string());
        if cache.get("model.safetensors").is_none() {
            send(Event::Status("Premier lancement : téléchargement du modèle de reconnaissance (environ 2 Go)…".into()));
        }
        let config: Config = serde_json::from_str(&std::fs::read_to_string(repo.get("config.json")?)?)?;
        let tokenizer = sentencepiece::SentencePieceProcessor::open(repo.get(&config.tokenizer_name)?)
            .map_err(|e| anyhow!("découpeur de mots : {e}"))?;
        let model_file = repo.get("model.safetensors")?;
        let mimi_file = repo.get(&config.mimi_name)?;
        send(Event::Status(if dev.is_cuda() { "Chargement du modèle sur la carte graphique…" } else { "Chargement du modèle (sans carte graphique NVIDIA : ce sera lent)…" }.into()));
        let dtype = dev.bf16_default_to_f32();
        let vb = unsafe { candle_nn::VarBuilder::from_mmaped_safetensors(&[&model_file], dtype, &dev)? };
        let lm = moshi::lm::LmModel::new(&config.model_config(), moshi::nn::MaybeQuantizedVarBuilder::Real(vb))?;
        let mimi = moshi::mimi::load(mimi_file.to_str().context("chemin du modèle")?, Some(32), &dev)?;
        let delay_tokens = (config.stt_config.audio_delay_seconds * 12.5) as usize;
        let state = moshi::asr::State::new(1, delay_tokens, 0., mimi, lm)?;
        let mut m = Self {
            state,
            tokenizer,
            dev,
            prefix: (config.stt_config.audio_silence_prefix_seconds * RATE as f64) as usize,
            delay: ((config.stt_config.audio_delay_seconds + 1.0) * RATE as f64) as usize,
        };
        // Silence d'amorce.
        let silence = vec![0f32; m.prefix];
        for c in silence.chunks(CHUNK) {
            if c.len() == CHUNK {
                m.step(c)?;
            }
        }
        Ok(m)
    }

    pub fn device_name(&self) -> &'static str {
        if self.dev.is_cuda() { "carte graphique" } else { "processeur" }
    }

    /// Un pas de 80 ms de son à 24 kHz → mots reconnus, avec l'instant où
    /// chacun a commencé (secondes). Le modèle rend un mot environ 0,5 s
    /// après l'avoir entendu : c'est le retard avec lequel il a été entraîné.
    pub fn step(&mut self, pcm: &[f32]) -> Result<Vec<(String, f64)>> {
        let t = Tensor::new(pcm, &self.dev)?.reshape((1, 1, ()))?;
        let msgs = self.state.step_pcm(t, None, &().into(), |_, _, _| ())?;
        let mut out = Vec::new();
        for m in msgs {
            if let moshi::asr::AsrMsg::Word { tokens, start_time, .. } = m {
                if let Ok(w) = self.tokenizer.decode_piece_ids(&tokens) {
                    let w = w.trim().to_string();
                    if !w.is_empty() {
                        out.push((w, start_time));
                    }
                }
            }
        }
        Ok(out)
    }

    /// Fichier audio entier → mots, avec leur instant (en secondes). Pour les essais.
    pub fn transcribe_file(&mut self, path: &str, secs: Option<f64>) -> Result<Vec<(f64, String, f64)>> {
        let (pcm, rate) = kaudio::pcm_decode(path)?;
        let mut pcm = if rate as usize != RATE { kaudio::resample(&pcm, rate as usize, RATE)? } else { pcm };
        if let Some(s) = secs {
            pcm.truncate((s * RATE as f64) as usize);
        }
        pcm.resize(pcm.len() + self.delay, 0.0);
        let mut out = Vec::new();
        for (i, c) in pcm.chunks(CHUNK).enumerate() {
            if c.len() < CHUNK {
                break;
            }
            // Instant où ce morceau de son est entièrement arrivé.
            let t = ((i + 1) * CHUNK) as f64 / RATE as f64;
            for (w, start) in self.step(c)? {
                out.push((t, w, start));
            }
        }
        Ok(out)
    }
}
