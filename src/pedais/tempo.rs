use super::{knob, padroes, seletor, Controle, Efeito, Info};
use crate::dsp::*;

// ---------------------------------------------------------------------------
// BOSS DD-3
// ---------------------------------------------------------------------------

const DD3_MODOS: &[&str] = &["50ms", "200ms", "800ms", "HOLD"];
const DD3_CTRL: &[Controle] =
    &[knob("E.LEVEL", 0.5), knob("F.BACK", 0.35), knob("D.TIME", 0.4), seletor("MODE", DD3_MODOS, 2)];
static DD3: Info = Info {
    id: "boss_dd3",
    marca: "BOSS",
    modelo: "DD-3",
    ano: 1986,
    tipo: "Delay",
    descricao: "O delay digital branco da BOSS. The Edge, Kirk Hammett.",
    controles: DD3_CTRL,
};

/// DD-3: delay digital de 12 bits; MODE escolhe a faixa do D.TIME
/// (12,5–50 / 50–200 / 200–800 ms) ou HOLD (loop de 800 ms congelado).
/// Laço de realimentação com LP ~7 kHz e HP 40 Hz; o tempo desliza ao girar.
pub struct Dd3 {
    p: Vec<f32>,
    fs: f32,
    linha: Linha,
    atraso: f32,
    lp: Biquad,
    hp: Biquad,
}

impl Dd3 {
    pub fn novo(fs: f32) -> Self {
        Dd3 {
            p: padroes(DD3_CTRL),
            fs,
            linha: Linha::nova(fs as usize + 4096),
            atraso: fs * 0.4,
            lp: Biquad::novo(rc_pb(7000.0, fs)),
            hp: Biquad::novo(rc_pa(40.0, fs)),
        }
    }
}

impl Efeito for Dd3 {
    fn info(&self) -> &'static Info {
        &DD3
    }
    super::params_impl!();

    fn amostra(&mut self, x: f32) -> f32 {
        let modo = self.p[3] as usize;
        let hold = modo == 3;
        let alvo_ms = match modo {
            0 => 12.5 + 37.5 * self.p[2],
            1 => 50.0 + 150.0 * self.p[2],
            2 => 200.0 + 600.0 * self.p[2],
            _ => 800.0,
        };
        self.atraso += (alvo_ms * self.fs / 1000.0 - self.atraso) * 0.002;
        let eco = self.linha.ler(self.atraso);
        let fb = if hold { 1.0 } else { self.p[1] * 0.98 };
        let entrada = if hold { 0.0 } else { x };
        let laco = self.hp.proc(self.lp.proc(eco)) * fb;
        self.linha.escrever(if hold { eco } else { entrada + laco });
        x + eco * self.p[0] * 1.2
    }
}

// ---------------------------------------------------------------------------
// BOSS RV-6
// ---------------------------------------------------------------------------

const RV6_MODOS: &[&str] = &["ROOM", "HALL", "PLATE", "SPRING", "MODULATE", "+DELAY", "SHIMMER", "DYNAMIC"];
const RV6_CTRL: &[Controle] =
    &[knob("E.LEVEL", 0.45), knob("TONE", 0.6), knob("TIME", 0.5), seletor("MODE", RV6_MODOS, 1)];
static RV6: Info = Info {
    id: "boss_rv6",
    marca: "BOSS",
    modelo: "RV-6",
    ano: 2014,
    tipo: "Reverb",
    descricao: "Reverb com oito modos, de room a shimmer.",
    controles: RV6_CTRL,
};

const COMBS: [usize; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
const APS: [usize; 4] = [556, 441, 341, 225];

struct Modo {
    tamanho: f32,
    fb: (f32, f32),
    damp: f32,
    pre_ms: f32,
    ganho: f32,
}

const MODOS: [Modo; 8] = [
    Modo { tamanho: 0.45, fb: (0.70, 0.88), damp: 0.45, pre_ms: 4.0, ganho: 3.5 },
    Modo { tamanho: 1.00, fb: (0.80, 0.975), damp: 0.30, pre_ms: 18.0, ganho: 2.9 },
    Modo { tamanho: 0.75, fb: (0.78, 0.96), damp: 0.08, pre_ms: 0.0, ganho: 1.0 },
    Modo { tamanho: 0.35, fb: (0.74, 0.90), damp: 0.20, pre_ms: 0.0, ganho: 2.6 },
    Modo { tamanho: 1.00, fb: (0.80, 0.975), damp: 0.30, pre_ms: 18.0, ganho: 2.9 },
    Modo { tamanho: 0.75, fb: (0.78, 0.95), damp: 0.30, pre_ms: 0.0, ganho: 1.5 },
    Modo { tamanho: 1.00, fb: (0.82, 0.975), damp: 0.25, pre_ms: 18.0, ganho: 2.5 },
    Modo { tamanho: 1.00, fb: (0.80, 0.975), damp: 0.30, pre_ms: 18.0, ganho: 2.9 },
];

/// RV-6: rede de Schroeder/Moorer (8 combs com amortecimento + 4 all-pass)
/// com parâmetros por modo. MODULATE balança os combs; +DELAY põe um eco
/// antes; SHIMMER realimenta uma oitava acima; DYNAMIC abaixa o reverb
/// enquanto você toca.
pub struct Rv6 {
    p: Vec<f32>,
    fs: f32,
    esc: f32,
    combs: Vec<Linha>,
    comb_lp: [f32; 8],
    aps: Vec<Linha>,
    pre: Linha,
    eco: Linha,
    shift: Linha,
    shift_fase: f32,
    shimmer: f32,
    mod_fase: f32,
    env: f32,
    hp: Biquad,
    lp: Biquad,
    calc: f32,
}

impl Rv6 {
    pub fn novo(fs: f32) -> Self {
        let esc = fs / 44100.0;
        Rv6 {
            p: padroes(RV6_CTRL),
            fs,
            esc,
            combs: COMBS.iter().map(|&d| Linha::nova((d as f32 * esc) as usize + 64)).collect(),
            comb_lp: [0.0; 8],
            aps: APS.iter().map(|&d| Linha::nova((d as f32 * esc) as usize + 8)).collect(),
            pre: Linha::nova((fs * 0.05) as usize),
            eco: Linha::nova((fs * 0.5) as usize),
            shift: Linha::nova(8192),
            shift_fase: 0.0,
            shimmer: 0.0,
            mod_fase: 0.0,
            env: 0.0,
            hp: Biquad::novo(rc_pa(80.0, fs)),
            lp: Biquad::default(),
            calc: -1.0,
        }
    }
}

impl Efeito for Rv6 {
    fn info(&self) -> &'static Info {
        &RV6
    }
    super::params_impl!();

    fn preparar(&mut self) {
        if self.calc != self.p[1] {
            self.lp.coef(rc_pb(1500.0 * 8f32.powf(self.p[1]), self.fs));
            self.calc = self.p[1];
        }
    }

    fn amostra(&mut self, x: f32) -> f32 {
        let mi = self.p[3] as usize;
        let m = &MODOS[mi];
        let fs = self.fs;
        let fb = m.fb.0 + (m.fb.1 - m.fb.0) * self.p[2];

        let mut entrada = self.hp.proc(x);
        if mi == 5 {
            let e = self.eco.ler(fs * 0.32);
            self.eco.escrever(entrada + e * 0.35);
            entrada += e;
        }
        if mi == 6 {
            entrada += self.shimmer * 0.35;
        }
        self.pre.escrever(entrada);
        let s = self.pre.ler(m.pre_ms * fs / 1000.0 + 1.0) * 0.015;

        self.mod_fase = (self.mod_fase + 0.6 / fs) % 1.0;
        let modul = if mi == 4 { (self.mod_fase * std::f32::consts::TAU).sin() * 12.0 * self.esc } else { 0.0 };

        let mut soma = 0.0;
        for (i, linha) in self.combs.iter_mut().enumerate() {
            let d = COMBS[i] as f32 * self.esc * m.tamanho + if i % 2 == 0 { modul } else { -modul };
            let y = linha.ler(d.max(1.0));
            self.comb_lp[i] = y * (1.0 - m.damp) + self.comb_lp[i] * m.damp;
            linha.escrever(s + self.comb_lp[i] * fb);
            soma += y;
        }
        let mut y = soma;
        for (i, ap) in self.aps.iter_mut().enumerate() {
            let d = (APS[i] as f32 * self.esc * m.tamanho.max(0.5)) as usize;
            let b = ap.ler_int(d);
            ap.escrever(y + b * 0.5);
            y = b - y;
        }
        let mut molhado = self.lp.proc(y) * m.ganho;

        if mi == 6 {
            // pitch shifter de duas cabeças: uma oitava acima
            self.shift.escrever(molhado);
            let janela = 2048.0;
            self.shift_fase = (self.shift_fase + 1.0 / janela) % 1.0;
            let f2 = (self.shift_fase + 0.5) % 1.0;
            let a = self.shift.ler(janela * (1.0 - self.shift_fase));
            let b = self.shift.ler(janela * (1.0 - f2));
            let wa = (std::f32::consts::PI * self.shift_fase).sin();
            let wb = (std::f32::consts::PI * f2).sin();
            self.shimmer = a * wa * wa + b * wb * wb;
        }
        if mi == 7 {
            self.env += coef_tempo(if x.abs() > self.env { 5.0 } else { 250.0 }, fs) * (x.abs() - self.env);
            molhado *= 1.0 / (1.0 + self.env * 12.0);
        }
        x + molhado * self.p[0]
    }
}
