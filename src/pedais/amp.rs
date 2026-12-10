use super::{knob, padroes, seletor, Controle, Efeito, Info};
use crate::dsp::*;
use std::f32::consts::PI;

const PLEXI_CTRL: &[Controle] = &[
    knob("PRESENCE", 0.5),
    knob("BASS", 0.5),
    knob("MIDDLE", 0.5),
    knob("TREBLE", 0.5),
    knob("LOUDNESS", 0.5),
    seletor("INPUT", &["BRIGHT", "NORMAL"], 0),
];
static PLEXI: Info = Info {
    id: "marshall_plexi",
    marca: "Marshall",
    modelo: "Super Lead 1959",
    ano: 1965,
    tipo: "Amp",
    descricao: "O cabeçote Plexi de 100 W. Hendrix, Angus Young, Eddie Van Halen.",
    controles: PLEXI_CTRL,
};

fn triodo(x: f32, ganho: f32, vp: f32, joelho: f32) -> f32 {
    let off = 0.015 * vp;
    vp * ((x * ganho + off) / (vp * joelho)).tanh() - vp * (off / (vp * joelho)).tanh()
}

/// Marshall Super Lead 1959: V1 (ECC83) com canal bright (cap no pot de
/// volume), V2 em cascata, tone stack (graves/médios/agudos), inversor de
/// fase long-tail, power amp EL34 push-pull, transformador e presence.
pub struct MarshallPlexi {
    p: Vec<f32>,
    fs: f32,
    v1_hp: Biquad,
    bright: Biquad,
    bass: Biquad,
    mid: Biquad,
    treble: Biquad,
    pi_hp: Biquad,
    ot_lp: Biquad,
    ot_bump: Biquad,
    pres: Biquad,
    calc: [f32; 4],
}

impl MarshallPlexi {
    pub fn novo(fs: f32) -> Self {
        MarshallPlexi {
            p: padroes(PLEXI_CTRL),
            fs,
            v1_hp: Biquad::novo(rc_pa(1.0 / (2.0 * PI * 0.022e-6 * 1e6), fs)),
            bright: Biquad::novo(rc_pa(480.0, fs)),
            bass: Biquad::default(),
            mid: Biquad::default(),
            treble: Biquad::default(),
            pi_hp: Biquad::novo(rc_pa(1.0 / (2.0 * PI * 0.022e-6 * 470e3), fs)),
            ot_lp: Biquad::novo(rc_pb(7000.0, fs)),
            ot_bump: Biquad::novo(pico(80.0, 1.2, 3.5, fs)),
            pres: Biquad::default(),
            calc: [-1.0; 4],
        }
    }
}

impl Efeito for MarshallPlexi {
    fn info(&self) -> &'static Info {
        &PLEXI
    }
    super::params_impl!();

    fn preparar(&mut self) {
        let c = [self.p[0], self.p[1], self.p[2], self.p[3]];
        if c == self.calc {
            return;
        }
        let fs = self.fs;
        self.pres.coef(shelf_agudos(2000.0, c[0] * 8.0, fs));
        self.bass.coef(shelf_graves(120.0, (c[1] - 0.5) * 24.0, fs));
        self.mid.coef(pico(650.0, 0.7, (c[2] - 0.5) * 20.0 - 4.0, fs));
        self.treble.coef(shelf_agudos(2200.0, (c[3] - 0.5) * 32.0, fs));
        self.calc = c;
    }

    fn amostra(&mut self, x: f32) -> f32 {
        let vol = self.p[4];
        let mut s = triodo(self.v1_hp.proc(x), 60.0, 0.9, 0.6);
        if self.p[5] < 0.5 {
            s += self.bright.proc(s) * 0.35 * vol;
        }
        s = triodo(s * vol, 45.0, 1.0, 0.65);
        s = triodo(s, 0.95, 1.3, 1.0);
        s = self.treble.proc(self.mid.proc(self.bass.proc(s))) * 0.3;
        let s = self.pi_hp.proc(s);
        let push = triodo(s * 25.0 * 0.92, 1.0, 1.5, 0.9);
        let pull = triodo(-s * 25.0, 1.0, 1.5, 0.9);
        let s = (push - pull) * 0.5;
        let a = (s + 0.45).max(0.0);
        let b = (-(s - 0.45)).max(0.0);
        let mut s = (a / 0.8).tanh() * 0.8 - (b / 0.8).tanh() * 0.8;
        if s > 0.0 {
            s *= 1.0 - 0.04 * s;
        }
        let s = self.pres.proc(self.ot_bump.proc(self.ot_lp.proc(s)));
        (s * vol * 0.6).clamp(-1.0, 1.0)
    }
}
