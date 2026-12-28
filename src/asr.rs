//! Écoute du micro et reconnaissance vocale locale (Kyutai STT 1B, français et
//! anglais, en continu). Tout tourne sur la machine : rien ne sort du PC.
//!
//! Deux fils : la capture audio (cpal) envoie des morceaux de son au fil de
//! reconnaissance, qui renvoie les mots à l'interface au fur et à mesure.
//!
//! Le micro n'est ouvert que pendant le suivi : la pause le ferme. Le modèle,
//! lui, reste chargé, pour reprendre sans attendre.

use anyhow::{Context, Result, anyhow};
use candle::{Device, Tensor};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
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
    /// Micro fermé, modèle toujours chargé.
    Paused,
    /// Le micro n'a pas pu être ouvert, ou s'est arrêté : une reprise peut suffire.
    Mic(String),
    /// La reconnaissance s'est arrêtée : il faut repartir de zéro.
    Error(String),
}

enum Order {
    /// Écouter ce micro (ou celui par défaut).
    Listen(Option<String>),
    Pause,
}

/// Reconnaissance chargée, micro ouvert ou non. L'arrêter = la lâcher (drop).
pub struct Listener {
    pub events: Receiver<Event>,
    /// Niveau du micro (0 à 1), pour l'indicateur.
    pub level: Arc<Mutex<f32>>,
    orders: Sender<Order>,
}

impl Listener {
    /// Ouvre le micro `mic` (ou celui par défaut), ou passe à celui-ci.
    pub fn listen(&self, mic: Option<String>) {
        let _ = self.orders.send(Order::Listen(mic));
    }

    /// Ferme le micro.
    pub fn pause(&self) {
        let _ = self.orders.send(Order::Pause);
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

/// Charge le modèle. Le micro reste fermé jusqu'au premier `Listener::listen`.
pub fn start(repaint: impl Fn() + Send + 'static) -> Listener {
    let (tx, events) = mpsc::channel();
    let (orders, order_rx) = mpsc::channel();
    let level = Arc::new(Mutex::new(0.0));
    {
        let level = level.clone();
        std::thread::spawn(move || {
            let send = |e: Event| {
                match &e {
                    Event::Status(m) | Event::Ready(m) => log(m),
                    Event::Mic(m) | Event::Error(m) => log(&format!("ERREUR : {m}")),
                    Event::Word(_) | Event::Paused => {}
                }
                let _ = tx.send(e);
                repaint();
            };
            if let Err(e) = run(&order_rx, &level, &send) {
                send(Event::Error(format!("{e:#}")));
            }
        });
    }
    Listener { events, level, orders }
}

fn run(orders: &Receiver<Order>, level: &Mutex<f32>, send: &dyn Fn(Event)) -> Result<()> {
    send(Event::Status("Chargement du modèle de reconnaissance…".into()));
    let mut model = Model::load(send)?;
    serve(orders, send, |mic| {
        let next = capture(&mut model, mic, orders, level, send);
        if let Ok(mut l) = level.lock() {
            *l = 0.0;
        }
        // Rien de ce qui a été entendu avant la pause ne doit ressortir à la reprise.
        model.restart()?;
        next
    })
}

/// Ce qui met fin à une écoute.
enum End {
    Order(Order),
    /// Micro indisponible.
    Mic(String),
    /// Plus personne n'attend de mots.
    Quit,
}

/// Suit les ordres, l'un après l'autre. `listen` rend la main, micro fermé, au suivant.
fn serve(orders: &Receiver<Order>, send: &dyn Fn(Event), mut listen: impl FnMut(Option<String>) -> Result<End>) -> Result<()> {
    let mut next = orders.recv();
    while let Ok(mut order) = next {
        // Seul le dernier ordre compte : une pause pendant le chargement n'ouvre pas le micro.
        loop {
            match orders.try_recv() {
                Ok(o) => order = o,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return Ok(()),
            }
        }
        next = match order {
            Order::Listen(mic) => match listen(mic)? {
                End::Order(o) => Ok(o),
                End::Mic(e) => {
                    send(Event::Mic(e));
                    orders.recv()
                }
                End::Quit => return Ok(()),
            },
            Order::Pause => {
                send(Event::Paused);
                orders.recv()
            }
        };
    }
    Ok(())
}

/// Écoute le micro jusqu'au prochain ordre. Le micro est fermé au retour.
fn capture(model: &mut Model, mic: Option<String>, orders: &Receiver<Order>, level: &Mutex<f32>, send: &dyn Fn(Event)) -> Result<End> {
    send(Event::Status("Ouverture du micro…".into()));
    let (audio_rx, _stream, rate, name) = match open_mic(mic) {
        Ok(m) => m,
        Err(e) => return Ok(End::Mic(format!("{e:#}"))),
    };
    send(Event::Ready(format!("{name} · {}", model.device_name())));

    let mut resampler = Resampler::new(rate);
    let mut buf: Vec<f32> = Vec::with_capacity(CHUNK * 4);
    loop {
        match orders.try_recv() {
            Ok(o) => return Ok(End::Order(o)),
            Err(TryRecvError::Disconnected) => return Ok(End::Quit),
            Err(TryRecvError::Empty) => {}
        }
        let block = match audio_rx.recv_timeout(Duration::from_millis(200)) {
            Ok(b) => b,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(_) => return Ok(End::Mic("le micro s'est arrêté".into())),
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
        m.prime()?;
        Ok(m)
    }

    /// Silence d'amorce.
    fn prime(&mut self) -> Result<()> {
        let silence = [0f32; CHUNK];
        for _ in 0..self.prefix / CHUNK {
            self.step(&silence)?;
        }
        Ok(())
    }

    /// Oublie tout ce qui a été entendu, comme après un chargement.
    pub fn restart(&mut self) -> Result<()> {
        self.state.reset()?;
        self.prime()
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// Joue `orders` d'un coup, puis ceux que chaque écoute reçoit à son tour, et rend le déroulé.
    fn play(orders: Vec<Order>, during: Vec<End>) -> Vec<String> {
        let (tx, rx) = mpsc::channel();
        for o in orders {
            tx.send(o).unwrap();
        }
        let tx = RefCell::new(Some(tx));
        let log = RefCell::new(Vec::new());
        let during = RefCell::new(during.into_iter());
        let send = |e: Event| {
            log.borrow_mut().push(match e {
                Event::Paused => "pause".into(),
                Event::Mic(e) => format!("micro : {e}"),
                _ => "autre".to_string(),
            });
            // Plus d'ordre à venir : l'interface est fermée.
            tx.borrow_mut().take();
        };
        serve(&rx, &send, |mic| {
            log.borrow_mut().push(format!("écoute {}", mic.as_deref().unwrap_or("par défaut")));
            Ok(during.borrow_mut().next().unwrap_or(End::Quit))
        })
        .unwrap();
        log.into_inner()
    }

    #[test]
    fn la_pause_ferme_le_micro() {
        assert_eq!(play(vec![Order::Listen(None)], vec![End::Order(Order::Pause)]), ["écoute par défaut", "pause"]);
    }

    #[test]
    fn pause_pendant_le_chargement() {
        // Le micro ne s'ouvre pas du tout.
        assert_eq!(play(vec![Order::Listen(None), Order::Pause], vec![]), ["pause"]);
        // Pause puis reprise : une seule ouverture.
        assert_eq!(play(vec![Order::Listen(None), Order::Pause, Order::Listen(None)], vec![]), ["écoute par défaut"]);
    }

    #[test]
    fn changement_de_micro() {
        let during = vec![End::Order(Order::Listen(Some("B".into())))];
        assert_eq!(play(vec![Order::Listen(Some("A".into()))], during), ["écoute A", "écoute B"]);
    }

    #[test]
    fn micro_indisponible_sans_tout_arreter() {
        assert_eq!(play(vec![Order::Listen(None)], vec![End::Mic("absent".into())]), ["écoute par défaut", "micro : absent"]);
    }
}
