//! Aparência de cada equipamento: cores do gabinete, knobs, serigrafia e o
//! tipo de footswitch, para que cada pedal seja reconhecido de longe como o
//! modelo real.

use ratatui::style::Color;

pub const FUNDO_BOARD: Color = Color::Rgb(0x16, 0x13, 0x0f);
pub const FUNDO_RACK: Color = Color::Rgb(0x21, 0x1d, 0x18);
pub const BORDA_RACK: Color = Color::Rgb(0x3a, 0x33, 0x2b);
pub const TEXTO_CREME: Color = Color::Rgb(0xf3, 0xea, 0xd7);
pub const TEXTO_DIM: Color = Color::Rgb(0x8a, 0x7f, 0x6d);
pub const AMBAR: Color = Color::Rgb(0xff, 0xb0, 0x00);
pub const LED_APAGADO: Color = Color::Rgb(0x3b, 0x14, 0x14);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Boss,
    Ts,
    Round,
    Wah,
    Stomp,
    Amp,
}

#[derive(Clone, Copy)]
pub struct ArteLinha {
    pub texto: &'static str,
    pub cor: Color,
    pub negrito: bool,
    pub italico: bool,
}

const fn arte(texto: &'static str, cor: Color, negrito: bool, italico: bool) -> ArteLinha {
    ArteLinha { texto, cor, negrito, italico }
}

pub struct Skin {
    pub corpo: Color,
    pub texto: Color,
    pub knob: Color,
    pub ponteiro: Color,
    pub foco: Color,
    pub led: Color,
    pub switch: Color,
    pub layout: Layout,
    pub largura: u16,
    pub sigla: &'static str,
    pub nome_boss: (&'static str, &'static str),
    pub arte: &'static [ArteLinha],
    pub rodape: &'static str,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::Rgb(r, g, b)
}

const fn boss(
    corpo: Color,
    texto: Color,
    nome: &'static str,
    modelo: &'static str,
    sigla: &'static str,
) -> Skin {
    Skin {
        corpo,
        texto,
        knob: rgb(0x12, 0x12, 0x12),
        ponteiro: rgb(0xf4, 0xf4, 0xf4),
        foco: rgb(0xff, 0xd1, 0x66),
        led: rgb(0xff, 0x2a, 0x1a),
        switch: rgb(0x15, 0x15, 0x15),
        layout: Layout::Boss,
        largura: 32,
        sigla,
        nome_boss: (nome, modelo),
        arte: &[],
        rodape: "B O S S",
    }
}

static DS1: Skin = boss(rgb(0xf2, 0x6a, 0x1b), rgb(0x11, 0x11, 0x11), "Distortion", "DS-1", "DS-1");
static BD2: Skin = boss(rgb(0x1d, 0x64, 0xc8), rgb(0xf2, 0xf2, 0xf2), "Blues Driver", "BD-2", "BD-2");
static CE5: Skin = Skin {
    largura: 34,
    ..boss(rgb(0x8c, 0xc8, 0xe6), rgb(0x11, 0x11, 0x11), "Chorus Ensemble", "CE-5", "CE-5")
};
static DD3: Skin = boss(rgb(0xec, 0xeb, 0xe4), rgb(0x11, 0x11, 0x11), "Digital Delay", "DD-3", "DD-3");
static RV6: Skin = boss(rgb(0x1a, 0x25, 0x52), rgb(0xe9, 0xe9, 0xe9), "Reverb", "RV-6", "RV-6");
static NS2: Skin = boss(rgb(0xec, 0xeb, 0xe4), rgb(0x11, 0x11, 0x11), "Noise Suppressor", "NS-2", "NS-2");
static TR2: Skin = boss(rgb(0x1f, 0x7a, 0x57), rgb(0xf2, 0xf2, 0xf2), "Tremolo", "TR-2", "TR-2");

static TS808: Skin = Skin {
    corpo: rgb(0x3f, 0x8f, 0x3a),
    texto: rgb(0xf1, 0xf1, 0xe6),
    knob: rgb(0x12, 0x12, 0x12),
    ponteiro: rgb(0xf4, 0xf4, 0xf4),
    foco: rgb(0xff, 0xd1, 0x66),
    led: rgb(0xff, 0x2a, 0x1a),
    switch: rgb(0x35, 0x7a, 0x31),
    layout: Layout::Ts,
    largura: 24,
    sigla: "TS808",
    nome_boss: ("", ""),
    arte: &[
        arte("OVERDRIVE PRO", rgb(0xf1, 0xf1, 0xe6), false, false),
        arte("TS808", rgb(0x10, 0x10, 0x10), true, false),
    ],
    rodape: "Ibanez",
};

static KLON: Skin = Skin {
    corpo: rgb(0xc8, 0xa6, 0x4b),
    texto: rgb(0x1b, 0x14, 0x08),
    knob: rgb(0x18, 0x12, 0x0e),
    ponteiro: rgb(0xf4, 0xf4, 0xf4),
    foco: rgb(0xff, 0xf1, 0xa8),
    led: rgb(0xff, 0x2a, 0x1a),
    switch: rgb(0xe1, 0xe1, 0xe1),
    layout: Layout::Stomp,
    largura: 26,
    sigla: "KLON",
    nome_boss: ("", ""),
    arte: &[
        arte("C E N T A U R", rgb(0x1b, 0x14, 0x08), true, false),
        arte("professional overdrive", rgb(0x1b, 0x14, 0x08), false, false),
    ],
    rodape: "KLON",
};

static BIG_MUFF: Skin = Skin {
    corpo: rgb(0xc6, 0xc9, 0xcd),
    texto: rgb(0x12, 0x12, 0x12),
    knob: rgb(0x12, 0x12, 0x12),
    ponteiro: rgb(0xf4, 0xf4, 0xf4),
    foco: rgb(0xc8, 0x10, 0x2e),
    led: rgb(0xff, 0x2a, 0x1a),
    switch: rgb(0x8d, 0x91, 0x96),
    layout: Layout::Stomp,
    largura: 30,
    sigla: "MUFF",
    nome_boss: ("", ""),
    arte: &[
        arte("electro-harmonix", rgb(0x12, 0x12, 0x12), false, false),
        arte("█▄▄ █ █▀▀   █▀▄▀█ █ █ █▀▀ █▀▀", rgb(0xc8, 0x10, 0x2e), true, false),
        arte("█▄█ █ █▄█   █ ▀ █ █▄█ █▀  █▀ ", rgb(0xc8, 0x10, 0x2e), true, false),
        arte("π  distortion / sustainer", rgb(0x12, 0x12, 0x12), true, false),
    ],
    rodape: "NEW YORK CITY",
};

static RAT: Skin = Skin {
    corpo: rgb(0x14, 0x14, 0x14),
    texto: rgb(0xf2, 0xf2, 0xf2),
    knob: rgb(0x3a, 0x3a, 0x3a),
    ponteiro: rgb(0xf4, 0xf4, 0xf4),
    foco: rgb(0xff, 0xd1, 0x66),
    led: rgb(0xff, 0x2a, 0x1a),
    switch: rgb(0xc9, 0xc9, 0xc9),
    layout: Layout::Stomp,
    largura: 32,
    sigla: "RAT",
    nome_boss: ("", ""),
    arte: &[
        arte("█▀█ ▄▀█ ▀█▀", rgb(0xf2, 0xf2, 0xf2), true, false),
        arte("█▀▄ █▀█  █ ", rgb(0xf2, 0xf2, 0xf2), true, false),
        arte("distortion", rgb(0xbd, 0xbd, 0xbd), false, false),
    ],
    rodape: "ProCo",
};

static PHASE90: Skin = Skin {
    corpo: rgb(0xf2, 0x7a, 0x1a),
    texto: rgb(0x14, 0x14, 0x14),
    knob: rgb(0x12, 0x12, 0x12),
    ponteiro: rgb(0xf4, 0xf4, 0xf4),
    foco: rgb(0xff, 0xf1, 0xa8),
    led: rgb(0xff, 0x2a, 0x1a),
    switch: rgb(0xc9, 0xc9, 0xc9),
    layout: Layout::Stomp,
    largura: 19,
    sigla: "PH90",
    nome_boss: ("", ""),
    arte: &[arte("phase 90", rgb(0x14, 0x14, 0x14), true, true)],
    rodape: "MXR",
};

static DYNA_COMP: Skin = Skin {
    corpo: rgb(0xc4, 0x16, 0x1c),
    texto: rgb(0xf6, 0xf6, 0xf6),
    knob: rgb(0x12, 0x12, 0x12),
    ponteiro: rgb(0xf4, 0xf4, 0xf4),
    foco: rgb(0xff, 0xd1, 0x66),
    led: rgb(0xff, 0x2a, 0x1a),
    switch: rgb(0xc9, 0xc9, 0xc9),
    layout: Layout::Stomp,
    largura: 26,
    sigla: "DYNA",
    nome_boss: ("", ""),
    arte: &[arte("dyna comp", rgb(0xf6, 0xf6, 0xf6), true, true)],
    rodape: "MXR",
};

static FUZZ_FACE: Skin = Skin {
    corpo: rgb(0xc3, 0x14, 0x1e),
    texto: rgb(0xf6, 0xf0, 0xe4),
    knob: rgb(0x12, 0x12, 0x12),
    ponteiro: rgb(0xf4, 0xf4, 0xf4),
    foco: rgb(0xff, 0xd1, 0x66),
    led: rgb(0xff, 0x2a, 0x1a),
    switch: rgb(0xd4, 0xd4, 0xd4),
    layout: Layout::Round,
    largura: 30,
    sigla: "FUZZ",
    nome_boss: ("", ""),
    arte: &[arte("Fuzz Face", rgb(0xf6, 0xf0, 0xe4), true, true)],
    rodape: "DALLAS ARBITER",
};

static CRY_BABY: Skin = Skin {
    corpo: rgb(0x12, 0x12, 0x12),
    texto: rgb(0xe8, 0xe8, 0xe8),
    knob: rgb(0x20, 0x20, 0x20),
    ponteiro: rgb(0xf4, 0xf4, 0xf4),
    foco: rgb(0xff, 0xd1, 0x66),
    led: rgb(0xff, 0x2a, 0x1a),
    switch: rgb(0xc9, 0xc9, 0xc9),
    layout: Layout::Wah,
    largura: 22,
    sigla: "WAH",
    nome_boss: ("", ""),
    arte: &[],
    rodape: "Dunlop",
};

static PLEXI: Skin = Skin {
    corpo: rgb(0xd9, 0xb6, 0x5e),
    texto: rgb(0x1a, 0x14, 0x08),
    knob: rgb(0x15, 0x15, 0x15),
    ponteiro: rgb(0xd9, 0xb6, 0x5e),
    foco: rgb(0xff, 0xf1, 0xa8),
    led: rgb(0xff, 0x3b, 0x1f),
    switch: rgb(0x15, 0x15, 0x15),
    layout: Layout::Amp,
    largura: 0,
    sigla: "PLEXI",
    nome_boss: ("", ""),
    arte: &[],
    rodape: "Marshall",
};

static PADRAO: Skin = Skin {
    corpo: rgb(0x55, 0x55, 0x55),
    texto: rgb(0xf0, 0xf0, 0xf0),
    knob: rgb(0x12, 0x12, 0x12),
    ponteiro: rgb(0xf4, 0xf4, 0xf4),
    foco: rgb(0xff, 0xd1, 0x66),
    led: rgb(0xff, 0x2a, 0x1a),
    switch: rgb(0xc9, 0xc9, 0xc9),
    layout: Layout::Stomp,
    largura: 24,
    sigla: "FX",
    nome_boss: ("", ""),
    arte: &[],
    rodape: "",
};

pub fn skin_de(id: &str) -> &'static Skin {
    match id {
        "boss_ds1" => &DS1,
        "boss_bd2" => &BD2,
        "boss_ce5" => &CE5,
        "boss_dd3" => &DD3,
        "boss_rv6" => &RV6,
        "boss_ns2" => &NS2,
        "boss_tr2" => &TR2,
        "ibanez_ts808" => &TS808,
        "klon_centaur" => &KLON,
        "ehx_big_muff" => &BIG_MUFF,
        "proco_rat" => &RAT,
        "mxr_phase90" => &PHASE90,
        "mxr_dyna_comp" => &DYNA_COMP,
        "dallas_fuzz_face" => &FUZZ_FACE,
        "dunlop_cry_baby" => &CRY_BABY,
        "marshall_plexi" => &PLEXI,
        _ => &PADRAO,
    }
}

pub fn escurecer(cor: Color, fator: f32) -> Color {
    match cor {
        Color::Rgb(r, g, b) => Color::Rgb(
            (r as f32 * fator).clamp(0.0, 255.0) as u8,
            (g as f32 * fator).clamp(0.0, 255.0) as u8,
            (b as f32 * fator).clamp(0.0, 255.0) as u8,
        ),
        other => other,
    }
}

pub fn claro(cor: Color) -> bool {
    match cor {
        Color::Rgb(r, g, b) => 0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32 > 140.0,
        _ => false,
    }
}
