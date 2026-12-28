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

/// Dossier du journal : `%LOCALAPPDATA%\Rotulus`, ou `~/Library/Logs/Rotulus` sur Mac.
fn log_dir() -> Option<std::path::PathBuf> {
    #[cfg(target_os = "macos")]
    return crate::mac::log_dir();
    #[cfg(not(target_os = "macos"))]
    std::env::var_os("LOCALAPPDATA").map(|d| std::path::PathBuf::from(d).join("Rotulus"))
}

/// Journal de l'écoute, dans `rotulus.log`.
pub fn log(msg: &str) {
    use std::io::Write;
    let Some(dir) = log_dir() else { return };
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
    #[cfg(target_os = "macos")]
    if let Some(end) = mic_access(orders, send) {
        return Ok(end);
    }
    send(Event::Status("Ouverture du micro…".into()));
    let (audio_rx, _stream, rate, name) = match open_mic(mic) {
        Ok(m) => m,
        Err(e) => return Ok(End::Mic(format!("{e:#}"))),
    };
    send(Event::Ready(format!("{name} · {}", model.device_name())));

    let mut resampler = Resampler::new(rate);
    let mut buf: Vec<f32> = Vec::with_capacity(CHUNK * 4);
    let mut pace = Pace::default();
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
            let t = std::time::Instant::now();
            for (w, _) in model.step(&chunk)? {
                send(Event::Word(w));
            }
            pace.0.push(t.elapsed().as_secs_f32() * 1000.0);
        }
    }
}

/// Durée de calcul de chaque pas (ms), notée dans le journal à la fin de l'écoute : au-delà de
/// 80 ms, le texte prend du retard sur la voix.
#[derive(Default)]
struct Pace(Vec<f32>);

impl Drop for Pace {
    fn drop(&mut self) {
        let late = self.0.iter().filter(|&&t| t > 80.0).count();
        self.0.sort_by(f32::total_cmp);
        if let Some(worst) = self.0.last() {
            let (n, middle) = (self.0.len(), self.0[self.0.len() / 2]);
            log(&format!("Écoute de {:.0} s : calcul {middle:.0} ms par pas de 80 ms, au pire {worst:.0} ms, {late} pas en retard sur {n}", n as f32 * 0.08));
        }
    }
}

/// Attend l'accord de macOS pour le micro. Rend ce qui empêche d'écouter, s'il y a lieu.
#[cfg(target_os = "macos")]
fn mic_access(orders: &Receiver<Order>, send: &dyn Fn(Event)) -> Option<End> {
    let refused = || End::Mic("accès refusé à Rotulus, à autoriser dans Réglages Système › Confidentialité et sécurité › Microphone".into());
    let answer = match crate::mac::mic() {
        crate::mac::Mic::Allowed => return None,
        crate::mac::Mic::Denied => return Some(refused()),
        crate::mac::Mic::Asking(rx) => rx,
    };
    send(Event::Status("En attente de l'autorisation du micro…".into()));
    loop {
        match orders.try_recv() {
            Ok(o) => return Some(End::Order(o)),
            Err(TryRecvError::Disconnected) => return Some(End::Quit),
            Err(TryRecvError::Empty) => {}
        }
        match answer.recv_timeout(Duration::from_millis(200)) {
            Ok(true) => return None,
            Ok(false) | Err(mpsc::RecvTimeoutError::Disconnected) => return Some(refused()),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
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
        let dev = if cfg!(target_os = "macos") {
            Device::new_metal(0)?
        } else if crate::deps::cuda_ready() {
            Device::new_cuda(0)?
        } else {
            Device::Cpu
        };
        let api = hf_hub::api::sync::ApiBuilder::from_env().with_progress(false).build()?;
        let repo = api.model(HF_REPO.to_string());
        // Déjà là, ou téléchargé à l'instant.
        let file = |name: &str| crate::deps::model_file(name).map_or_else(|| repo.get(name), Ok);
        #[cfg(not(target_os = "macos"))]
        if crate::deps::model_file("model.safetensors").is_none() {
            send(Event::Status("Premier lancement : téléchargement du modèle de reconnaissance (environ 2 Go)…".into()));
        }
        let config: Config = serde_json::from_str(&std::fs::read_to_string(file("config.json")?)?)?;
        let tokenizer = sentencepiece::SentencePieceProcessor::open(file(&config.tokenizer_name)?)
            .map_err(|e| anyhow!("découpeur de mots : {e}"))?;
        let mimi_file = file(&config.mimi_name)?;
        send(Event::Status(match dev {
            Device::Metal(_) => "Chargement du modèle…",
            Device::Cuda(_) => "Chargement du modèle sur la carte graphique…",
            Device::Cpu => "Chargement du modèle (sans carte graphique NVIDIA : ce sera lent)…",
        }.into()));
        #[cfg(target_os = "macos")]
        let vb = {
            let light = crate::leger::path().context("dossier personnel introuvable")?;
            moshi::nn::MaybeQuantizedVarBuilder::Quantized(
                candle_transformers::quantized_var_builder::VarBuilder::from_gguf(light, &dev)?,
            )
        };
        #[cfg(not(target_os = "macos"))]
        let vb = {
            let model_file = file("model.safetensors")?;
            moshi::nn::MaybeQuantizedVarBuilder::Real(unsafe {
                candle_nn::VarBuilder::from_mmaped_safetensors(&[&model_file], dev.bf16_default_to_f32(), &dev)?
            })
        };
        let lm = moshi::lm::LmModel::new(&config.model_config(), vb)?;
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
        if m.dev.is_metal() {
            // macOS prépare ses calculs au premier pas (jusqu'à 6 s la toute première fois) : autant
            // que ce soit ici, plutôt qu'aux premiers mots.
            m.step(&[0f32; CHUNK])?;
            m.state.reset()?;
        }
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
        match self.dev {
            Device::Metal(_) => "puce graphique",
            Device::Cuda(_) => "carte graphique",
            Device::Cpu => "processeur",
        }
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

    /// Fichier audio entier → mots, avec leur instant (en secondes), et durée de calcul
    /// de chaque pas de 80 ms (en ms). Pour les essais.
    #[allow(clippy::type_complexity)]
    pub fn transcribe_file(&mut self, path: &str, secs: Option<f64>) -> Result<(Vec<(f64, String, f64)>, Vec<f64>)> {
        let (pcm, rate) = kaudio::pcm_decode(path)?;
        let mut pcm = if rate as usize != RATE { kaudio::resample(&pcm, rate as usize, RATE)? } else { pcm };
        if let Some(s) = secs {
            pcm.truncate((s * RATE as f64) as usize);
        }
        pcm.resize(pcm.len() + self.delay, 0.0);
        let (mut out, mut steps) = (Vec::new(), Vec::new());
        for (i, c) in pcm.chunks(CHUNK).enumerate() {
            if c.len() < CHUNK {
                break;
            }
            // Instant où ce morceau de son est entièrement arrivé.
            let t = ((i + 1) * CHUNK) as f64 / RATE as f64;
            let t0 = std::time::Instant::now();
            for (w, start) in self.step(c)? {
                out.push((t, w, start));
            }
            steps.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        Ok((out, steps))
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
