//! The gold burst behind the win prompt for a record or a grand win.

use std::f32::consts::TAU;

use egui::{Painter, TextureHandle};

use super::scene::{self, smooth};
use super::{PaintEnv, Rng};

const GOLD: [[u8; 3]; 4] = [
    [255, 200, 80],
    [255, 226, 140],
    [255, 170, 50],
    [255, 245, 215],
];
/// Seconds one wave lasts, and between two waves.
const WAVE: f32 = 2.6;
const WAVE_GAP: f32 = 0.75;

struct Spark {
    at: f32,
    from: [f32; 2],
    dir: [f32; 2],
    speed: f32,
    size: f32,
    color: [u8; 3],
    twinkle: f32,
}

/// Sparks thrown from the middle of the board, worked out from the time alone.
pub struct GoldBurst {
    sparks: Vec<Spark>,
    waves: usize,
    glow: Option<TextureHandle>,
}

impl GoldBurst {
    /// `grand` throws three waves instead of one.
    pub fn new(seed: u32, grand: bool) -> GoldBurst {
        let mut rng = Rng::new(u64::from(seed) ^ 0x601d);
        let waves = if grand { 3 } else { 1 };
        let mut sparks = Vec::new();
        for w in 0..waves {
            let from = match w {
                0 => [0.5, 0.5],
                1 => [0.28, 0.42],
                _ => [0.72, 0.42],
            };
            for _ in 0..190 {
                let a = rng.range(0.0, TAU);
                sparks.push(Spark {
                    at: w as f32 * WAVE_GAP,
                    from,
                    dir: [a.cos(), a.sin()],
                    speed: rng.unit().sqrt() * 0.62 + 0.12,
                    size: rng.range(0.008, 0.022),
                    color: GOLD[rng.below(GOLD.len())],
                    twinkle: rng.range(0.0, TAU),
                });
            }
        }
        GoldBurst {
            sparks,
            waves,
            glow: None,
        }
    }

    pub fn length(&self) -> f32 {
        WAVE + (self.waves - 1) as f32 * WAVE_GAP
    }

    pub fn paint(&mut self, painter: &Painter, env: &PaintEnv<'_>, canvas: [f32; 2], age: f32) {
        let mut lights = scene::lights(&mut self.glow, env);
        let unit = canvas[0].min(canvas[1]);
        for w in 0..self.waves {
            let t = age - w as f32 * WAVE_GAP;
            if (0.0..0.5).contains(&t) {
                let s = &self.sparks[w * self.sparks.len() / self.waves];
                let k = 1.0 - t / 0.5;
                let c = [s.from[0] * canvas[0], s.from[1] * canvas[1]];
                lights.dot(c, unit * (0.7 + 1.2 * (1.0 - k)), GOLD[1], 0.8 * k * k);
            }
        }
        for s in &self.sparks {
            let t = age - s.at;
            if !(0.0..WAVE).contains(&t) {
                continue;
            }
            // thrown out, slowed by the air, falling
            let slow = (-2.4 * t).exp();
            let d = unit * s.speed * (1.0 - slow);
            let v = [
                s.dir[0] * s.speed * 2.4 * slow,
                s.dir[1] * s.speed * 2.4 * slow + 0.16 * t,
            ];
            let p = [
                s.from[0] * canvas[0] + s.dir[0] * d,
                s.from[1] * canvas[1] + s.dir[1] * d + 0.08 * t * t * unit,
            ];
            let l = v[0].hypot(v[1]).max(1e-4);
            let fade = 1.0 - smooth((t / WAVE - 0.35) / 0.65);
            let tw = 0.65 + 0.35 * (t * 16.0 + s.twinkle).sin();
            lights.streak(
                p,
                [v[0] / l, v[1] / l],
                unit * (s.size + l * 0.06),
                unit * s.size,
                s.color,
                fade * tw,
            );
        }
        lights.paint(painter);
    }
}
