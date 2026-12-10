//! O rack: cadeia de pedais + amp, volume master e gravação. É compartilhado
//! entre a interface e a thread de áudio (Arc<Mutex<Rack>>).

use crate::pedais::{catalogo, Efeito, MarshallPlexi};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

pub struct Slot {
    pub efeito: Box<dyn Efeito>,
    pub ativo: bool,
    pub no_board: bool,
}

impl Slot {
    fn novo(efeito: Box<dyn Efeito>) -> Self {
        Slot { efeito, ativo: false, no_board: true }
    }

    pub fn id(&self) -> &'static str {
        self.efeito.info().id
    }
}

pub struct Rack {
    pub fs: f32,
    pub pedais: Vec<Slot>,
    pub amp: Slot,
    pub volume: f32,
    pub gravando: bool,
    pub gravacao: Vec<f32>,
    pub pico: f32,
}

#[derive(Serialize, Deserialize, Default)]
pub struct EstadoEquip {
    pub ativo: bool,
    pub params: Vec<f32>,
}

#[derive(Serialize, Deserialize, Default)]
pub struct Estado {
    pub equipamentos: HashMap<String, EstadoEquip>,
    pub ordem: Vec<String>,
    pub fora_do_board: Vec<String>,
    pub volume: Option<f32>,
    pub entrada: Option<String>,
    pub saida: Option<String>,
}

impl Rack {
    pub fn novo(fs: f32) -> Self {
        Rack {
            fs,
            pedais: catalogo(fs).into_iter().map(Slot::novo).collect(),
            amp: Slot::novo(Box::new(MarshallPlexi::novo(fs))),
            volume: 0.5,
            gravando: false,
            gravacao: Vec::new(),
            pico: 0.0,
        }
    }

    /// Processa um bloco mono no lugar.
    pub fn processar(&mut self, bloco: &mut [f32]) {
        for slot in self.pedais.iter_mut().filter(|s| s.no_board) {
            if slot.ativo {
                slot.efeito.preparar();
                bloco.iter_mut().for_each(|x| *x = slot.efeito.amostra(*x));
            } else {
                bloco.iter_mut().for_each(|x| *x = slot.efeito.bypass(*x));
            }
        }
        if self.amp.ativo {
            self.amp.efeito.preparar();
            bloco.iter_mut().for_each(|x| *x = self.amp.efeito.amostra(*x));
        }
        let mut pico = 0f32;
        for x in bloco.iter_mut() {
            *x = (*x * self.volume).clamp(-1.0, 1.0);
            if !x.is_finite() {
                *x = 0.0;
            }
            pico = pico.max(x.abs());
        }
        self.pico = self.pico.max(pico);
        if self.gravando {
            self.gravacao.extend_from_slice(bloco);
        }
    }

    pub fn mover(&mut self, i: usize, delta: isize) -> Option<usize> {
        // Pula os pedais fora do board, para andar uma casa visível.
        let mut j = i as isize;
        loop {
            j += delta;
            if j < 0 || j >= self.pedais.len() as isize {
                return None;
            }
            if self.pedais[j as usize].no_board {
                break;
            }
        }
        let p = self.pedais.remove(i);
        self.pedais.insert(j as usize, p);
        Some(j as usize)
    }

    /// Recria tudo numa nova taxa de amostragem, preservando o estado.
    pub fn mudar_fs(&mut self, fs: f32) {
        if (fs - self.fs).abs() < 1.0 {
            return;
        }
        let estado = self.estado();
        let novo = Rack::novo(fs);
        self.fs = fs;
        self.pedais = novo.pedais;
        self.amp = novo.amp;
        self.restaurar(&estado);
    }

    pub fn estado(&self) -> Estado {
        let mut e = Estado { volume: Some(self.volume), ..Default::default() };
        for s in self.pedais.iter().chain(std::iter::once(&self.amp)) {
            e.equipamentos
                .insert(s.id().into(), EstadoEquip { ativo: s.ativo, params: s.efeito.params().to_vec() });
        }
        e.ordem = self.pedais.iter().map(|s| s.id().to_string()).collect();
        e.fora_do_board = self.pedais.iter().filter(|s| !s.no_board).map(|s| s.id().to_string()).collect();
        e
    }

    pub fn restaurar(&mut self, e: &Estado) {
        if let Some(v) = e.volume {
            self.volume = v.clamp(0.0, 1.0);
        }
        let pos = |id: &str| e.ordem.iter().position(|o| o == id).unwrap_or(usize::MAX);
        self.pedais.sort_by_key(|s| pos(s.id()));
        for s in self.pedais.iter_mut().chain(std::iter::once(&mut self.amp)) {
            if let Some(eq) = e.equipamentos.get(s.id()) {
                s.ativo = eq.ativo;
                for (i, v) in eq.params.iter().enumerate().take(s.efeito.params().len()) {
                    s.efeito.set(i, *v);
                }
            }
            s.no_board = !e.fora_do_board.iter().any(|f| f == s.id());
            if !s.no_board {
                s.ativo = false;
            }
        }
        self.amp.no_board = true;
    }
}

pub const ARQUIVO_ESTADO: &str = "data/estado.json";

pub fn carregar_estado() -> Estado {
    std::fs::read_to_string(ARQUIVO_ESTADO)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn salvar_estado(e: &Estado) -> std::io::Result<()> {
    if let Some(dir) = Path::new(ARQUIVO_ESTADO).parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(ARQUIVO_ESTADO, serde_json::to_string_pretty(e).unwrap_or_default())
}
