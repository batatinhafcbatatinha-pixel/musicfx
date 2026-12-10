use super::{knob, padroes, Controle, Efeito, Info};
use crate::dsp::*;
use std::f32::consts::PI;

// ---------------------------------------------------------------------------
// Klon Centaur
// ---------------------------------------------------------------------------

const KLON_CTRL: &[Controle] = &[knob("GAIN", 0.5), knob("TREBLE", 0.5), knob("OUTPUT", 0.7)];
static KLON: Info = Info {
    id: "klon_centaur",
    marca: "Klon",
    modelo: "Centaur",
    ano: 1994,
    tipo: "Overdrive",
    descricao: "O overdrive transparente mais cobiçado do mundo. Bill Finnegan, Boston.",
    controles: KLON_CTRL,
};

/// Klon Centaur (análise da ElectroSmash): buffer TL072 sempre ativo
/// (bypass bufferizado); ganho com corcova em ~1 kHz até ~40 dB; diodos de
/// germânio 1N34A ao terra; dois feed-forwards de sinal limpo (graves e banda
/// larga, este atenuado pelo GAIN); somador em 18 V; treble ativo em ~408 Hz.
pub struct Klon {
    p: Vec<f32>,
    fs: f32,
    os: Sobreamostragem,
    buffer: Biquad,
    ganho: Biquad,
    ff1: Biquad,
    soma: Biquad,
    tone: Biquad,
    calc: (f32, f32),
}

impl Klon {
    pub fn novo(fs: f32) -> Self {
        Klon {
            p: padroes(KLON_CTRL),
            fs,
            os: Sobreamostragem::nova(),
            buffer: Biquad::novo(rc_pa(1.0 / (2.0 * PI * 0.1e-6 * 1e6), fs)),
            ganho: Biquad::default(),
            ff1: Biquad::novo(rc_pb(106.0, fs)),
            soma: Biquad::novo(rc_pb(1.0 / (2.0 * PI * 392e3 * 820e-12), fs)),
            tone: Biquad::default(),
            calc: (-1.0, -1.0),
        }
    }
}

impl Efeito for Klon {
    fn info(&self) -> &'static Info {
        &KLON
    }
    super::params_impl!();

    fn preparar(&mut self) {
        let (g, t) = (self.p[0], self.p[1]);
        if self.calc == (g, t) {
            return;
        }
        let k = 1.0 + 98.0 * g * g;
        let w0 = 2.0 * PI * 950.0;
        let q = 0.5;
        self.ganho.coef(bilinear2(
            [1.0, w0 / q * (1.0 + k), w0 * w0],
            [1.0, w0 / q, w0 * w0],
            self.fs * OS as f32,
            Some(950.0),
        ));
        let db = if t <= 0.5 { -8.0 + 16.0 * t } else { (t - 0.5) * 36.48 };
        self.tone.coef(shelf_agudos(408.0, db, self.fs));
        self.calc = (g, t);
    }

    fn bypass(&mut self, x: f32) -> f32 {
        self.buffer.proc(x)
    }

    fn amostra(&mut self, x: f32) -> f32 {
        let x = self.buffer.proc(x);
        let ganho = &mut self.ganho;
        let dist = self.os.processar(x, |s| clipper_diodos(trilho(ganho.proc(s), 4.0), 1e3, D_1N34A));
        let ff1 = self.ff1.proc(x) * 0.4;
        let ff2 = x * (1.0 - self.p[0]) * 0.55;
        let mix = self.soma.proc(dist + ff1 + ff2) * (392e3 / 47e3);
        let s = self.tone.proc(trilho(-mix, 13.0));
        s * 0.37 * self.p[2] * self.p[2]
    }
}

// ---------------------------------------------------------------------------
// Ibanez TS808
// ---------------------------------------------------------------------------

const TS_CTRL: &[Controle] = &[knob("DRIVE", 0.5), knob("TONE", 0.5), knob("LEVEL", 0.6)];
static TS: Info = Info {
    id: "ibanez_ts808",
    marca: "Ibanez",
    modelo: "TS808 Tube Screamer",
    ano: 1979,
    tipo: "Overdrive",
    descricao: "O overdrive verde de médios gordos. Stevie Ray Vaughan, John Mayer.",
    controles: TS_CTRL,
};

/// TS808 (JRC4558): diodos 1N914 na realimentação do amp-op (clipping suave);
/// só o que passa no ramo 4k7 + 47n (~720 Hz) é amplificado -> "mid hump";
/// Av = 1 + (51k + DRIVE 500k)/4k7; tone passa-baixa ~723 Hz + shelf ativo.
pub struct Ts808 {
    p: Vec<f32>,
    fs: f32,
    os: Sobreamostragem,
    hp_in: Biquad,
    hp_ramo: Biquad,
    lp_fb: Biquad,
    lp_tone: Biquad,
    shelf: Biquad,
    g: f32,
    calc: (f32, f32),
}

impl Ts808 {
    pub fn novo(fs: f32) -> Self {
        Ts808 {
            p: padroes(TS_CTRL),
            fs,
            os: Sobreamostragem::nova(),
            hp_in: Biquad::novo(rc_pa(16.0, fs)),
            hp_ramo: Biquad::novo(rc_pa(1.0 / (2.0 * PI * 4.7e3 * 0.047e-6), fs * OS as f32)),
            lp_fb: Biquad::default(),
            lp_tone: Biquad::novo(rc_pb(723.0, fs)),
            shelf: Biquad::default(),
            g: 1.0,
            calc: (-1.0, -1.0),
        }
    }
}

impl Efeito for Ts808 {
    fn info(&self) -> &'static Info {
        &TS
    }
    super::params_impl!();

    fn preparar(&mut self) {
        let (d, t) = (self.p[0], self.p[1]);
        if self.calc == (d, t) {
            return;
        }
        let rf = 51e3 + 500e3 * d * d;
        self.g = rf / 4.7e3;
        self.lp_fb.coef(rc_pb(1.0 / (2.0 * PI * rf * 51e-12), self.fs * OS as f32));
        self.shelf.coef(shelf_agudos(1500.0, -12.0 + 22.0 * t, self.fs));
        self.calc = (d, t);
    }

    fn amostra(&mut self, x: f32) -> f32 {
        let x = self.hp_in.proc(x);
        let (hp, lp, g) = (&mut self.hp_ramo, &mut self.lp_fb, self.g);
        let s = self.os.processar(x, |s| {
            let ramo = lp.proc(hp.proc(s) * g);
            let ramo = 0.55 * (ramo / 0.55 * 1.6).asinh() / 1.6;
            trilho(s + ramo, 4.0)
        });
        let s = self.shelf.proc(self.lp_tone.proc(s) * 0.5 + s * 0.5);
        s * 1.8 * self.p[2] * self.p[2]
    }
}

// ---------------------------------------------------------------------------
// MXR Dyna Comp
// ---------------------------------------------------------------------------

const DYNA_CTRL: &[Controle] = &[knob("OUTPUT", 0.5), knob("SENSITIVITY", 0.5)];
static DYNA: Info = Info {
    id: "mxr_dyna_comp",
    marca: "MXR",
    modelo: "Dyna Comp",
    ano: 1972,
    tipo: "Compressor",
    descricao: "O compressor vermelho do country e do funk. Mark Knopfler, Nile Rodgers.",
    controles: DYNA_CTRL,
};

/// Dyna Comp (OTA CA3080): retificador + capacitor controlam o ganho do OTA,
/// ataque ~5 ms, release ~300 ms. SENSITIVITY = ganho antes do OTA.
pub struct DynaComp {
    p: Vec<f32>,
    env: f32,
    ca: f32,
    cr: f32,
}

impl DynaComp {
    pub fn novo(fs: f32) -> Self {
        DynaComp { p: padroes(DYNA_CTRL), env: 0.0, ca: coef_tempo(5.0, fs), cr: coef_tempo(300.0, fs) }
    }
}

impl Efeito for DynaComp {
    fn info(&self) -> &'static Info {
        &DYNA
    }
    super::params_impl!();

    fn amostra(&mut self, x: f32) -> f32 {
        let s = x * (1.0 + 30.0 * self.p[1] * self.p[1]);
        let v = s.abs();
        self.env += if v > self.env { self.ca } else { self.cr } * (v - self.env);
        let limiar = 0.08;
        let g = if self.env > limiar { (limiar / self.env).powf(0.85) } else { 1.0 };
        trilho(s * g, 1.2) * 3.0 * self.p[0] * self.p[0]
    }
}
