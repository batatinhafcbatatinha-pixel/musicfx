pub mod render;
pub mod skins;

use crate::audio::{self, Log, Motor};
use crate::rack::{self, Rack, Estado};
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tela { Board, Catalogo, Log }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EquipAlvo { Pedal(usize), Amp }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Foco {
    Nenhum,
    Master,
    Pedal { slot_idx: usize, ctrl_idx: usize },
    Amp { ctrl_idx: usize },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AlvoHit {
    Tab(Tela),
    Entrada,
    Saida,
    Master(Rect),
    Gravador,
    PararGravacao,
    Power,
    CadeiaPedal(usize),
    CadeiaAmp,
    MoverPedal { slot_idx: usize, delta: isize },
    Knob { equip: EquipAlvo, ctrl_idx: usize },
    Treadle { equip: EquipAlvo, ctrl_idx: usize },
    Footswitch(EquipAlvo),
    CatItem(usize),
    ModalItem(usize),
    ModalFechar,
}

pub struct Hitbox {
    pub rect: Rect,
    pub alvo: AlvoHit,
}

pub struct ModalDispositivo {
    pub entrada: bool,
    pub opcoes: Vec<String>,
    pub selecionado: usize,
}

pub struct App {
    pub tela: Tela,
    pub foco: Foco,
    pub hitboxes: Vec<Hitbox>,
    pub scroll_y: u16,
    pub log_scroll: usize,
    pub cat_idx: usize,
    pub vu_pico: f32,
    pub toast: Option<(String, bool, Instant)>,
    pub modal: Option<ModalDispositivo>,
    pub motor: Option<Motor>,
    pub entrada_sel: Option<String>,
    pub saida_sel: Option<String>,
    pub log: Log,
    pub rack: Arc<Mutex<Rack>>,
    inicio_gravacao: Option<Instant>,
    segundos_gravados: u64,
}

impl App {
    pub fn novo(rack: Arc<Mutex<Rack>>, log: Log, estado: &Estado) -> Self {
        Self {
            tela: Tela::Board,
            foco: Foco::Nenhum,
            hitboxes: Vec::new(),
            scroll_y: 0,
            log_scroll: 0,
            cat_idx: 0,
            vu_pico: 0.0,
            toast: None,
            modal: None,
            motor: None,
            entrada_sel: estado.entrada.clone(),
            saida_sel: estado.saida.clone(),
            log,
            rack,
            inicio_gravacao: None,
            segundos_gravados: 0,
        }
    }

    pub fn segundos_gravacao(&self) -> u64 {
        let base = self.segundos_gravados;
        if let Some(t0) = self.inicio_gravacao {
            base + t0.elapsed().as_secs()
        } else {
            base
        }
    }

    pub fn avisar(&mut self, msg: impl Into<String>, erro: bool) {
        self.toast = Some((msg.into(), erro, Instant::now()));
    }

    pub fn tick(&mut self) {
        if let Some((_, _, t)) = &self.toast {
            if t.elapsed() > Duration::from_secs(3) {
                self.toast = None;
            }
        }
        // VU decay + leitura do pico
        if let Ok(mut r) = self.rack.lock() {
            let pico = r.pico;
            r.pico = 0.0;
            self.vu_pico = (self.vu_pico * 0.85).max(pico);
        } else {
            self.vu_pico *= 0.85;
        }
    }

    fn alternar_audio(&mut self) {
        if self.motor.is_some() {
            self.motor = None;
            self.avisar("Áudio desligado.", false);
            return;
        }
        let (entrada, saida) = match (&self.entrada_sel, &self.saida_sel) {
            (Some(e), Some(s)) => (e.clone(), s.clone()),
            _ => {
                self.avisar("Escolha INPUT e OUTPUT antes de ligar o áudio (clique nos campos no topo).", true);
                return;
            }
        };
        match audio::iniciar(self.rack.clone(), &entrada, &saida, self.log.clone()) {
            Ok(m) => {
                self.motor = Some(m);
                self.avisar("Áudio ligado.", false);
            }
            Err(e) => {
                audio::log(&self.log, format!("Falha ao iniciar áudio: {e}"));
                self.avisar(format!("Não deu para iniciar o áudio: {e} (detalhes no F3)"), true);
            }
        }
    }

    fn alternar_gravacao(&mut self) {
        let mut r = self.rack.lock().unwrap();
        if r.gravando {
            r.gravando = false;
            if let Some(t0) = self.inicio_gravacao.take() {
                self.segundos_gravados += t0.elapsed().as_secs();
            }
            drop(r);
            self.avisar("Gravação pausada.", false);
        } else {
            r.gravando = true;
            drop(r);
            if self.inicio_gravacao.is_none() {
                self.inicio_gravacao = Some(Instant::now());
            }
            self.avisar("Gravando... (F7 para parar e salvar)", false);
        }
    }

    fn parar_gravacao(&mut self) {
        let (amostras, fs) = {
            let mut r = self.rack.lock().unwrap();
            if !r.gravando && r.gravacao.is_empty() {
                drop(r);
                self.avisar("Nada para salvar.", true);
                return;
            }
            r.gravando = false;
            let fs = r.fs as u32;
            let amostras = std::mem::take(&mut r.gravacao);
            (amostras, fs)
        };
        self.inicio_gravacao = None;
        self.segundos_gravados = 0;
        match audio::salvar_wav(&amostras, fs) {
            Ok(()) => self.avisar("Gravação salva em gravacao.wav", false),
            Err(e) => self.avisar(format!("Erro ao salvar WAV: {e}"), true),
        }
    }

    fn abrir_modal(&mut self, entrada: bool) {
        let disp = audio::listar();
        let opcoes = if entrada { disp.entradas } else { disp.saidas };
        let atual = if entrada { &self.entrada_sel } else { &self.saida_sel };
        let selecionado = atual
            .as_ref()
            .and_then(|n| opcoes.iter().position(|o| o == n))
            .unwrap_or(0);
        self.modal = Some(ModalDispositivo { entrada, opcoes, selecionado });
    }

    fn confirmar_modal(&mut self) {
        if let Some(m) = self.modal.take() {
            if let Some(nome) = m.opcoes.get(m.selecionado).cloned() {
                if m.entrada { self.entrada_sel = Some(nome.clone()); }
                else { self.saida_sel = Some(nome.clone()); }
                self.avisar(format!("{}: {}", if m.entrada { "Entrada" } else { "Saída" }, nome), false);
                // Se áudio estiver ligado, reinicia com o novo dispositivo
                if self.motor.is_some() {
                    self.motor = None;
                    self.alternar_audio();
                }
                self.salvar_estado();
            }
        }
    }

    pub fn salvar_estado(&self) {
        let mut estado = self.rack.lock().unwrap().estado();
        estado.entrada = self.entrada_sel.clone();
        estado.saida = self.saida_sel.clone();
        if let Err(e) = rack::salvar_estado(&estado) {
            audio::log(&self.log, format!("Erro ao salvar estado: {e}"));
        }
    }

    fn mover_foco_tab(&mut self, reverso: bool) {
        let rack = self.rack.lock().unwrap();
        let mut alvos: Vec<Foco> = vec![Foco::Master];
        for (si, slot) in rack.pedais.iter().enumerate() {
            if !slot.no_board { continue; }
            for ci in 0..slot.efeito.info().controles.len() {
                alvos.push(Foco::Pedal { slot_idx: si, ctrl_idx: ci });
            }
        }
        for ci in 0..rack.amp.efeito.info().controles.len() {
            alvos.push(Foco::Amp { ctrl_idx: ci });
        }
        drop(rack);
        if alvos.is_empty() { self.foco = Foco::Nenhum; return; }
        let cur = alvos.iter().position(|f| *f == self.foco);
        let next = match cur {
            Some(i) if reverso => (i + alvos.len() - 1) % alvos.len(),
            Some(i) => (i + 1) % alvos.len(),
            None => if reverso { alvos.len() - 1 } else { 0 },
        };
        self.foco = alvos[next];
    }

    fn ajustar_foco(&mut self, delta: f32) {
        let mut r = self.rack.lock().unwrap();
        match self.foco {
            Foco::Master => {
                r.volume = (r.volume + delta).clamp(0.0, 1.0);
            }
            Foco::Pedal { slot_idx, ctrl_idx } => {
                if let Some(slot) = r.pedais.get_mut(slot_idx) {
                    let v = slot.efeito.get(ctrl_idx);
                    let step = if slot.efeito.info().controles[ctrl_idx].opcoes.is_some() { if delta > 0.0 { 1.0 } else { -1.0 } } else { delta };
                    slot.efeito.set(ctrl_idx, v + step);
                }
            }
            Foco::Amp { ctrl_idx } => {
                let v = r.amp.efeito.get(ctrl_idx);
                r.amp.efeito.set(ctrl_idx, v + delta);
            }
            Foco::Nenhum => {}
        }
    }

    fn toggle_foco(&mut self) {
        let mut r = self.rack.lock().unwrap();
        match self.foco {
            Foco::Pedal { slot_idx, .. } => {
                if let Some(slot) = r.pedais.get_mut(slot_idx) {
                    slot.ativo = !slot.ativo;
                }
            }
            Foco::Amp { .. } => {
                r.amp.ativo = !r.amp.ativo;
            }
            Foco::Master | Foco::Nenhum => {}
        }
    }

    fn mover_pedal_focado(&mut self, delta: isize) {
        let slot_idx = match self.foco {
            Foco::Pedal { slot_idx, .. } => slot_idx,
            _ => return,
        };
        let mut r = self.rack.lock().unwrap();
        if let Some(novo) = r.mover(slot_idx, delta) {
            let ctrl_idx = match self.foco { Foco::Pedal { ctrl_idx, .. } => ctrl_idx, _ => 0 };
            self.foco = Foco::Pedal { slot_idx: novo, ctrl_idx };
        }
    }

    fn tratar_clique(&mut self, col: u16, row: u16) {
        // Procura hitbox de cima pra baixo (últimas desenhadas ficam por cima)
        let alvo = self.hitboxes.iter().rev().find(|h| {
            col >= h.rect.x && col < h.rect.x + h.rect.width && row >= h.rect.y && row < h.rect.y + h.rect.height
        }).map(|h| h.alvo);

        let Some(alvo) = alvo else { return; };
        match alvo {
            AlvoHit::Tab(t) => { self.tela = t; }
            AlvoHit::Entrada => self.abrir_modal(true),
            AlvoHit::Saida => self.abrir_modal(false),
            AlvoHit::Master(rect) => {
                self.foco = Foco::Master;
                // clique posiciona o fader
                let rel = col.saturating_sub(rect.x) as f32 / rect.width.max(1) as f32;
                let mut r = self.rack.lock().unwrap();
                r.volume = rel.clamp(0.0, 1.0);
            }
            AlvoHit::Gravador => self.alternar_gravacao(),
            AlvoHit::PararGravacao => self.parar_gravacao(),
            AlvoHit::Power => self.alternar_audio(),
            AlvoHit::CadeiaPedal(idx) => { self.foco = Foco::Pedal { slot_idx: idx, ctrl_idx: 0 }; self.tela = Tela::Board; }
            AlvoHit::CadeiaAmp => { self.foco = Foco::Amp { ctrl_idx: 0 }; self.tela = Tela::Board; }
            AlvoHit::MoverPedal { slot_idx, delta } => {
                let mut r = self.rack.lock().unwrap();
                // slot_idx vem como isize no enum mas é índice; ajustamos
                let idx = slot_idx as usize;
                if let Some(novo) = r.mover(idx, delta) {
                    if let Foco::Pedal { slot_idx: s, ctrl_idx } = self.foco {
                        if s == idx { self.foco = Foco::Pedal { slot_idx: novo, ctrl_idx }; }
                    }
                }
            }
            AlvoHit::Knob { equip, ctrl_idx } | AlvoHit::Treadle { equip, ctrl_idx } => {
                self.foco = match equip {
                    EquipAlvo::Pedal(slot_idx) => Foco::Pedal { slot_idx, ctrl_idx },
                    EquipAlvo::Amp => Foco::Amp { ctrl_idx },
                };
            }
            AlvoHit::Footswitch(equip) => {
                let mut r = self.rack.lock().unwrap();
                match equip {
                    EquipAlvo::Pedal(idx) => { if let Some(s) = r.pedais.get_mut(idx) { s.ativo = !s.ativo; } }
                    EquipAlvo::Amp => { r.amp.ativo = !r.amp.ativo; }
                }
            }
            AlvoHit::CatItem(i) => {
                self.cat_idx = i;
                let mut r = self.rack.lock().unwrap();
                if let Some(s) = r.pedais.get_mut(i) {
                    s.no_board = !s.no_board;
                    if !s.no_board { s.ativo = false; }
                }
            }
            AlvoHit::ModalItem(i) => {
                if let Some(m) = self.modal.as_mut() { m.selecionado = i; }
                self.confirmar_modal();
            }
            AlvoHit::ModalFechar => { self.modal = None; }
        }
    }

    pub fn tratar_evento(&mut self, ev: Event) -> bool {
        // retorna true se deve sair
        // limpa toast expirado acontece no tick
        match ev {
            Event::Key(k) => return self.tratar_tecla(k),
            Event::Mouse(m) => self.tratar_mouse(m),
            _ => {}
        }
        false
    }

    fn tratar_tecla(&mut self, k: KeyEvent) -> bool {
        if k.kind != KeyEventKind::Press { return false; }

        // Modal aberto captura input primeiro
        if self.modal.is_some() {
            match k.code {
                KeyCode::Esc => { self.modal = None; }
                KeyCode::Up => { if let Some(m) = self.modal.as_mut() { m.selecionado = m.selecionado.saturating_sub(1); } }
                KeyCode::Down => { if let Some(m) = self.modal.as_mut() { if m.selecionado + 1 < m.opcoes.len() { m.selecionado += 1; } } }
                KeyCode::Enter => self.confirmar_modal(),
                _ => {}
            }
            return false;
        }

        match (k.modifiers, k.code) {
            (KeyModifiers::CONTROL, KeyCode::Char('q')) => {
                // salvar antes de sair
                self.salvar_estado();
                return true;
            }
            (_, KeyCode::F(1)) => self.tela = Tela::Board,
            (_, KeyCode::F(2)) => self.tela = Tela::Catalogo,
            (_, KeyCode::F(3)) => self.tela = Tela::Log,
            (_, KeyCode::F(5)) => self.alternar_audio(),
            (_, KeyCode::F(6)) => self.alternar_gravacao(),
            (_, KeyCode::F(7)) => self.parar_gravacao(),
            (_, KeyCode::Tab) => {
                self.mover_foco_tab(false);
            }
            (_, KeyCode::BackTab) => {
                self.mover_foco_tab(true);
            }
            (_, KeyCode::Up) => {
                match self.tela {
                    Tela::Catalogo => { self.cat_idx = self.cat_idx.saturating_sub(1); }
                    Tela::Log => { self.log_scroll = self.log_scroll.saturating_add(1); }
                    Tela::Board => { let step = if k.modifiers.contains(KeyModifiers::SHIFT) { 0.1 } else { 0.02 }; self.ajustar_foco(step); }
                }
            }
            (_, KeyCode::Down) => {
                match self.tela {
                    Tela::Catalogo => {
                        let len = self.rack.lock().unwrap().pedais.len();
                        if self.cat_idx + 1 < len { self.cat_idx += 1; }
                    }
                    Tela::Log => { self.log_scroll = self.log_scroll.saturating_sub(1); }
                    Tela::Board => { let step = if k.modifiers.contains(KeyModifiers::SHIFT) { 0.1 } else { 0.02 }; self.ajustar_foco(-step); }
                }
            }
            (_, KeyCode::Left) => {
                if self.tela == Tela::Board {
                    let step = if k.modifiers.contains(KeyModifiers::SHIFT) { 0.1 } else { 0.02 };
                    self.ajustar_foco(-step);
                }
            }
            (_, KeyCode::Right) => {
                if self.tela == Tela::Board {
                    let step = if k.modifiers.contains(KeyModifiers::SHIFT) { 0.1 } else { 0.02 };
                    self.ajustar_foco(step);
                }
            }
            (_, KeyCode::Char(' ')) => {
                match self.tela {
                    Tela::Catalogo => {
                        let mut r = self.rack.lock().unwrap();
                        if let Some(s) = r.pedais.get_mut(self.cat_idx) {
                            s.no_board = !s.no_board;
                            if !s.no_board { s.ativo = false; }
                        }
                    }
                    Tela::Board => self.toggle_foco(),
                    _ => {}
                }
            }
            (_, KeyCode::Enter) => {
                if self.tela == Tela::Catalogo {
                    let mut r = self.rack.lock().unwrap();
                    if let Some(s) = r.pedais.get_mut(self.cat_idx) {
                        s.no_board = !s.no_board;
                        if !s.no_board { s.ativo = false; }
                    }
                }
            }
            (_, KeyCode::Char('<')) | (_, KeyCode::Char(',')) => self.mover_pedal_focado(-1),
            (_, KeyCode::Char('>')) | (_, KeyCode::Char('.')) => self.mover_pedal_focado(1),
            (_, KeyCode::PageUp) => {
                match self.tela {
                    Tela::Log => { self.log_scroll = self.log_scroll.saturating_add(10); }
                    Tela::Board => { self.scroll_y = self.scroll_y.saturating_sub(5); }
                    _ => {}
                }
            }
            (_, KeyCode::PageDown) => {
                match self.tela {
                    Tela::Log => { self.log_scroll = self.log_scroll.saturating_sub(10); }
                    Tela::Board => { self.scroll_y = self.scroll_y.saturating_add(5); }
                    _ => {}
                }
            }
            (_, KeyCode::Esc) => { self.modal = None; }
            _ => {}
        }
        false
    }

    fn tratar_mouse(&mut self, m: MouseEvent) {
        // Modal: scroll / click
        if self.modal.is_some() {
            match m.kind {
                MouseEventKind::ScrollUp => { if let Some(mm) = self.modal.as_mut() { mm.selecionado = mm.selecionado.saturating_sub(1); } }
                MouseEventKind::ScrollDown => { if let Some(mm) = self.modal.as_mut() { if mm.selecionado + 1 < mm.opcoes.len() { mm.selecionado += 1; } } }
                MouseEventKind::Down(MouseButton::Left) => {
                    // clique em item do modal ou fora fecha
                    let col = m.column; let row = m.row;
                    let alvo = self.hitboxes.iter().rev().find(|h| col >= h.rect.x && col < h.rect.x + h.rect.width && row >= h.rect.y && row < h.rect.y + h.rect.height).map(|h| h.alvo);
                    match alvo {
                        Some(AlvoHit::ModalItem(i)) => { if let Some(mm) = self.modal.as_mut() { mm.selecionado = i; } self.confirmar_modal(); }
                        Some(AlvoHit::ModalFechar) => { self.modal = None; }
                        None => { /* clique fora: ignora */ }
                        _ => {}
                    }
                }
                _ => {}
            }
            return;
        }

        match m.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.tratar_clique(m.column, m.row);
            }
            MouseEventKind::ScrollUp => {
                match self.tela {
                    Tela::Board => {
                        // Se o mouse está sobre um knob, ajusta; senão rola
                        let col = m.column; let row = m.row;
                        let alvo = self.hitboxes.iter().rev().find(|h| col >= h.rect.x && col < h.rect.x + h.rect.width && row >= h.rect.y && row < h.rect.y + h.rect.height).map(|h| h.alvo);
                        match alvo {
                            Some(AlvoHit::Knob { equip, ctrl_idx }) | Some(AlvoHit::Treadle { equip, ctrl_idx }) => {
                                self.foco = match equip { EquipAlvo::Pedal(slot_idx) => Foco::Pedal { slot_idx, ctrl_idx }, EquipAlvo::Amp => Foco::Amp { ctrl_idx } };
                                self.ajustar_foco(0.03);
                            }
                            Some(AlvoHit::Master(_)) => { self.foco = Foco::Master; self.ajustar_foco(0.03); }
                            _ => { self.scroll_y = self.scroll_y.saturating_sub(3); }
                        }
                    }
                    Tela::Catalogo => { self.cat_idx = self.cat_idx.saturating_sub(1); }
                    Tela::Log => { self.log_scroll = self.log_scroll.saturating_add(3); }
                }
            }
            MouseEventKind::ScrollDown => {
                match self.tela {
                    Tela::Board => {
                        let col = m.column; let row = m.row;
                        let alvo = self.hitboxes.iter().rev().find(|h| col >= h.rect.x && col < h.rect.x + h.rect.width && row >= h.rect.y && row < h.rect.y + h.rect.height).map(|h| h.alvo);
                        match alvo {
                            Some(AlvoHit::Knob { equip, ctrl_idx }) | Some(AlvoHit::Treadle { equip, ctrl_idx }) => {
                                self.foco = match equip { EquipAlvo::Pedal(slot_idx) => Foco::Pedal { slot_idx, ctrl_idx }, EquipAlvo::Amp => Foco::Amp { ctrl_idx } };
                                self.ajustar_foco(-0.03);
                            }
                            Some(AlvoHit::Master(_)) => { self.foco = Foco::Master; self.ajustar_foco(-0.03); }
                            _ => { self.scroll_y = self.scroll_y.saturating_add(3); }
                        }
                    }
                    Tela::Catalogo => {
                        let len = self.rack.lock().unwrap().pedais.len();
                        if self.cat_idx + 1 < len { self.cat_idx += 1; }
                    }
                    Tela::Log => { self.log_scroll = self.log_scroll.saturating_sub(3); }
                }
            }
            _ => {}
        }
    }
}



