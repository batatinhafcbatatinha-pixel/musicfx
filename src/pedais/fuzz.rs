use super::{knob, padroes, Controle, Efeito, Info};
use crate::dsp::*;
use std::f32::consts::PI;

// ---------------------------------------------------------------------------
// Dallas Arbiter Fuzz Face
// ---------------------------------------------------------------------------

const FF_CTRL: &[Controle] = &[knob("VOLUME", 0.5), knob("FUZZ", 0.7)];
static FF: Info = Info {
    id: "dallas_fuzz_face",
    marca: "Dallas Arbiter",
    modelo: "Fuzz Face",
    ano: 1966,
    tipo: "Fuzz",
    descricao: "O fuzz redondo de germânio. Jimi Hendrix, Eric Johnson.",
    controles: FF_CTRL,
};

/// Fuzz Face: dois transistores de germânio com realimentação; clipping
/// assimétrico (Q2 satura de um lado e corta do outro); LP ~6 kHz (Miller).
pub struct FuzzFace {
    p: Vec<f32>,
    os: Sobreamostragem,
    hp_in: Biquad,
    lp: Biquad,
    hp_out: Biquad,
}

impl FuzzFace {
    pub fn novo(fs: f32) -> Self {
        FuzzFace {
            p: padroes(FF_CTRL),
            os: Sobreamostragem::nova(),
            hp_in: Biquad::novo(rc_pa(1.0 / (2.0 * PI * 10e3 * 2.2e-6), fs)),
            lp: Biquad::novo(rc_pb(6000.0, fs * OS as f32)),
            hp_out: Biquad::novo(rc_pa(1.0 / (2.0 * PI * 500e3 * 10e-9), fs)),
        }
    }
}

impl Efeito for FuzzFace {
    fn info(&self) -> &'static Info {
        &FF
    }
    super::params_impl!();

    fn amostra(&mut self, x: f32) -> f32 {
        let x = self.hp_in.proc(x);
        let g = 4.0 + 900.0 * self.p[1] * self.p[1];
        let lp = &mut self.lp;
        let s = self.os.processar(x, |s| {
            let s = s * g;
            let y = if s > 0.0 { 2.2 * (s / 2.2).tanh() } else { 4.0 * (s / 4.0).tanh() };
            lp.proc(y)
        });
        self.hp_out.proc(s) * 0.4 * self.p[0] * self.p[0]
    }
}

// ---------------------------------------------------------------------------
// Electro-Harmonix Big Muff Pi
// ---------------------------------------------------------------------------

const MUFF_CTRL: &[Controle] = &[knob("VOLUME", 0.5), knob("TONE", 0.5), knob("SUSTAIN", 0.6)];
static MUFF: Info = Info {
    id: "ehx_big_muff",
    marca: "Electro-Harmonix",
    modelo: "Big Muff Pi",
    ano: 1969,
    tipo: "Fuzz",
    descricao: "Fuzz de sustain infinito. David Gilmour, Billy Corgan, Jack White.",
    controles: MUFF_CTRL,
};

/// Big Muff: booster + dois estágios de clipping com 1N914 na realimentação
/// + tone stack passivo (LP ~408 Hz / HP ~1,8 kHz -> scoop) + recuperação.
pub struct BigMuff {
    p: Vec<f32>,
    os: Sobreamostragem,
    hp_in: Biquad,
    hp1: Biquad,
    hp2: Biquad,
    lp1: Biquad,
    lp2: Biquad,
    t_lp: Biquad,
    t_hp: Biquad,
}

impl BigMuff {
    pub fn novo(fs: f32) -> Self {
        let fo = fs * OS as f32;
        BigMuff {
            p: padroes(MUFF_CTRL),
            os: Sobreamostragem::nova(),
            hp_in: Biquad::novo(rc_pa(30.0, fs)),
            hp1: Biquad::novo(rc_pa(80.0, fo)),
            hp2: Biquad::novo(rc_pa(80.0, fo)),
            lp1: Biquad::novo(rc_pb(4500.0, fo)),
            lp2: Biquad::novo(rc_pb(4500.0, fo)),
            t_lp: Biquad::novo(rc_pb(408.0, fs)),
            t_hp: Biquad::novo(rc_pa(1800.0, fs)),
        }
    }
}

impl Efeito for BigMuff {
    fn info(&self) -> &'static Info {
        &MUFF
    }
    super::params_impl!();

    fn amostra(&mut self, x: f32) -> f32 {
        let x = self.hp_in.proc(x) * 18.0 * (0.05 + 0.95 * self.p[2].powf(1.5));
        let (hp1, lp1, hp2, lp2) = (&mut self.hp1, &mut self.lp1, &mut self.hp2, &mut self.lp2);
        let s = self.os.processar(x, |s| {
            let s = lp1.proc(trilho(clipper_diodos(hp1.proc(s) * 30.0, 10e3, D_1N914) * 1.4, 4.0));
            lp2.proc(trilho(clipper_diodos(hp2.proc(s) * 30.0, 10e3, D_1N914) * 1.4, 4.0))
        });
        let t = self.p[1];
        let s = (1.0 - t) * self.t_lp.proc(s) + t * self.t_hp.proc(s) * 1.6;
        s * 3.5 * self.p[0] * self.p[0]
    }
}

// ---------------------------------------------------------------------------
// ProCo RAT
// ---------------------------------------------------------------------------

const RAT_CTRL: &[Controle] = &[knob("DISTORTION", 0.5), knob("FILTER", 0.4), knob("VOLUME", 0.5)];
static RAT: Info = Info {
    id: "proco_rat",
    marca: "ProCo",
    modelo: "RAT",
    ano: 1978,
    tipo: "Distortion",
    descricao: "A distorção preta com o FILTER invertido. Jeff Beck, Thom Yorke, Kurt Cobain.",
    controles: RAT_CTRL,
};

/// RAT (LM308): ganho até ~67 dB limitado pelo produto ganho-banda do LM308;
/// 1N914 ao terra (clipping duro); FILTER = LP de ~32 kHz a ~475 Hz.
pub struct Rat {
    p: Vec<f32>,
    fs: f32,
    os: Sobreamostragem,
    hp_in: Biquad,
    opamp: Biquad,
    gbw: Biquad,
    filtro: Biquad,
    calc: (f32, f32),
}

impl Rat {
    pub fn novo(fs: f32) -> Self {
        Rat {
            p: padroes(RAT_CTRL),
            fs,
            os: Sobreamostragem::nova(),
            hp_in: Biquad::novo(rc_pa(1.0 / (2.0 * PI * 1e6 * 22e-9), fs)),
            opamp: Biquad::default(),
            gbw: Biquad::default(),
            filtro: Biquad::default(),
            calc: (-1.0, -1.0),
        }
    }
}

impl Efeito for Rat {
    fn info(&self) -> &'static Info {
        &RAT
    }
    super::params_impl!();

    fn preparar(&mut self) {
        let (d, f) = (self.p[0], self.p[1]);
        if self.calc == (d, f) {
            return;
        }
        let fo = self.fs * OS as f32;
        let rd = 100e3 * d * d + 50.0;
        let (t1, t2, c1, c2) = (560.0 * 4.7e-6, 47.0 * 2.2e-6, 4.7e-6, 2.2e-6);
        // Av(s) = 1 + rd s C1/(1+s t1) + rd s C2/(1+s t2)
        let num = [t1 * t2 + rd * c1 * t2 + rd * c2 * t1, t1 + t2 + rd * c1 + rd * c2, 1.0];
        let den = [t1 * t2, t1 + t2, 1.0];
        self.opamp.coef(bilinear2(num, den, fo, None));
        let av = 1.0 + rd / (560.0 * 47.0 / 607.0);
        self.gbw.coef(rc_pb((700e3 / av).min(0.4 * fo), fo));
        let r = 1.5e3 + 100e3 * f;
        self.filtro.coef(rc_pb(1.0 / (2.0 * PI * r * 3.3e-9), self.fs));
        self.calc = (d, f);
    }

    fn amostra(&mut self, x: f32) -> f32 {
        let x = self.hp_in.proc(x);
        let (op, gbw) = (&mut self.opamp, &mut self.gbw);
        let s = self.os.processar(x, |s| clipper_diodos(trilho(gbw.proc(op.proc(s)), 4.0), 1e3, D_1N914));
        self.filtro.proc(s) * 3.0 * self.p[2] * self.p[2]
    }
}
