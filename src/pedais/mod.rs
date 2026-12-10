//! Pedais e amp. Cada um segue os blocos do esquema do circuito original.

mod amp;
mod boss;
mod drives;
mod fuzz;
mod modulacao;
mod tempo;

pub use amp::MarshallPlexi;

pub struct Controle {
    pub rotulo: &'static str,
    /// Knob de modo / chave: posições discretas.
    pub opcoes: Option<&'static [&'static str]>,
    pub padrao: f32,
}

pub const fn knob(rotulo: &'static str, padrao: f32) -> Controle {
    Controle { rotulo, opcoes: None, padrao }
}

pub const fn seletor(rotulo: &'static str, opcoes: &'static [&'static str], padrao: usize) -> Controle {
    Controle { rotulo, opcoes: Some(opcoes), padrao: padrao as f32 }
}

pub struct Info {
    pub id: &'static str,
    pub marca: &'static str,
    pub modelo: &'static str,
    pub ano: u16,
    pub tipo: &'static str,
    pub descricao: &'static str,
    pub controles: &'static [Controle],
}

pub trait Efeito: Send {
    fn info(&self) -> &'static Info;
    fn params(&self) -> &[f32];
    fn params_mut(&mut self) -> &mut [f32];
    /// Chamado uma vez por bloco: recalcula coeficientes que dependem dos knobs.
    fn preparar(&mut self) {}
    fn amostra(&mut self, x: f32) -> f32;
    /// Pedais com bypass bufferizado (Klon) mudam o sinal mesmo desligados.
    fn bypass(&mut self, x: f32) -> f32 {
        x
    }

    fn get(&self, i: usize) -> f32 {
        self.params()[i]
    }

    fn set(&mut self, i: usize, v: f32) {
        let c = &self.info().controles[i];
        let v = match c.opcoes {
            Some(op) => v.round().clamp(0.0, (op.len() - 1) as f32),
            None => v.clamp(0.0, 1.0),
        };
        self.params_mut()[i] = v;
    }
}

pub fn padroes(c: &[Controle]) -> Vec<f32> {
    c.iter().map(|c| c.padrao).collect()
}

/// Cria todos os pedais, na ordem padrão da cadeia de sinal:
/// wah -> compressor -> fuzz -> drives -> distorções -> gate -> modulação
/// -> delay -> reverb.
pub fn catalogo(fs: f32) -> Vec<Box<dyn Efeito>> {
    vec![
        Box::new(modulacao::CryBaby::novo(fs)),
        Box::new(drives::DynaComp::novo(fs)),
        Box::new(fuzz::FuzzFace::novo(fs)),
        Box::new(fuzz::BigMuff::novo(fs)),
        Box::new(drives::Klon::novo(fs)),
        Box::new(drives::Ts808::novo(fs)),
        Box::new(boss::Bd2::novo(fs)),
        Box::new(boss::Ds1::novo(fs)),
        Box::new(fuzz::Rat::novo(fs)),
        Box::new(boss::Ns2::novo(fs)),
        Box::new(modulacao::Phase90::novo(fs)),
        Box::new(modulacao::Ce5::novo(fs)),
        Box::new(boss::Tr2::novo(fs)),
        Box::new(tempo::Dd3::novo(fs)),
        Box::new(tempo::Rv6::novo(fs)),
    ]
}

/// Macro para o boilerplate de params().
macro_rules! params_impl {
    () => {
        fn params(&self) -> &[f32] {
            &self.p
        }
        fn params_mut(&mut self) -> &mut [f32] {
            &mut self.p
        }
    };
}
pub(crate) use params_impl;
