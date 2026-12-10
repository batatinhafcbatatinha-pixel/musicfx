use super::{knob, padroes, Controle, Efeito, Info};
use crate::dsp::*;
use std::f32::consts::PI;

// ---------------------------------------------------------------------------
// Dunlop Cry Baby GCB-95
// ---------------------------------------------------------------------------

const WAH_CTRL: &[Controle] = &[knob("PEDAL", 0.5)];
static WAH: Info = Info {
    id: "dunlop_cry_baby",
    marca: "Dunlop",
    modelo: "Cry Baby GCB-95",
    ano: 1982,
    tipo: "Wah",
    descricao: "O wah padrão. Hendrix, Slash, Kirk Hammett.",
    controles: WAH_CTRL,
};

/// Cry Baby: passa-faixa ressonante (indutor 500 mH) de ~450 Hz a ~1,6 kHz,
/// pico de ~18 dB; Q dado por R7 33k || L1. SVF TPT para varrer sem zíper.
pub struct CryBaby {
    p: Vec<f32>,
    fs: f32,
    hp: Biquad,
    ic1: f32,
    ic2: f32,
    fc: f32,
}

impl CryBaby {
    pub fn novo(fs: f32) -> Self {
        CryBaby {
            p: padroes(WAH_CTRL),
            fs,
            hp: Biquad::novo(rc_pa(1.0 / (2.0 * PI * 68e3 * 0.01e-6), fs)),
            ic1: 0.0,
            ic2: 0.0,
            fc: 750.0,
        }
    }
}

impl Efeito for CryBaby {
    fn info(&self) -> &'static Info {
        &WAH
    }
    super::params_impl!();

    fn amostra(&mut self, x: f32) -> f32 {
        let alvo = 450.0 * (1600f32 / 450.0).powf(self.p[0].powf(1.2));
        self.fc += (alvo - self.fc) * 0.002;
        let q = (33e3 / (2.0 * PI * self.fc * 0.5) / 3.0).clamp(1.5, 8.0);
        let g = (PI * self.fc.min(0.45 * self.fs) / self.fs).tan();
        let k = 1.0 / q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let x = self.hp.proc(x);
        let v3 = x - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        k * v1 * 7.94
    }
}

// ---------------------------------------------------------------------------
// MXR Phase 90
// ---------------------------------------------------------------------------

const PH_CTRL: &[Controle] = &[knob("SPEED", 0.35)];
static PH: Info = Info {
    id: "mxr_phase90",
    marca: "MXR",
    modelo: "Phase 90",
    ano: 1974,
    tipo: "Phaser",
    descricao: "O phaser laranja de um knob só. Eddie Van Halen, Jimmy Page.",
    controles: PH_CTRL,
};

/// Phase 90 (script): quatro all-pass com JFET, LFO de ~0,1 a ~10 Hz,
/// seco + defasado em partes iguais -> dois notches que varrem o espectro.
pub struct Phase90 {
    p: Vec<f32>,
    fs: f32,
    fase: f32,
    z: [f32; 4],
}

impl Phase90 {
    pub fn novo(fs: f32) -> Self {
        Phase90 { p: padroes(PH_CTRL), fs, fase: 0.0, z: [0.0; 4] }
    }
}

impl Efeito for Phase90 {
    fn info(&self) -> &'static Info {
        &PH
    }
    super::params_impl!();

    fn amostra(&mut self, x: f32) -> f32 {
        let rate = 0.1 * 100f32.powf(self.p[0]);
        self.fase = (self.fase + rate / self.fs) % 1.0;
        let lfo = 1.0 - (2.0 * self.fase - 1.0).abs();
        let fc = 200.0 * 10f32.powf(lfo.powf(1.3));
        let t = (PI * fc / self.fs).tan();
        let a = (t - 1.0) / (t + 1.0);
        let mut y = x;
        for z in self.z.iter_mut() {
            let out = a * y + *z;
            *z = y - a * out;
            y = out;
        }
        0.5 * (x + y) * 1.4
    }
}

// ---------------------------------------------------------------------------
// BOSS CE-5
// ---------------------------------------------------------------------------

const CE5_CTRL: &[Controle] =
    &[knob("E.LEVEL", 0.55), knob("RATE", 0.35), knob("DEPTH", 0.45), knob("LOW", 0.5), knob("HIGH", 0.5)];
static CE5: Info = Info {
    id: "boss_ce5",
    marca: "BOSS",
    modelo: "CE-5",
    ano: 1991,
    tipo: "Chorus",
    descricao: "Chorus Ensemble com filtro de graves e agudos.",
    controles: CE5_CTRL,
};

/// CE-5: HP ~48 Hz -> anti-aliasing -> BBD (MN3207) com LFO triangular ->
/// reconstrução -> filtros LOW/HIGH -> E.LEVEL, somado ao seco.
pub struct Ce5 {
    p: Vec<f32>,
    fs: f32,
    linha: Linha,
    fase: f32,
    hp: Biquad,
    aa: Biquad,
    rec: Biquad,
    f_low: Biquad,
    f_high: Biquad,
    calc: (f32, f32),
}

impl Ce5 {
    pub fn novo(fs: f32) -> Self {
        Ce5 {
            p: padroes(CE5_CTRL),
            fs,
            linha: Linha::nova((fs * 0.05) as usize),
            fase: 0.0,
            hp: Biquad::novo(rc_pa(48.0, fs)),
            aa: Biquad::novo(butter_pb(6600.0, fs)),
            rec: Biquad::novo(butter_pb(6600.0, fs)),
            f_low: Biquad::default(),
            f_high: Biquad::default(),
            calc: (-1.0, -1.0),
        }
    }
}

impl Efeito for Ce5 {
    fn info(&self) -> &'static Info {
        &CE5
    }
    super::params_impl!();

    fn preparar(&mut self) {
        let c = (self.p[3], self.p[4]);
        if c != self.calc {
            self.f_low.coef(shelf_graves(200.0, (c.0 - 0.5) * 20.0, self.fs));
            self.f_high.coef(shelf_agudos(2500.0, (c.1 - 0.5) * 20.0, self.fs));
            self.calc = c;
        }
    }

    fn amostra(&mut self, x: f32) -> f32 {
        let e = self.aa.proc(self.hp.proc(x));
        self.linha.escrever(e);
        let freq = 0.1 * 60f32.powf(self.p[1]);
        self.fase = (self.fase + freq / self.fs) % 1.0;
        let tri = 4.0 * (self.fase - 0.5).abs() - 1.0;
        let atraso_ms = 7.0 + tri * 5.0 * self.p[2];
        let m = self.linha.ler(atraso_ms * self.fs / 1000.0);
        let m = self.f_high.proc(self.f_low.proc(self.rec.proc(m)));
        x + m * self.p[0]
    }
}
