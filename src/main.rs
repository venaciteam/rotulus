#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod asr;
#[cfg(windows)]
mod clavier;
mod deps;
mod ecrans;
mod glide;
#[cfg(target_os = "macos")]
mod leger;
#[cfg(target_os = "macos")]
mod mac;
#[cfg_attr(target_os = "macos", path = "maj_mac.rs")]
mod maj;
mod numbers;
mod script;
mod tracker;
#[cfg(windows)]
mod veille;

use std::path::PathBuf;

fn main() -> eframe::Result {
    // Installation, mise à jour et désinstallation par Velopack : sort tout de suite
    // quand le programme est lancé par l'installateur (sans effet sinon).
    #[cfg(not(target_os = "macos"))]
    velopack::VelopackApp::build().run();
    deps::activate();
    let args: Vec<String> = std::env::args().skip(1).collect();

    // `rotulus --preparer` : télécharge ce qui manque pour suivre la voix, sans fenêtre.
    if args.first().map(String::as_str) == Some("--preparer") {
        preparer();
        return Ok(());
    }

    // `rotulus --analyse script.md` : affiche le tri du script, sans fenêtre.
    if args.first().map(String::as_str) == Some("--analyse") {
        for path in &args[1..] {
            analyse(path);
        }
        return Ok(());
    }

    // `rotulus --suivi script.md audio.wav [secondes]` : essai du suivi sur un enregistrement.
    if args.first().map(String::as_str) == Some("--suivi") && args.len() >= 3 {
        let secs = args.get(3).and_then(|s| s.parse::<f64>().ok());
        if let Err(e) = essai_suivi(&args[1], &args[2], secs) {
            eprintln!("Erreur : {e:#}");
        }
        return Ok(());
    }

    let file = args.first().map(PathBuf::from);
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Rotulus")
            .with_inner_size([1280.0, 800.0])
            .with_icon(icone())
            .with_min_inner_size([480.0, 320.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Rotulus",
        options,
        Box::new(move |cc| {
            ecrans::installer(cc);
            Ok(Box::new(app::App::new(cc, file)))
        }),
    )
}

/// Icône de la fenêtre. Sur Mac, rien : le Dock montre celle de l'application, dessinée pour lui.
fn icone() -> eframe::egui::IconData {
    if cfg!(target_os = "macos") {
        return Default::default();
    }
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/logo/rotulus-256.png")).unwrap_or_default()
}

fn analyse(path: &str) {
    let src = match script::read(path.as_ref()) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{path} : {e}");
            return;
        }
    };
    let s = script::parse(&src, &[]);
    println!("== {path}");
    for (i, b) in s.blocks.iter().enumerate() {
        let tag = match &b.kind {
            script::Kind::Heading(l) => format!("TITRE{l}"),
            script::Kind::Text => "texte".into(),
            script::Kind::Screen => "ÉCRAN".into(),
            script::Kind::Voice(v) => format!("voix:{v}"),
            script::Kind::Note(n) => format!("note:{n}"),
        };
        let mut t = String::new();
        for sp in &b.spans {
            let mark = match (sp.dida, sp.bold, sp.italic) {
                (true, _, _) => "~",
                (_, true, true) => "***",
                (_, true, false) => "**",
                (_, false, true) => "_",
                _ => "",
            };
            t.push_str(&format!("{mark}{}{mark}", sp.text));
        }
        println!("{i:4} {tag:<12} {t}");
    }
    let mine = s.words.iter().filter(|w| !w.other).count();
    let other = s.words.len() - mine;
    println!(
        "-- {} blocs, {mine} mots à dire, {other} mots d'autres voix · {} commentaires, {} surlignages, {} encadrés retirés · sources ignorées : {} · en-tête YAML : {}",
        s.blocks.len(),
        s.stats.comments,
        s.stats.marks,
        s.stats.callouts,
        s.stats.sources_cut,
        s.stats.frontmatter
    );
}

fn preparer() {
    let st = deps::status();
    println!(
        "Carte : {} · à télécharger : NVIDIA {} , modèle {}",
        match &st.gpu {
            deps::Gpu::Ok if cfg!(target_os = "macos") => "puce graphique du Mac".to_string(),
            deps::Gpu::Ok => "NVIDIA, pilote à jour".to_string(),
            deps::Gpu::NoNvidia => "pas de carte NVIDIA".to_string(),
            deps::Gpu::OldDriver(v) => format!("pilote trop ancien (CUDA {}.{})", v / 1000, v % 1000 / 10),
            deps::Gpu::OldCard(n, (a, b)) => format!("{n}, génération {a}.{b} trop ancienne (8.0 au moins)"),
        },
        deps::human(st.cuda_bytes()),
        deps::human(st.model_bytes())
    );
    let progress = std::sync::Arc::new(std::sync::Mutex::new(deps::Progress::default()));
    let p2 = progress.clone();
    let job = std::thread::spawn(move || deps::install(&p2));
    let mut last = String::new();
    while !job.is_finished() {
        std::thread::sleep(std::time::Duration::from_secs(2));
        if let Ok(p) = progress.lock() {
            let line = format!("{} · {} / {}", p.step, deps::human(p.done), deps::human(p.total));
            if line != last {
                println!("{line}");
                last = line;
            }
        }
    }
    match job.join() {
        Ok(Ok(())) => println!("Prêt. {}", if deps::status().ready() { "Tout est en place." } else { "Il manque encore quelque chose." }),
        Ok(Err(e)) => println!("Échec : {e:#}"),
        Err(_) => println!("Échec."),
    }
}

fn essai_suivi(script_path: &str, audio: &str, secs: Option<f64>) -> anyhow::Result<()> {
    let s = script::parse(&script::read(script_path.as_ref())?, &[]);
    let words = s.words.clone();
    let mut tracker = tracker::Tracker::new(&s, |i| !words[i].other);
    let t0 = std::time::Instant::now();
    let mut model = asr::Model::load(&|e| {
        if let asr::Event::Status(m) = e {
            println!("{m}");
        }
    })?;
    println!("Modèle prêt en {:.1} s ({})", t0.elapsed().as_secs_f64(), model.device_name());
    let t1 = std::time::Instant::now();
    let (heard, mut steps) = model.transcribe_file(audio, secs)?;
    let dur = heard.last().map_or(0.0, |h| h.0);
    println!(
        "{} mots reconnus sur {:.0} s d'audio en {:.1} s",
        heard.len(),
        dur,
        t1.elapsed().as_secs_f64()
    );
    // Au-delà de 80 ms par pas, le direct ne tient plus.
    let late = steps.iter().filter(|&&s| s > 80.0).count();
    steps.sort_by(f64::total_cmp);
    if let Some(&worst) = steps.last() {
        let at = |q: f64| steps[((steps.len() - 1) as f64 * q) as usize];
        println!(
            "Calcul par pas de 80 ms : médiane {:.1} ms, 95 % sous {:.1} ms, pire {worst:.1} ms, {late} sur {} en retard",
            at(0.5),
            at(0.95),
            steps.len()
        );
    }
    if std::env::var_os("ROTULUS_MOTS").is_some() {
        println!("{}", heard.iter().map(|h| h.1.as_str()).collect::<Vec<_>>().join(" "));
    }
    let ctx = |p: usize| -> String {
        let lo = p.saturating_sub(3);
        let hi = (p + 4).min(words.len());
        (lo..hi)
            .map(|i| if i == p { format!("[{}]", words[i].norm) } else { words[i].norm.clone() })
            .collect::<Vec<_>>()
            .join(" ")
    };
    let (mut backs, mut last, mut next_report) = (0, 0usize, 0.0);
    // Délai : début du mot (dans le son) → mot rendu par le modèle.
    let (mut lag_sum, mut lag_n) = (0.0, 0usize);
    for (t, w, start) in &heard {
        lag_sum += t - start;
        lag_n += 1;
        tracker.hear(w);
        if let Some(p) = Some(tracker.word()).filter(|&p| p != last) {
            if p < last {
                backs += 1;
                println!("  ↩ {t:6.1} s  retour de {} mots : {}", last - p, ctx(p));
            } else if p > last + 15 {
                println!("  ↪ {t:6.1} s  saut de {} mots : {}", p - last, ctx(p));
            }
            last = p;
        }
        if *t >= next_report {
            println!("{t:6.1} s  entendu « {w} »  → {}", ctx(tracker.word()));
            next_report += 15.0;
        }
    }
    let mine = words.iter().filter(|w| !w.other).count();
    println!(
        "Fin : mot {} sur {} ({} %) · {} retours en arrière",
        tracker.word(),
        words.len(),
        tracker.word() * 100 / words.len().max(1),
        backs
    );
    println!(
        "Délai moyen entre le début d'un mot et sa reconnaissance : {:.2} s",
        lag_sum / lag_n.max(1) as f64
    );
    let _ = mine;
    Ok(())
}
