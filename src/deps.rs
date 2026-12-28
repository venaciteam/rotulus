//! Premier lancement : ce qu'il faut pour suivre la voix, et son installation.
//!
//! - Les bibliothèques de calcul NVIDIA (CUDA 12.9), téléchargées depuis le site
//!   de NVIDIA (paquets « redist », dont la redistribution est autorisée) et
//!   rangées dans `%LOCALAPPDATA%\Rotulus\cuda-12.9`. Le programme les charge à
//!   la demande (/DELAYLOAD, voir `.cargo/config.toml`) : il démarre sans elles,
//!   sauf cudart64_12.dll (0,6 Mo), livrée à côté du programme.
//! - Le modèle de reconnaissance Kyutai, depuis Hugging Face, dans le cache
//!   habituel (`HF_HOME`, sinon `~/.cache/huggingface`).
//!
//! Sur Mac, pas de bibliothèques à installer : seulement le modèle, dans
//! `~/Library/Application Support/Rotulus`, dont Rotulus fait une version allégée (`leger.rs`).
//!
//! Tout est vérifié avant usage ; rien ne s'installe ailleurs.

use anyhow::{Context, Result, anyhow, bail};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::Mutex;

/// Version de CUDA avec laquelle Rotulus est compilé.
const CUDA_DIR: &str = "cuda-12.9";
/// Pilote minimal : les noyaux de calcul sont compilés pour CUDA 12.9.
const MIN_DRIVER: i32 = 12090;
const NVIDIA: &str = "https://developer.download.nvidia.com/compute/cuda/redist/";

pub struct CudaPart {
    pub label: &'static str,
    path: &'static str,
    sha256: &'static str,
    pub size: u64,
    dlls: &'static [&'static str],
}

/// Paquets de CUDA 12.9.1 (manifeste `redistrib_12.9.1.json` de NVIDIA).
/// cudart64_12.dll n'en fait pas partie : elle est livrée à côté du programme
/// (chargée dès le démarrage, voir `.cargo/config.toml`).
const CUDA_PARTS: [CudaPart; 2] = [    CudaPart {
        label: "cuBLAS (calcul matriciel)",
        path: "libcublas/windows-x86_64/libcublas-windows-x86_64-12.9.1.4-archive.zip",
        sha256: "d534d98b0b453a98914dbf3adf47d7e84b55037abf02f87466439e1dcef581ed",
        size: 549_755_186,
        dlls: &["cublas64_12.dll", "cublasLt64_12.dll"],
    },
    CudaPart {
        label: "cuRAND (nombres aléatoires)",
        path: "libcurand/windows-x86_64/libcurand-windows-x86_64-10.3.10.19-archive.zip",
        sha256: "d0411f0b8c07e90d0fb6e01bfa7a54c9cb80f2ddf67e4ded2d96a50e19aadad6",
        size: 67_904_600,
        dlls: &["curand64_10.dll"],
    },
];

/// Fichiers du modèle de reconnaissance, avec leur taille.
const MODEL_FILES: [(&str, u64); 4] = [
    ("config.json", 1_315),
    ("tokenizer_en_fr_audio_8000.model", 120_378),
    ("mimi-pytorch-e351c8d8@125.safetensors", 384_644_900),
    ("model.safetensors", 1_978_522_200),
];

/// Génération minimale : 8.0 (RTX 30, A100). Les noyaux sont compilés pour
/// elle (`CUDA_COMPUTE_CAP=80`) et le modèle calcule en bfloat16, que les
/// cartes plus anciennes (RTX 20, GTX 16 et avant) ne savent pas faire.
const MIN_COMPUTE: (i32, i32) = (8, 0);

#[derive(Clone, PartialEq)]
pub enum Gpu {
    Ok,
    /// Pas de pilote NVIDIA sur cette machine.
    NoNvidia,
    /// Pilote trop ancien (version CUDA qu'il gère, par ex. 12040).
    OldDriver(i32),
    /// Carte d'une génération trop ancienne (nom, génération).
    OldCard(String, (i32, i32)),
}

pub struct Status {
    pub gpu: Gpu,
    pub cuda_missing: Vec<&'static CudaPart>,
    pub model_missing: Vec<(&'static str, u64)>,
    /// Le modèle allégé reste à fabriquer (Mac seulement).
    pub light_missing: bool,
}

impl Status {
    pub fn ready(&self) -> bool {
        self.gpu == Gpu::Ok && self.cuda_missing.is_empty() && self.model_missing.is_empty() && !self.light_missing
    }

    pub fn cuda_bytes(&self) -> u64 {
        self.cuda_missing.iter().map(|p| p.size).sum()
    }

    pub fn model_bytes(&self) -> u64 {
        self.model_missing.iter().map(|m| m.1).sum()
    }
}

/// Avancement du téléchargement, lu par l'interface.
#[derive(Default, Clone)]
pub struct Progress {
    pub step: String,
    pub done: u64,
    pub total: u64,
}

/// Dossier des bibliothèques CUDA téléchargées.
pub fn cuda_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("Rotulus").join(CUDA_DIR)
}

/// À appeler au tout début : Windows cherchera aussi les bibliothèques CUDA
/// dans leur dossier quand le programme en aura besoin.
pub fn activate() {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        let wide: Vec<u16> = cuda_dir().as_os_str().encode_wide().chain([0]).collect();
        unsafe {
            windows_sys::Win32::System::LibraryLoader::SetDllDirectoryW(wide.as_ptr());
        }
    }
}

/// Carte NVIDIA et pilote, interrogés par le pilote lui-même (nvcuda.dll),
/// sans les bibliothèques CUDA. Le calcul se fait sur la première carte.
/// Sur Mac, la puce graphique est toujours là : rien à vérifier.
pub fn gpu() -> Gpu {
    if cfg!(target_os = "macos") {
        return Gpu::Ok;
    }
    type GetVersion = unsafe extern "system" fn(*mut i32) -> i32;
    type Init = unsafe extern "system" fn(u32) -> i32;
    type GetCount = unsafe extern "system" fn(*mut i32) -> i32;
    type GetDevice = unsafe extern "system" fn(*mut i32, i32) -> i32;
    type GetAttribute = unsafe extern "system" fn(*mut i32, i32, i32) -> i32;
    type GetName = unsafe extern "system" fn(*mut u8, i32, i32) -> i32;
    let Ok(lib) = (unsafe { libloading::Library::new("nvcuda.dll") }) else { return Gpu::NoNvidia };
    unsafe {
        let (Ok(version), Ok(init), Ok(count), Ok(device), Ok(attribute), Ok(name)) = (
            lib.get::<GetVersion>(b"cuDriverGetVersion\0"),
            lib.get::<Init>(b"cuInit\0"),
            lib.get::<GetCount>(b"cuDeviceGetCount\0"),
            lib.get::<GetDevice>(b"cuDeviceGet\0"),
            lib.get::<GetAttribute>(b"cuDeviceGetAttribute\0"),
            lib.get::<GetName>(b"cuDeviceGetName\0"),
        ) else {
            return Gpu::NoNvidia;
        };
        let mut v = 0;
        if version(&mut v) != 0 {
            return Gpu::NoNvidia;
        }
        if v < MIN_DRIVER {
            return Gpu::OldDriver(v);
        }
        let (mut n, mut dev) = (0, 0);
        if init(0) != 0 || count(&mut n) != 0 || n == 0 || device(&mut dev, 0) != 0 {
            return Gpu::NoNvidia;
        }
        // CU_DEVICE_ATTRIBUTE_COMPUTE_CAPABILITY_MAJOR (75) et _MINOR (76).
        let (mut major, mut minor) = (0, 0);
        if attribute(&mut major, 75, dev) != 0 || attribute(&mut minor, 76, dev) != 0 {
            return Gpu::NoNvidia;
        }
        if (major, minor) < MIN_COMPUTE {
            let mut buf = [0u8; 128];
            let label = if name(buf.as_mut_ptr(), buf.len() as i32, dev) == 0 {
                let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
                String::from_utf8_lossy(&buf[..end]).into_owned()
            } else {
                "carte NVIDIA".into()
            };
            return Gpu::OldCard(label, (major, minor));
        }
    }
    Gpu::Ok
}

/// Carte, pilote et bibliothèques prêts : le calcul peut se faire sur la carte.
pub fn cuda_ready() -> bool {
    cfg!(feature = "cuda") && CUDA_PARTS.iter().all(cuda_present) && gpu() == Gpu::Ok
}

fn cuda_present(p: &CudaPart) -> bool {
    p.dlls.iter().all(|d| cuda_dir().join(d).is_file())
}

/// Fichier du modèle déjà sur cette machine : dans le dossier de Rotulus (Mac), ou dans le cache
/// habituel de Hugging Face.
pub fn model_file(name: &str) -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    if let Some(p) = crate::leger::cache().and_then(|c| c.model(crate::asr::HF_REPO.to_string()).get(name)) {
        return Some(p);
    }
    hf_hub::Cache::from_env().model(crate::asr::HF_REPO.to_string()).get(name)
}

#[cfg(target_os = "macos")]
fn light_missing() -> bool {
    !crate::leger::path().is_some_and(|p| p.is_file())
}

#[cfg(not(target_os = "macos"))]
fn light_missing() -> bool {
    false
}

pub fn status() -> Status {
    // Une fois le modèle allégé fabriqué, le complet ne sert plus.
    let light_missing = light_missing();
    let needed = |f: &str| light_missing || cfg!(not(target_os = "macos")) || f != "model.safetensors";
    Status {
        gpu: gpu(),
        cuda_missing: CUDA_PARTS.iter().filter(|p| !cfg!(target_os = "macos") && !cuda_present(p)).collect(),
        model_missing: MODEL_FILES.iter().copied().filter(|(f, _)| needed(f) && model_file(f).is_none()).collect(),
        light_missing,
    }
}

/// Télécharge ce qui manque. `progress` est mis à jour au fil de l'eau.
pub fn install(progress: &Mutex<Progress>) -> Result<()> {
    let st = status();
    let total = st.cuda_bytes() + st.model_bytes();
    let set = |f: &dyn Fn(&mut Progress)| {
        if let Ok(mut p) = progress.lock() {
            f(&mut p);
        }
    };
    set(&|p| *p = Progress { step: String::new(), done: 0, total });
    let mut base = 0u64;
    for part in &st.cuda_missing {
        set(&|p| p.step = format!("Bibliothèques NVIDIA : {}", part.label));
        install_cuda_part(part, |n| set(&|p| p.done = base + n))
            .with_context(|| format!("bibliothèques NVIDIA ({})", part.label))?;
        base += part.size;
    }
    let builder = hf_hub::api::sync::ApiBuilder::from_env().with_progress(false);
    #[cfg(target_os = "macos")]
    let builder = {
        let cache = crate::leger::cache().context("dossier personnel introuvable")?;
        // Le modèle téléchargé et sa version allégée se côtoient le temps de la fabrication.
        let need = total + if st.light_missing { crate::leger::SIZE } else { 0 };
        if let Some(free) = crate::mac::free_space(cache.path()).filter(|&f| f < need + 500_000_000) {
            bail!("place insuffisante sur le disque : {} nécessaires, {} libres", human(need + 500_000_000), human(free));
        }
        builder.with_cache_dir(cache.path().clone())
    };
    let api = builder.build()?;
    let repo = api.model(crate::asr::HF_REPO.to_string());
    for (file, size) in &st.model_missing {
        set(&|p| p.step = "Modèle de reconnaissance vocale".into());
        let start = base;
        let report = |n: u64| set(&|p| p.done = start + n);
        repo.download_with_progress(file, HfProgress { done: 0, report: &report })
            .with_context(|| format!("modèle de reconnaissance ({file})"))?;
        base += size;
    }
    #[cfg(target_os = "macos")]
    if st.light_missing {
        let source = model_file("model.safetensors").context("modèle introuvable après le téléchargement")?;
        set(&|p| *p = Progress { step: "Adaptation du modèle à ce Mac".into(), done: 0, total: crate::leger::SIZE });
        let report = |f: f64| set(&|p| p.done = (f * crate::leger::SIZE as f64) as u64);
        // Celui du cache de Hugging Face peut servir à d'autres logiciels : Rotulus n'y touche pas.
        let forget = || {
            if crate::leger::cache().is_some_and(|c| source.starts_with(c.path())) {
                // Un lien, et le fichier qu'il désigne, rangé à côté par hf-hub.
                if let (Ok(link), Some(dir)) = (std::fs::read_link(&source), source.parent()) {
                    let _ = std::fs::remove_file(dir.join(link));
                }
                let _ = std::fs::remove_file(&source);
            }
        };
        if !crate::leger::intact(&source, &report)? {
            forget();
            bail!("modèle de reconnaissance abîmé pendant le téléchargement (empreinte différente), réessayez");
        }
        // En cas d'échec ici (disque plein…), le modèle téléchargé reste : inutile de le reprendre.
        crate::leger::make(&source, &report).context("adaptation du modèle")?;
        forget();
        return Ok(());
    }
    set(&|p| {
        p.done = total;
        p.step = "Terminé".into();
    });
    Ok(())
}

struct HfProgress<'a> {
    done: u64,
    report: &'a dyn Fn(u64),
}

impl hf_hub::api::Progress for HfProgress<'_> {
    fn init(&mut self, _size: usize, _filename: &str) {}
    fn update(&mut self, size: usize) {
        self.done += size as u64;
        (self.report)(self.done);
    }
    fn finish(&mut self) {}
}

/// Télécharge un paquet NVIDIA, vérifie son empreinte, en extrait les DLL.
fn install_cuda_part(part: &CudaPart, report: impl Fn(u64)) -> Result<()> {
    let dir = cuda_dir();
    std::fs::create_dir_all(&dir)?;
    let zip_path = dir.join("telechargement.zip");
    {
        let resp = ureq::get(&format!("{NVIDIA}{}", part.path)).call().context("connexion au site de NVIDIA")?;
        let mut reader = resp.into_reader();
        let mut file = std::fs::File::create(&zip_path)?;
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; 1 << 20];
        let mut done = 0u64;
        loop {
            let n = reader.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            file.write_all(&buf[..n])?;
            done += n as u64;
            report(done);
        }
        let hash: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if hash != part.sha256 {
            drop(file);
            let _ = std::fs::remove_file(&zip_path);
            bail!("fichier abîmé pendant le téléchargement (empreinte différente), réessayez");
        }
    }
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&zip_path)?)?;
    for dll in part.dlls {
        let name = (0..archive.len())
            .filter_map(|i| archive.name_for_index(i).map(str::to_string))
            .find(|n| n.ends_with(&format!("/bin/{dll}")))
            .ok_or_else(|| anyhow!("{dll} absent du paquet"))?;
        let mut entry = archive.by_name(&name)?;
        let tmp = dir.join(format!("{dll}.part"));
        let mut out = std::fs::File::create(&tmp)?;
        std::io::copy(&mut entry, &mut out)?;
        drop(out);
        std::fs::rename(&tmp, dir.join(dll))?;
    }
    drop(archive);
    std::fs::remove_file(&zip_path)?;
    Ok(())
}

/// Taille lisible : « 620 Mo », « 2,4 Go ».
pub fn human(bytes: u64) -> String {
    let mb = bytes as f64 / 1e6;
    if mb >= 1000.0 { format!("{:.1} Go", mb / 1000.0).replace('.', ",") } else { format!("{mb:.0} Mo") }
}
