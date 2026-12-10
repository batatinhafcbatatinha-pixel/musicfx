use super::{knob, padroes, seletor, Controle, Efeito, Info};
use crate::dsp::*;
use std::f32::consts::PI;

// ---------------------------------------------------------------------------
// BOSS DS-1
// ---------------------------------------------------------------------------

const DS1_CTRL: &[Controle] = &[knob("LEVEL", 0.7), knob("TONE", 0.5), knob("DIST", 0.5)];
static DS1: Info = Info {
    id: "boss_ds1",
    marca: "BOSS",
    modelo: "DS-1",
    ano: 1978,
    tipo: "Distortion",
    descricao: "A distorção laranja. Kurt Cobain, Joe Satriani, Steve Vai.",
    controles: DS1_CTRL,
};

/// DS-1 (ElectroSmash): buffer, booster a transistor (~35 dB), amp-op com
/// DIST na realimentação, 1N4148 ao terra via 2k2 + 10n, tone estilo Big Muff.
pub struct Ds1 {
    p: Vec<f32>,
    fs: f32,
    os: Sobreamostragem,
    hp_in: Biquad,
    hp_boost: Biquad,
    lp_boost: Biquad,
    hp_op: Biquad,
    opamp: Biquad,
    lp_clip: Biquad,
    t_lp: Biquad,
    t_hp: Biquad,
    calc: f32,
}

impl Ds1 {
    pub fn novo(fs: f32) -> Self {
        let fo = fs * OS as f32;
        Ds1 {
            p: padroes(DS1_CTRL),
            fs,
            os: Sobreamostragem::nova(),
            hp_in: Biquad::novo(rc_pa(7.2, fs)),
            hp_boost: Biquad::novo(rc_pa(33.0, fo)),
            lp_boost: Biquad::novo(rc_pb(1.0 / (2.0 * PI * 470e3 * 250e-12), fo)),
            hp_op: Biquad::novo(rc_pa(1.0 / (2.0 * PI * 100e3 * 68e-9), fo)),
            opamp: Biquad::default(),
            lp_clip: Biquad::novo(rc_pb(1.0 / (2.0 * PI * 2.2e3 * 10e-9), fo)),
            t_lp: Biquad::novo(rc_pb(1.0 / (2.0 * PI * 6.8e3 * 0.1e-6), fs)),
            t_hp: Biquad::novo(rc_pa(1.0 / (2.0 * PI * 6.8e3 * 0.022e-6), fs)),
            calc: -1.0,
        }
    }
}

impl Efeito for Ds1 {
    fn info(&self) -> &'static Info {
        &DS1
    }
    super::params_impl!();

    fn preparar(&mut self) {
        if self.calc == self.p[2] {
            return;
        }
        let rd = 100e3 * self.p[2] + 100.0;
        let t1 = rd * 100e-12;
        let t2 = 4.7e3 * 0.47e-6;
        self.opamp.coef(bilinear2(
            [t1 * t2, t1 + t2 + rd * 0.47e-6, 1.0],
            [t1 * t2, t1 + t2, 1.0],
            self.fs * OS as f32,
            None,
        ));
        self.calc = self.p[2];
    }

    fn amostra(&mut self, x: f32) -> f32 {
        let x = self.hp_in.proc(x);
        let (hb, lb, ho, op, lc) =
            (&mut self.hp_boost, &mut self.lp_boost, &mut self.hp_op, &mut self.opamp, &mut self.lp_clip);
        let s = self.os.processar(x, |s| {
            let s = trilho(lb.proc(hb.proc(s)) * 56.0, 4.0);
            let s = trilho(op.proc(ho.proc(s)), 4.0);
            lc.proc(clipper_diodos(s, 2.2e3, D_1N4148))
        });
        let t = self.p[1];
        let s = (1.0 - t) * self.t_lp.proc(s) + t * self.t_hp.proc(s);
        s * 0.25 * 8.0 * self.p[0] * self.p[0]
    }
}

// ---------------------------------------------------------------------------
// BOSS BD-2
// ---------------------------------------------------------------------------

const BD2_CTRL: &[Controle] = &[knob("LEVEL", 0.55), knob("TONE", 0.5), knob("GAIN", 0.4)];
static BD2: Info = Info {
    id: "boss_bd2",
    marca: "BOSS",
    modelo: "BD-2",
    ano: 1995,
    tipo: "Overdrive",
    descricao: "Overdrive azul que reage à palhetada como um amp valvulado. Brad Paisley.",
    controles: BD2_CTRL,
};

/// BD-2: dois estágios com amp-ops discretos e clipping por diodos depois de
/// cada um; GAIN duplo; passa-altas entre estágios; TONE = shelf ativo.
pub struct Bd2 {
    p: Vec<f32>,
    fs: f32,
    os: Sobreamostragem,
    hp_in: Biquad,
    hp1: Biquad,
    hp2: Biquad,
    lp1: Biquad,
    lp2: Biquad,
    corpo: Biquad,
    tone: Biquad,
    calc: f32,
}

impl Bd2 {
    pub fn novo(fs: f32) -> Self {
        let fo = fs * OS as f32;
        Bd2 {
            p: padroes(BD2_CTRL),
            fs,
            os: Sobreamostragem::nova(),
            hp_in: Biquad::novo(rc_pa(20.0, fs)),
            hp1: Biquad::novo(rc_pa(120.0, fo)),
            hp2: Biquad::novo(rc_pa(200.0, fo)),
            lp1: Biquad::novo(rc_pb(8000.0, fo)),
            lp2: Biquad::novo(rc_pb(5000.0, fo)),
            corpo: Biquad::novo(shelf_graves(250.0, 4.0, fs)),
            tone: Biquad::default(),
            calc: -1.0,
        }
    }
}

impl Efeito for Bd2 {
    fn info(&self) -> &'static Info {
        &BD2
    }
    super::params_impl!();

    fn preparar(&mut self) {
        if self.calc != self.p[1] {
            self.tone.coef(shelf_agudos(1800.0, -14.0 + 26.0 * self.p[1], self.fs));
            self.calc = self.p[1];
        }
    }

    fn amostra(&mut self, x: f32) -> f32 {
        let gain = self.p[2];
        let g = 1.0 + 60.0 * gain * gain;
        let x = self.hp_in.proc(x);
        let (hp1, lp1, hp2, lp2) = (&mut self.hp1, &mut self.lp1, &mut self.hp2, &mut self.lp2);
        let s = self.os.processar(x, |s| {
            let s = lp1.proc(hp1.proc(s) * g);
            let s = if s > 0.0 { 0.7 * (s / 0.7).tanh() } else { 0.9 * (s / 0.9).tanh() };
            let s = lp2.proc(hp2.proc(s) * (1.0 + 8.0 * gain));
            trilho(s.tanh(), 3.5)
        });
        self.tone.proc(self.corpo.proc(s)) * 1.4 * self.p[0] * self.p[0]
    }
}

// ---------------------------------------------------------------------------
// BOSS NS-2
// ---------------------------------------------------------------------------

const NS2_CTRL: &[Controle] =
    &[knob("THRES", 0.35), knob("DECAY", 0.4), seletor("MODE", &["REDUCTION", "MUTE"], 0)];
static NS2: Info = Info {
    id: "boss_ns2",
    marca: "BOSS",
    modelo: "NS-2",
    ano: 1987,
    tipo: "Noise Suppressor",
    descricao: "Supressor de ruído usado em quase todo pedalboard de high gain.",
    controles: NS2_CTRL,
};

/// NS-2: detector de envelope que controla um VCA. Abaixo do THRESHOLD o VCA
/// fecha com o tempo de DECAY (expansor 1:4, não um gate seco). MUTE silencia.
pub struct Ns2 {
    p: Vec<f32>,
    fs: f32,
    env: f32,
    ganho_db: f32,
    aberto: bool,
    hold: u32,
}

impl Ns2 {
    pub fn novo(fs: f32) -> Self {
        Ns2 { p: padroes(NS2_CTRL), fs, env: 0.0, ganho_db: -80.0, aberto: false, hold: 0 }
    }
}

impl Efeito for Ns2 {
    fn info(&self) -> &'static Info {
        &NS2
    }
    super::params_impl!();

    fn amostra(&mut self, x: f32) -> f32 {
        if self.p[2] >= 0.5 {
            return 0.0;
        }
        let fs = self.fs;
        let limiar_db = -80.0 + self.p[0] * 60.0;
        let abre = 10f32.powf((limiar_db + 1.5) / 20.0);
        let fecha = 10f32.powf((limiar_db - 1.5) / 20.0);
        let release_ms = 10.0 * 100f32.powf(self.p[1]);
        let v = x.abs();
        let c = if v > self.env { coef_tempo(1.0, fs) } else { coef_tempo(10.0, fs) };
        self.env += c * (v - self.env);
        if self.env > abre {
            self.aberto = true;
            self.hold = (fs * 0.02) as u32;
        } else if self.env < fecha {
            if self.hold > 0 {
                self.hold -= 1;
            } else {
                self.aberto = false;
            }
        }
        let alvo = if self.aberto {
            0.0
        } else if self.env > 1e-9 {
            ((20.0 * self.env.log10() - limiar_db) * 3.0).clamp(-80.0, 0.0)
        } else {
            -80.0
        };
        if alvo > self.ganho_db {
            self.ganho_db = alvo.min(self.ganho_db + 60.0 / (fs * 0.002));
        } else {
            self.ganho_db = alvo.max(self.ganho_db - 60.0 / (fs * release_ms / 1000.0));
        }
        x * 10f32.powf(self.ganho_db / 20.0)
    }
}

// ---------------------------------------------------------------------------
// BOSS TR-2
// ---------------------------------------------------------------------------

const TR2_CTRL: &[Controle] = &[knob("RATE", 0.4), knob("WAVE", 0.3), knob("DEPTH", 0.6)];
static TR2: Info = Info {
    id: "boss_tr2",
    marca: "BOSS",
    modelo: "TR-2",
    ano: 1997,
    tipo: "Tremolo",
    descricao: "Tremolo com controle de forma de onda, do vintage ao picotado.",
    controles: TR2_CTRL,
};

/// TR-2: LFO controlando um VCA; WAVE vai de triângulo a quase quadrada.
pub struct Tr2 {
    p: Vec<f32>,
    fs: f32,
    fase: f32,
}

impl Tr2 {
    pub fn novo(fs: f32) -> Self {
        Tr2 { p: padroes(TR2_CTRL), fs, fase: 0.0 }
    }
}

impl Efeito for Tr2 {
    fn info(&self) -> &'static Info {
        &TR2
    }
    super::params_impl!();

    fn amostra(&mut self, x: f32) -> f32 {
        let freq = 12f32.powf(self.p[0]);
        self.fase = (self.fase + freq / self.fs) % 1.0;
        let tri = 1.0 - (2.0 * self.fase - 1.0).abs() * 2.0;
        let k = 1.0 + 30.0 * self.p[1] * self.p[1];
        let onda = (tri * k).tanh() / k.tanh();
        let d = self.p[2];
        x * (1.0 - d * 0.5 * (1.0 + onda)) * (1.0 + 0.5 * d)
    }
}
