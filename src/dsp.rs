//! Blocos de DSP compartilhados pelos pedais.
//!
//! Convenção de nível: 1.0 digital ~= 1 V de pico no circuito, para usar
//! direto os valores dos esquemas (joelho dos diodos, trilhos etc.).

use std::f32::consts::PI;

pub const VT: f32 = 0.02585;

#[derive(Clone, Copy)]
pub struct Diodo {
    pub is: f32,
    pub n: f32,
}

pub const D_1N4148: Diodo = Diodo { is: 2.52e-9, n: 1.752 };
pub const D_1N914: Diodo = D_1N4148;
pub const D_1N34A: Diodo = Diodo { is: 2.0e-7, n: 1.3 };

/// Biquad em forma direta II transposta (também serve para 1ª ordem).
#[derive(Clone, Copy, Default)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    pub fn novo(c: [f32; 5]) -> Self {
        let mut b = Biquad::default();
        b.coef(c);
        b
    }

    /// Troca os coeficientes mantendo o estado (sem clique ao girar knob).
    pub fn coef(&mut self, c: [f32; 5]) {
        self.b0 = c[0];
        self.b1 = c[1];
        self.b2 = c[2];
        self.a1 = c[3];
        self.a2 = c[4];
    }

    #[inline]
    pub fn proc(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// Bilinear de H(s) = (b0 s² + b1 s + b2) / (a0 s² + a1 s + a2), com
/// pre-warping opcional na frequência `fw`.
pub fn bilinear2(b: [f32; 3], a: [f32; 3], fs: f32, fw: Option<f32>) -> [f32; 5] {
    let k = match fw {
        Some(f) if f > 0.0 => {
            let w = 2.0 * PI * f;
            w / (w / (2.0 * fs)).tan()
        }
        _ => 2.0 * fs,
    };
    let k2 = k * k;
    let n0 = b[0] * k2 + b[1] * k + b[2];
    let n1 = 2.0 * (b[2] - b[0] * k2);
    let n2 = b[0] * k2 - b[1] * k + b[2];
    let d0 = a[0] * k2 + a[1] * k + a[2];
    let d1 = 2.0 * (a[2] - a[0] * k2);
    let d2 = a[0] * k2 - a[1] * k + a[2];
    [n0 / d0, n1 / d0, n2 / d0, d1 / d0, d2 / d0]
}

pub fn rc_pb(fc: f32, fs: f32) -> [f32; 5] {
    let tau = 1.0 / (2.0 * PI * fc);
    bilinear2([0.0, 0.0, 1.0], [0.0, tau, 1.0], fs, Some(fc.min(fs * 0.45)))
}

pub fn rc_pa(fc: f32, fs: f32) -> [f32; 5] {
    let tau = 1.0 / (2.0 * PI * fc);
    bilinear2([0.0, tau, 0.0], [0.0, tau, 1.0], fs, Some(fc.min(fs * 0.45)))
}

fn rbj_shelf(fc: f32, db: f32, fs: f32, agudos: bool) -> [f32; 5] {
    let a = 10f32.powf(db / 40.0);
    let w0 = 2.0 * PI * fc / fs;
    let (c, s) = (w0.cos(), w0.sin());
    let alpha = s / 2.0 * 2f32.sqrt();
    let sa = 2.0 * a.sqrt() * alpha;
    let (b0, b1, b2, a0, a1, a2) = if agudos {
        (
            a * ((a + 1.0) + (a - 1.0) * c + sa),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * c),
            a * ((a + 1.0) + (a - 1.0) * c - sa),
            (a + 1.0) - (a - 1.0) * c + sa,
            2.0 * ((a - 1.0) - (a + 1.0) * c),
            (a + 1.0) - (a - 1.0) * c - sa,
        )
    } else {
        (
            a * ((a + 1.0) - (a - 1.0) * c + sa),
            2.0 * a * ((a - 1.0) - (a + 1.0) * c),
            a * ((a + 1.0) - (a - 1.0) * c - sa),
            (a + 1.0) + (a - 1.0) * c + sa,
            -2.0 * ((a - 1.0) + (a + 1.0) * c),
            (a + 1.0) + (a - 1.0) * c - sa,
        )
    };
    [b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0]
}

pub fn shelf_agudos(fc: f32, db: f32, fs: f32) -> [f32; 5] {
    rbj_shelf(fc, db, fs, true)
}

pub fn shelf_graves(fc: f32, db: f32, fs: f32) -> [f32; 5] {
    rbj_shelf(fc, db, fs, false)
}

pub fn pico(fc: f32, q: f32, db: f32, fs: f32) -> [f32; 5] {
    let a = 10f32.powf(db / 40.0);
    let w0 = 2.0 * PI * fc / fs;
    let alpha = w0.sin() / (2.0 * q);
    let c = w0.cos();
    let a0 = 1.0 + alpha / a;
    [
        (1.0 + alpha * a) / a0,
        -2.0 * c / a0,
        (1.0 - alpha * a) / a0,
        -2.0 * c / a0,
        (1.0 - alpha / a) / a0,
    ]
}

pub fn butter_pb(fc: f32, fs: f32) -> [f32; 5] {
    let w0 = 2.0 * PI * fc / fs;
    let alpha = w0.sin() / (2.0 * std::f32::consts::FRAC_1_SQRT_2);
    let c = w0.cos();
    let a0 = 1.0 + alpha;
    [
        (1.0 - c) / 2.0 / a0,
        (1.0 - c) / a0,
        (1.0 - c) / 2.0 / a0,
        -2.0 * c / a0,
        (1.0 - alpha) / a0,
    ]
}

/// Sobreamostragem 4x com FIR (sinc janelado), para o clipping não gerar
/// aliasing audível.
pub struct Sobreamostragem {
    h: Vec<f32>,
    hist_up: Vec<f32>,
    pos_up: usize,
    hist_down: Vec<f32>,
    pos_down: usize,
}

pub const OS: usize = 4;

impl Sobreamostragem {
    pub fn nova() -> Self {
        let taps = 48;
        let fc = 0.9 / OS as f32 / 2.0;
        let m = (taps - 1) as f32;
        let mut h: Vec<f32> = (0..taps)
            .map(|i| {
                let n = i as f32 - m / 2.0;
                let sinc = if n == 0.0 { 2.0 * fc } else { (2.0 * PI * fc * n).sin() / (PI * n) };
                let janela = 0.54 - 0.46 * (2.0 * PI * i as f32 / m).cos();
                sinc * janela
            })
            .collect();
        let soma: f32 = h.iter().sum();
        h.iter_mut().for_each(|v| *v /= soma);
        Sobreamostragem { hist_up: vec![0.0; taps], pos_up: 0, hist_down: vec![0.0; taps], pos_down: 0, h }
    }

    fn fir(h: &[f32], hist: &[f32], pos: usize) -> f32 {
        let n = h.len();
        let mut acc = 0.0;
        for (k, c) in h.iter().enumerate() {
            acc += c * hist[(pos + n - k) % n];
        }
        acc
    }

    /// Processa uma amostra: sobe para 4x, aplica `f` em cada sub-amostra e
    /// desce de volta.
    #[inline]
    pub fn processar(&mut self, x: f32, mut f: impl FnMut(f32) -> f32) -> f32 {
        let n = self.h.len();
        let mut saida = 0.0;
        for j in 0..OS {
            self.pos_up = (self.pos_up + 1) % n;
            self.hist_up[self.pos_up] = if j == 0 { x * OS as f32 } else { 0.0 };
            let u = Self::fir(&self.h, &self.hist_up, self.pos_up);
            let y = f(u);
            self.pos_down = (self.pos_down + 1) % n;
            self.hist_down[self.pos_down] = y;
            if j == OS - 1 {
                saida = Self::fir(&self.h, &self.hist_down, self.pos_down);
            }
        }
        saida
    }
}

/// Par de diodos anti-paralelos ao terra via resistor série R (Shockley,
/// resolvido por Newton a partir de um limite superior da raiz).
#[inline]
pub fn clipper_diodos(x: f32, r: f32, d: Diodo) -> f32 {
    let ax = x.abs() as f64;
    let nvt = (d.n * VT) as f64;
    let k = r as f64 * d.is as f64;
    let mut y = ax.min(nvt * (ax / k).ln_1p());
    for _ in 0..5 {
        let e = (y / nvt).min(80.0).exp();
        let f = y + k * (e - 1.0) - ax;
        let df = 1.0 + k / nvt * e;
        y = (y - f / df).max(0.0);
    }
    (y as f32).copysign(x)
}

#[inline]
pub fn trilho(x: f32, v: f32) -> f32 {
    v * (x / v).tanh()
}

pub fn coef_tempo(ms: f32, fs: f32) -> f32 {
    1.0 - (-1.0 / (fs * ms / 1000.0).max(1e-9)).exp()
}

/// Linha de atraso circular com leitura fracionária.
pub struct Linha {
    buf: Vec<f32>,
    idx: usize,
}

impl Linha {
    pub fn nova(tam: usize) -> Self {
        Linha { buf: vec![0.0; tam.max(4)], idx: 0 }
    }

    #[inline]
    pub fn escrever(&mut self, x: f32) {
        self.idx = (self.idx + 1) % self.buf.len();
        self.buf[self.idx] = x;
    }

    /// Lê `atraso` amostras atrás da última escrita.
    #[inline]
    pub fn ler(&self, atraso: f32) -> f32 {
        let n = self.buf.len();
        let atraso = atraso.clamp(0.0, (n - 2) as f32);
        let pos = self.idx as f32 + n as f32 - atraso;
        let i0 = pos.floor();
        let frac = pos - i0;
        let i0 = i0 as usize % n;
        let i1 = (i0 + 1) % n;
        self.buf[i0] * (1.0 - frac) + self.buf[i1] * frac
    }

    #[inline]
    pub fn ler_int(&self, atraso: usize) -> f32 {
        let n = self.buf.len();
        self.buf[(self.idx + n - atraso.min(n - 1)) % n]
    }
}
