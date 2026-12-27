//! Mouvement du texte à l'écran : départ doux, accélération, arrivée douce.

/// Durée d'un déplacement d'une ligne, en secondes. Le suivi passe à la ligne quand la voix
/// arrive aux derniers mots : plus lent, la ligne suivante bougerait encore au moment de la lire.
const LINE_TIME: f32 = 0.55;
/// Un grand déplacement prend plus de temps, sans dépasser cette durée.
const MAX_TIME: f32 = 1.1;

/// Durée d'un déplacement de `distance`, pour des lignes de hauteur `line`.
pub fn time(distance: f32, line: f32) -> f32 {
    let lines = (distance.abs() / line.max(1.0)).max(1.0);
    (LINE_TIME * lines.powf(0.25)).min(MAX_TIME)
}

/// Écart entre la place affichée et la place voulue, ramené à zéro en douceur.
///
/// La courbe est celle d'un geste naturel (à-coups les plus faibles possibles) : vitesse et
/// accélération nulles à l'arrivée, et reprises telles quelles quand le but change en route.
#[derive(Clone, Copy, Default)]
pub struct Glide {
    /// Coefficients de la courbe, en fonction du temps rapporté à la durée (0 à 1).
    curve: [f32; 6],
    elapsed: f32,
    time: f32,
}

impl Glide {
    /// Part de l'écart `gap`, à la vitesse `speed` (par seconde), pour arriver dans `time` secondes.
    pub fn start(&mut self, gap: f32, speed: f32, time: f32) {
        self.plan(gap, speed, 0.0, time);
    }

    /// Le but vient de changer : l'écart grandit de `delta`, sans rupture dans le mouvement.
    pub fn push(&mut self, delta: f32, time: f32) {
        let (gap, speed, accel) = self.state();
        self.plan(gap + delta, speed, accel, time);
    }

    pub fn stop(&mut self) {
        *self = Self::default();
    }

    pub fn advance(&mut self, dt: f32) {
        self.elapsed += dt;
        if self.elapsed >= self.time {
            self.stop();
        }
    }

    pub fn moving(&self) -> bool {
        self.time > 0.0
    }

    /// Écart restant.
    pub fn gap(&self) -> f32 {
        self.state().0
    }

    /// Écart, vitesse et accélération à cet instant.
    fn state(&self) -> (f32, f32, f32) {
        if !self.moving() {
            return (0.0, 0.0, 0.0);
        }
        let s = self.elapsed / self.time;
        let [a, b, c, d, e, f] = self.curve;
        (
            a + s * (b + s * (c + s * (d + s * (e + s * f)))),
            (b + s * (2.0 * c + s * (3.0 * d + s * (4.0 * e + s * 5.0 * f)))) / self.time,
            (2.0 * c + s * (6.0 * d + s * (12.0 * e + s * 20.0 * f))) / (self.time * self.time),
        )
    }

    fn plan(&mut self, gap: f32, speed: f32, accel: f32, time: f32) {
        let (v, a) = (speed * time, accel * time * time);
        self.curve = [
            gap,
            v,
            0.5 * a,
            -10.0 * gap - 6.0 * v - 1.5 * a,
            15.0 * gap + 8.0 * v + 1.5 * a,
            -6.0 * gap - 3.0 * v - 0.5 * a,
        ];
        self.elapsed = 0.0;
        self.time = time;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE: f32 = 60.0;

    /// Écarts image par image, pour un déplacement d'une ligne.
    fn run(gap: f32, fps: f32) -> Vec<f32> {
        let mut g = Glide::default();
        g.push(gap, time(gap, LINE));
        let mut out = vec![g.gap()];
        while g.moving() {
            g.advance(1.0 / fps);
            out.push(g.gap());
        }
        out
    }

    #[test]
    fn depart_doux_acceleration_arrivee_douce() {
        for gap in [LINE, -LINE] {
            let steps: Vec<f32> = run(gap, 100.0).windows(2).map(|w| (w[0] - w[1]) / gap).collect();
            let peak = steps.iter().cloned().fold(0.0, f32::max);
            let top = steps.iter().position(|&s| s == peak).unwrap() as f32 / steps.len() as f32;
            assert!(steps[0] < 0.001, "départ brutal : {}", steps[0]);
            assert!(*steps.last().unwrap() < 0.001, "arrivée brutale");
            assert!((0.4..0.6).contains(&top), "vitesse maximale à {top}");
            assert!(steps.iter().all(|&s| s >= -1e-4), "retour en arrière");
            // Jamais d'à-coup : la vitesse change peu d'une image à la suivante.
            assert!(steps.windows(2).all(|w| (w[1] - w[0]).abs() < 0.006));
        }
    }

    #[test]
    fn meme_mouvement_dans_les_deux_sens() {
        let (up, down) = (run(LINE, 60.0), run(-LINE, 60.0));
        assert_eq!(up.len(), down.len());
        assert!(up.iter().zip(&down).all(|(u, d)| (u + d).abs() < 1e-3));
    }

    #[test]
    fn meme_mouvement_quel_que_soit_l_ecran() {
        let (slow, fast) = (run(LINE, 60.0), run(LINE, 180.0));
        for (i, x) in slow.iter().enumerate().take(30) {
            assert!((x - fast[i * 3]).abs() < 0.01);
        }
    }

    #[test]
    fn but_change_en_route_sans_rupture() {
        // Une ligne de plus, puis un retour de trois lignes, en plein mouvement.
        let mut g = Glide::default();
        g.push(LINE, time(LINE, LINE));
        let mut shown = 0.0;
        let mut goal = LINE;
        let (mut last, mut speed) = (0.0, 0.0);
        for i in 0..400 {
            let delta = match i {
                40 => LINE,
                70 => -3.0 * LINE,
                _ => 0.0,
            };
            if delta != 0.0 {
                goal += delta;
                g.push(delta, time(g.gap() + delta, LINE));
            }
            g.advance(1.0 / 175.0);
            shown = goal - g.gap();
            let v: f32 = (shown - last) * 175.0;
            assert!((v - speed).abs() < 40.0, "à-coup à l'image {i} : {speed} puis {v}");
            (last, speed) = (shown, v);
        }
        assert_eq!(shown, goal);
        assert!(!g.moving());
    }

    #[test]
    fn duree_bornee() {
        assert_eq!(time(10.0, LINE), LINE_TIME);
        assert_eq!(time(LINE, LINE), time(-LINE, LINE));
        assert!(time(5.0 * LINE, LINE) > LINE_TIME);
        assert_eq!(time(1e6, LINE), MAX_TIME);
    }
}
