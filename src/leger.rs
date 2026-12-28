//! Modèle allégé pour Mac.
//!
//! Le modèle complet est trop lent pour les premières puces d'Apple : 62 ms de calcul pour 80 ms de
//! son sur un M1. Ses couches de calcul passent en 8 bits, le reste ne bouge pas : 37 ms, et les
//! mêmes mots. Le fichier se fabrique sur place, une fois, à partir du modèle officiel.

use anyhow::{Context, Result};
use candle::quantized::{GgmlDType, QTensor, gguf_file};
use candle::{DType, Device};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// Empreinte du modèle officiel (`model.safetensors`).
const SOURCE_SHA256: &str = "b9e97c53229dce728d65c76bfa892f7b563c69d671899f0ebc6518582dddec6f";
/// Taille du fichier fabriqué.
pub const SIZE: u64 = 1_193_000_000;

/// Dossier des téléchargements de Rotulus.
pub fn cache() -> Option<hf_hub::Cache> {
    crate::mac::support_dir().map(|d| hf_hub::Cache::new(d.join("modele")))
}

pub fn path() -> Option<PathBuf> {
    crate::mac::support_dir().map(|d| d.join("modele/stt-1b-en_fr-8bits.gguf"))
}

/// Vérifie que le modèle officiel est arrivé entier : faux s'il est abîmé. `report` : part faite
/// de toute l'adaptation, dont cette étape est le premier tiers.
pub fn intact(source: &Path, report: &dyn Fn(f64)) -> Result<bool> {
    let total = std::fs::metadata(source)?.len() as f64;
    let mut file = std::fs::File::open(source)?;
    let (mut hasher, mut buf, mut done) = (Sha256::new(), vec![0u8; 4 << 20], 0u64);
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        done += n as u64;
        report(done as f64 / total / 3.0);
    }
    let hash: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
    Ok(hash == SOURCE_SHA256)
}

/// Fait la version allégée du modèle officiel, déjà vérifié.
pub fn make(source: &Path, report: &dyn Fn(f64)) -> Result<()> {
    let out = path().context("dossier personnel introuvable")?;
    let total = std::fs::metadata(source)?.len() as f64;
    // Un élément à la fois : le modèle complet ne tient pas à l'aise dans 8 Go de mémoire.
    let model = unsafe { candle::safetensors::MmapedSafetensors::new(source)? };
    let names: Vec<(String, u64)> = model.tensors().iter().map(|(n, t)| (n.clone(), t.data().len() as u64)).collect();
    let (mut light, mut done) = (Vec::with_capacity(names.len()), 0u64);
    for (name, size) in names {
        let t = model.load(&name, &Device::Cpu)?.to_dtype(DType::F32)?;
        let kind = match t.rank() {
            2 if name.starts_with("transformer.") || name == "text_linear.weight" => GgmlDType::Q8_0,
            2 => GgmlDType::F16,
            _ => GgmlDType::F32,
        };
        light.push((name, QTensor::quantize(&t, kind)?));
        done += size;
        report(1.0 / 3.0 + done as f64 / total / 2.0);
    }
    std::fs::create_dir_all(out.parent().context("dossier du modèle")?)?;
    // Écrit à côté, puis renommé : une coupure ne laisse pas un modèle à moitié fait.
    let part = out.with_extension("part");
    let refs: Vec<(&str, &QTensor)> = light.iter().map(|(n, t)| (n.as_str(), t)).collect();
    let mut w = std::io::BufWriter::new(std::fs::File::create(&part)?);
    gguf_file::write(&mut w, &[], &refs)?;
    w.flush()?;
    w.get_ref().sync_all()?;
    std::fs::rename(&part, &out)?;
    report(1.0);
    Ok(())
}
