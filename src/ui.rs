use crate::audio::{self, Log, Motor};
use crate::rack::{self, Rack};
use eframe::egui::{self, Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Layout, Pos2, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, Vec2};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tela { Board, Catalogo, Log }

pub struct App {
    rack: Arc<Mutex<Rack>>,
    log: Log,
    motor: Option<Motor>,
    entrada_sel: Option<String>,
    saida_sel: Option<String>,
    entradas: Vec<String>,
    saidas: Vec<String>,
    tela: Tela,
    toast: Option<(String, bool, Instant)>,
    vu: f32,
    inicio_gravacao: Option<Instant>,
    segundos_gravados: u64,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::from_rgb(0x12, 0x16, 0x1c);
        visuals.window_fill = Color32::from_rgb(0x1b, 0x21, 0x29);
        visuals.extreme_bg_color = Color32::from_rgb(0x0d, 0x11, 0x17);
        visuals.faint_bg_color = Color32::from_rgb(0x23, 0x2b, 0x35);
        visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(0x23, 0x2b, 0x35);
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(0x29, 0x33, 0x40);
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(0x37, 0x45, 0x55);
        visuals.widgets.active.bg_fill = Color32::from_rgb(0x45, 0x55, 0x68);
        visuals.override_text_color = Some(Color32::from_rgb(0xec, 0xf0, 0xf6));
        visuals.selection.bg_fill = Color32::from_rgb(0xc8, 0x8a, 0x2a);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(6);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(6);
        visuals.widgets.active.corner_radius = CornerRadius::same(6);
        cc.egui_ctx.set_visuals(visuals);
        cc.egui_ctx.style_mut(|style| {
            style.spacing.item_spacing = Vec2::new(10.0, 10.0);
            style.spacing.button_padding = Vec2::new(12.0, 8.0);
            style.spacing.interact_size.y = 32.0;
            style.text_styles.insert(egui::TextStyle::Body, FontId::proportional(14.0));
            style.text_styles.insert(egui::TextStyle::Button, FontId::proportional(13.0));
            style.text_styles.insert(egui::TextStyle::Heading, FontId::proportional(26.0));
        });

        let estado = rack::carregar_estado();
        let mut r = Rack::novo(48_000.0);
        r.restaurar(&estado);
        let rack = Arc::new(Mutex::new(r));
        let log: Log = Arc::new(Mutex::new(Vec::new()));
        let disp = audio::listar();
        Self {
            entrada_sel: estado.entrada.clone(),
            saida_sel: estado.saida.clone(),
            rack,
            log,
            motor: None,
            entradas: disp.entradas,
            saidas: disp.saidas,
            tela: Tela::Board,
            toast: None,
            vu: 0.0,
            inicio_gravacao: None,
            segundos_gravados: 0,
        }
    }

    fn avisar(&mut self, msg: impl Into<String>, erro: bool) {
        self.toast = Some((msg.into(), erro, Instant::now()));
    }

    fn tick(&mut self) {
        if let Some((_, _, t)) = &self.toast {
            if t.elapsed().as_secs() > 3 { self.toast = None; }
        }
        if let Ok(mut r) = self.rack.try_lock() {
            let pico = r.pico;
            r.pico = 0.0;
            self.vu = (self.vu * 0.85).max(pico);
        } else {
            self.vu *= 0.85;
        }
    }

    fn salvar_estado(&self) {
        let mut estado = self.rack.lock().unwrap().estado();
        estado.entrada = self.entrada_sel.clone();
        estado.saida = self.saida_sel.clone();
        let _ = rack::salvar_estado(&estado);
    }

    fn alternar_audio(&mut self) {
        if self.motor.is_some() {
            self.motor = None;
            self.avisar("Áudio desligado.", false);
            return;
        }
        let (Some(e), Some(s)) = (&self.entrada_sel, &self.saida_sel) else {
            self.avisar("Escolha a entrada e a saída antes de ligar o áudio.", true);
            return;
        };
        match audio::iniciar(self.rack.clone(), e, s, self.log.clone()) {
            Ok(m) => { self.motor = Some(m); self.avisar("Áudio ligado.", false); }
            Err(err) => { audio::log(&self.log, format!("Falha ao iniciar áudio: {err}")); self.avisar(format!("Erro ao iniciar áudio: {err}"), true); }
        }
    }

    fn alternar_gravacao(&mut self) {
        let mut r = self.rack.lock().unwrap();
        if r.gravando {
            r.gravando = false;
            if let Some(t0) = self.inicio_gravacao.take() { self.segundos_gravados += t0.elapsed().as_secs(); }
            drop(r);
            self.avisar("Gravação pausada.", false);
        } else {
            r.gravando = true;
            drop(r);
            if self.inicio_gravacao.is_none() { self.inicio_gravacao = Some(Instant::now()); }
            self.avisar("Gravando... (clique em SALVAR para finalizar)", false);
        }
    }

    fn parar_gravacao(&mut self) {
        let (amostras, fs) = {
            let mut r = self.rack.lock().unwrap();
            if !r.gravando && r.gravacao.is_empty() { drop(r); self.avisar("Nada para salvar.", true); return; }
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

    fn segundos_gravacao(&self) -> u64 {
        let base = self.segundos_gravados;
        if let Some(t0) = self.inicio_gravacao { base + t0.elapsed().as_secs() } else { base }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.tick();
        ctx.request_repaint_after(std::time::Duration::from_millis(33));

        egui::TopBottomPanel::top("topo").frame(egui::Frame::new().fill(Color32::from_rgb(0x19, 0x20, 0x29)).inner_margin(egui::Margin::symmetric(16, 10)).stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x34, 0x40, 0x50)))).show(ctx, |ui| {
            self.topo(ui);
        });

        egui::TopBottomPanel::bottom("rodape").frame(egui::Frame::new().fill(Color32::from_rgb(0x15, 0x1b, 0x23)).inner_margin(egui::Margin::symmetric(16, 6))).show(ctx, |ui| {
            self.rodape(ui);
        });

        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::from_rgb(0x12, 0x16, 0x1c)).inner_margin(egui::Margin::same(12))).show(ctx, |ui| {
            match self.tela {
                Tela::Board => self.tela_board(ui),
                Tela::Catalogo => self.tela_catalogo(ui),
                Tela::Log => self.tela_log(ui),
            }
        });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        {
            let mut r = self.rack.lock().unwrap();
            if r.gravando { r.gravando = false; }
            if !r.gravacao.is_empty() {
                let fs = r.fs as u32;
                let amostras = std::mem::take(&mut r.gravacao);
                let _ = audio::salvar_wav(&amostras, fs);
            }
        }
        self.motor = None;
        self.salvar_estado();
    }
}

impl App {
    fn topo(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            ui.label(RichText::new("musicfx").size(22.0).strong().color(Color32::from_rgb(0xff, 0xc8, 0x6a)));
            ui.label(RichText::new("GUITAR STUDIO").size(11.0).color(Color32::from_rgb(0xa2, 0xaf, 0xbf)));

            ui.separator();
            let tab = |ui: &mut Ui, label: &str, ativo: bool| -> Response {
                let (bg, fg) = if ativo { (Color32::from_rgb(0xc8, 0x8a, 0x2a), Color32::from_rgb(0x1a, 0x14, 0x0c)) } else { (Color32::from_rgb(0x29, 0x33, 0x40), Color32::from_rgb(0xd8, 0xcc, 0xb8)) };
                ui.add(egui::Button::new(RichText::new(label).color(fg).strong()).fill(bg).corner_radius(CornerRadius::same(6)))
            };
            if tab(ui, "Pedalboard", self.tela == Tela::Board).clicked() { self.tela = Tela::Board; }
            if tab(ui, "Catálogo", self.tela == Tela::Catalogo).clicked() { self.tela = Tela::Catalogo; }
            if tab(ui, "Diagnóstico", self.tela == Tela::Log).clicked() { self.tela = Tela::Log; }

        });
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            ui.label(RichText::new("IN").small().color(Color32::from_rgb(0xa2, 0xaf, 0xbf)));
            let entrada_atual = self.entrada_sel.clone().unwrap_or_else(|| "(nenhuma)".into());
            egui::ComboBox::from_id_salt("entrada").selected_text(truncar(&entrada_atual, 28)).width(180.0).show_ui(ui, |ui| {
                let mut mudou = None;
                for nome in &self.entradas.clone() {
                    if ui.selectable_label(self.entrada_sel.as_ref() == Some(nome), nome).clicked() { mudou = Some(nome.clone()); }
                }
                if let Some(n) = mudou { self.entrada_sel = Some(n); self.salvar_estado(); if self.motor.is_some() { self.motor = None; self.alternar_audio(); } }
            });

            ui.label(RichText::new("OUT").small().color(Color32::from_rgb(0xa2, 0xaf, 0xbf)));
            let saida_atual = self.saida_sel.clone().unwrap_or_else(|| "(nenhuma)".into());
            egui::ComboBox::from_id_salt("saida").selected_text(truncar(&saida_atual, 28)).width(180.0).show_ui(ui, |ui| {
                let mut mudou = None;
                for nome in &self.saidas.clone() {
                    if ui.selectable_label(self.saida_sel.as_ref() == Some(nome), nome).clicked() { mudou = Some(nome.clone()); }
                }
                if let Some(n) = mudou { self.saida_sel = Some(n); self.salvar_estado(); if self.motor.is_some() { self.motor = None; self.alternar_audio(); } }
            });

            if ui.small_button("↻").on_hover_text("Recarregar dispositivos").clicked() {
                let d = audio::listar();
                self.entradas = d.entradas;
                self.saidas = d.saidas;
            }

            ui.separator();

        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            // Master
            ui.label(RichText::new("MASTER").small().strong().color(Color32::from_rgb(0xa2, 0xaf, 0xbf)));
            let mut vol = self.rack.lock().unwrap().volume;
            let slider = egui::Slider::new(&mut vol, 0.0..=1.0).show_value(false).custom_formatter(|v, _| format!("{}%", (v * 100.0).round() as i32));
            if ui.add_sized([120.0, 18.0], slider).changed() {
                self.rack.lock().unwrap().volume = vol;
            }
            ui.label(RichText::new(format!("{}%", (vol * 100.0).round() as i32)).small().color(Color32::from_rgb(0xec, 0xf0, 0xf6)));

            // VU
            vu_meter(ui, self.vu);

            ui.separator();

            // Power
            let ligado = self.motor.is_some();
            let (pbg, pfg, ptxt) = if ligado { (Color32::from_rgb(0x6a, 0x4a, 0x12), Color32::from_rgb(0xff, 0xe0, 0x90), "● AUDIO ON") } else { (Color32::from_rgb(0x29, 0x33, 0x40), Color32::from_rgb(0x9a, 0x8f, 0x7d), "○ AUDIO OFF") };
            if ui.add(egui::Button::new(RichText::new(ptxt).color(pfg).strong()).fill(pbg).corner_radius(CornerRadius::same(6))).clicked() {
                self.alternar_audio();
            }

            // REC
            let (gravando, tem_grav) = { let r = self.rack.lock().unwrap(); (r.gravando, !r.gravacao.is_empty()) };
            let segs = self.segundos_gravacao();
            let rec_label = format!("● REC {:02}:{:02}", segs / 60, segs % 60);
            let (rbg, rfg) = if gravando { (Color32::from_rgb(0x7a, 0x1a, 0x14), Color32::from_rgb(0xff, 0xc8, 0xc0)) } else if tem_grav { (Color32::from_rgb(0x4a, 0x2a, 0x10), Color32::from_rgb(0xff, 0xd0, 0x90)) } else { (Color32::from_rgb(0x29, 0x33, 0x40), Color32::from_rgb(0x9a, 0x8f, 0x7d)) };
            if ui.add(egui::Button::new(RichText::new(rec_label).color(rfg).strong()).fill(rbg).corner_radius(CornerRadius::same(6))).clicked() {
                self.alternar_gravacao();
            }
            if (gravando || tem_grav) && ui.add(egui::Button::new(RichText::new("■ SALVAR").color(Color32::from_rgb(0xec, 0xf0, 0xf6))).fill(Color32::from_rgb(0x3a, 0x2a, 0x24)).corner_radius(CornerRadius::same(6))).clicked() {
                self.parar_gravacao();
            }
        });
    }

    fn rodape(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if let Some((ref msg, erro, _)) = self.toast {
                let cor = if erro { Color32::from_rgb(0xff, 0x6a, 0x5a) } else { Color32::from_rgb(0xff, 0xc8, 0x6a) };
                ui.label(RichText::new(msg).color(cor).strong());
            } else {
                ui.label(RichText::new("Arraste o knob para girar · scroll para ajuste fino · clique no footswitch para ligar/desligar · < > move na cadeia").small().color(Color32::from_rgb(0xa2, 0xaf, 0xbf)));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let fs = self.rack.lock().unwrap().fs as u32;
                ui.label(RichText::new(format!("{} Hz", fs)).small().color(Color32::from_rgb(0xa2, 0xaf, 0xbf)));
            });
        });
    }
}

fn truncar(s: &str, max: usize) -> String {
    if s.chars().count() <= max { s.to_string() } else { let mut o: String = s.chars().take(max.saturating_sub(1)).collect(); o.push('…'); o }
}

fn vu_meter(ui: &mut Ui, nivel: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(90.0, 14.0), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, CornerRadius::same(3), Color32::from_rgb(0x1c, 0x24, 0x2e));
    let n = nivel.clamp(0.0, 1.0);
    let w = rect.width() * n;
    if w > 1.0 {
        let fill = Rect::from_min_size(rect.min, Vec2::new(w, rect.height()));
        // gradient-ish by segments
        let green = Color32::from_rgb(0x5a, 0xc8, 0x4a);
        let amber = Color32::from_rgb(0xff, 0xb0, 0x20);
        let red = Color32::from_rgb(0xff, 0x4a, 0x30);
        let color = if n > 0.85 { red } else if n > 0.65 { amber } else { green };
        p.rect_filled(fill, CornerRadius::same(3), color);
    }
    p.rect_stroke(rect, CornerRadius::same(3), Stroke::new(1.0_f32, Color32::from_rgb(0x4a, 0x42, 0x38)), StrokeKind::Inside);
}

#[derive(Clone, Copy)]
struct Skin {
    corpo: Color32,
    texto: Color32,
    knob: Color32,
    ponteiro: Color32,
    led: Color32,
    accent: Color32,
    sigla: &'static str,
    layout: LayoutKind,
}

#[derive(Clone, Copy, PartialEq)]
enum LayoutKind { Boss, Ts, Stomp, Round, Wah }

fn rgb(r: u8, g: u8, b: u8) -> Color32 { Color32::from_rgb(r, g, b) }

fn skin_de(id: &str) -> Skin {
    match id {
        "boss_ds1" => Skin { corpo: rgb(0xf2,0x6a,0x1b), texto: rgb(0x14,0x14,0x14), knob: rgb(0x1a,0x1a,0x1a), ponteiro: rgb(0xf4,0xf4,0xf4), led: rgb(0xff,0x2a,0x1a), accent: rgb(0x14,0x14,0x14), sigla: "DS-1", layout: LayoutKind::Boss },
        "boss_bd2" => Skin { corpo: rgb(0x1d,0x64,0xc8), texto: rgb(0xf2,0xf2,0xf2), knob: rgb(0x1a,0x1a,0x1a), ponteiro: rgb(0xf4,0xf4,0xf4), led: rgb(0xff,0x2a,0x1a), accent: rgb(0xf2,0xf2,0xf2), sigla: "BD-2", layout: LayoutKind::Boss },
        "boss_ce5" => Skin { corpo: rgb(0x8c,0xc8,0xe6), texto: rgb(0x14,0x14,0x14), knob: rgb(0x1a,0x1a,0x1a), ponteiro: rgb(0xf4,0xf4,0xf4), led: rgb(0xff,0x2a,0x1a), accent: rgb(0x14,0x14,0x14), sigla: "CE-5", layout: LayoutKind::Boss },
        "boss_dd3" => Skin { corpo: rgb(0xec,0xeb,0xe4), texto: rgb(0x14,0x14,0x14), knob: rgb(0x1a,0x1a,0x1a), ponteiro: rgb(0xf4,0xf4,0xf4), led: rgb(0xff,0x2a,0x1a), accent: rgb(0x14,0x14,0x14), sigla: "DD-3", layout: LayoutKind::Boss },
        "boss_rv6" => Skin { corpo: rgb(0x1a,0x25,0x52), texto: rgb(0xe9,0xe9,0xe9), knob: rgb(0x1a,0x1a,0x1a), ponteiro: rgb(0xf4,0xf4,0xf4), led: rgb(0xff,0x2a,0x1a), accent: rgb(0xe9,0xe9,0xe9), sigla: "RV-6", layout: LayoutKind::Boss },
        "boss_ns2" => Skin { corpo: rgb(0xec,0xeb,0xe4), texto: rgb(0x14,0x14,0x14), knob: rgb(0x1a,0x1a,0x1a), ponteiro: rgb(0xf4,0xf4,0xf4), led: rgb(0xff,0x2a,0x1a), accent: rgb(0x14,0x14,0x14), sigla: "NS-2", layout: LayoutKind::Boss },
        "boss_tr2" => Skin { corpo: rgb(0x1f,0x7a,0x57), texto: rgb(0xf2,0xf2,0xf2), knob: rgb(0x1a,0x1a,0x1a), ponteiro: rgb(0xf4,0xf4,0xf4), led: rgb(0xff,0x2a,0x1a), accent: rgb(0xf2,0xf2,0xf2), sigla: "TR-2", layout: LayoutKind::Boss },
        "ibanez_ts808" => Skin { corpo: rgb(0x3f,0x8f,0x3a), texto: rgb(0xf1,0xf1,0xe6), knob: rgb(0x1a,0x1a,0x1a), ponteiro: rgb(0xf4,0xf4,0xf4), led: rgb(0xff,0x2a,0x1a), accent: rgb(0xf1,0xf1,0xe6), sigla: "TS808", layout: LayoutKind::Ts },
        "klon_centaur" => Skin { corpo: rgb(0xc8,0xa6,0x4b), texto: rgb(0x1b,0x14,0x08), knob: rgb(0x18,0x12,0x0e), ponteiro: rgb(0xf4,0xf4,0xf4), led: rgb(0xff,0x2a,0x1a), accent: rgb(0x7a,0x1a,0x10), sigla: "KLON", layout: LayoutKind::Stomp },
        "ehx_big_muff" => Skin { corpo: rgb(0xc6,0xc9,0xcd), texto: rgb(0x12,0x12,0x12), knob: rgb(0x1a,0x1a,0x1a), ponteiro: rgb(0xf4,0xf4,0xf4), led: rgb(0xff,0x2a,0x1a), accent: rgb(0xc8,0x10,0x2e), sigla: "MUFF", layout: LayoutKind::Stomp },
        "proco_rat" => Skin { corpo: rgb(0x16,0x16,0x16), texto: rgb(0xf2,0xf2,0xf2), knob: rgb(0x3a,0x3a,0x3a), ponteiro: rgb(0xf4,0xf4,0xf4), led: rgb(0xff,0x2a,0x1a), accent: rgb(0xf2,0xf2,0xf2), sigla: "RAT", layout: LayoutKind::Stomp },
        "mxr_phase90" => Skin { corpo: rgb(0xf2,0x7a,0x1a), texto: rgb(0x14,0x14,0x14), knob: rgb(0x1a,0x1a,0x1a), ponteiro: rgb(0xf4,0xf4,0xf4), led: rgb(0xff,0x2a,0x1a), accent: rgb(0x14,0x14,0x14), sigla: "PH90", layout: LayoutKind::Stomp },
        "mxr_dyna_comp" => Skin { corpo: rgb(0xc4,0x16,0x1c), texto: rgb(0xf6,0xf6,0xf6), knob: rgb(0x1a,0x1a,0x1a), ponteiro: rgb(0xf4,0xf4,0xf4), led: rgb(0xff,0x2a,0x1a), accent: rgb(0xf6,0xf6,0xf6), sigla: "DYNA", layout: LayoutKind::Stomp },
        "dallas_fuzz_face" => Skin { corpo: rgb(0xc3,0x14,0x1e), texto: rgb(0xf6,0xf0,0xe4), knob: rgb(0x1a,0x1a,0x1a), ponteiro: rgb(0xf4,0xf4,0xf4), led: rgb(0xff,0x2a,0x1a), accent: rgb(0xf6,0xf0,0xe4), sigla: "FUZZ", layout: LayoutKind::Round },
        "dunlop_cry_baby" => Skin { corpo: rgb(0x14,0x14,0x14), texto: rgb(0xe8,0xe8,0xe8), knob: rgb(0x30,0x30,0x30), ponteiro: rgb(0xf4,0xf4,0xf4), led: rgb(0xff,0x2a,0x1a), accent: rgb(0xe8,0xe8,0xe8), sigla: "WAH", layout: LayoutKind::Wah },
        _ => Skin { corpo: rgb(0x55,0x55,0x55), texto: rgb(0xf0,0xf0,0xf0), knob: rgb(0x1a,0x1a,0x1a), ponteiro: rgb(0xf4,0xf4,0xf4), led: rgb(0xff,0x2a,0x1a), accent: rgb(0xf0,0xf0,0xf0), sigla: "FX", layout: LayoutKind::Stomp },
    }
}

fn escurecer(c: Color32, f: f32) -> Color32 {
    Color32::from_rgb((c.r() as f32 * f) as u8, (c.g() as f32 * f) as u8, (c.b() as f32 * f) as u8)
}
fn clarear(c: Color32, f: f32) -> Color32 {
    Color32::from_rgb((c.r() as f32 + (255.0 - c.r() as f32) * f) as u8, (c.g() as f32 + (255.0 - c.g() as f32) * f) as u8, (c.b() as f32 + (255.0 - c.b() as f32) * f) as u8)
}

impl App {
    fn tela_board(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.heading("Seu pedalboard");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("+ Adicionar pedais").clicked() { self.tela = Tela::Catalogo; }
            });
        });
        ui.label(RichText::new("Seu timbre, do primeiro pedal ao amplificador.").color(rgb(162, 175, 191)));
        ui.add_space(6.0);
        egui::Frame::new()
            .fill(rgb(25, 32, 41))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(12)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(RichText::new("CADEIA DE SINAL").small().strong().color(rgb(162, 175, 191)));
                self.cadeia(ui);
            });
        ui.add_space(14.0);

        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            // Pedais
            let mut acoes: Vec<Acao> = Vec::new();
            let snapshot = {
                let r = self.rack.lock().unwrap();
                r.pedais.iter().enumerate().map(|(i, s)| {
                    (i, s.id().to_string(), s.ativo, s.no_board, s.efeito.info().marca, s.efeito.info().modelo, s.efeito.info().controles.iter().map(|c| (c.rotulo.to_string(), c.opcoes.map(|o| o.iter().map(|x| x.to_string()).collect::<Vec<_>>()), s.efeito.get(match s.efeito.info().controles.iter().position(|cc| std::ptr::eq(cc, c)) { Some(x)=>x, None=>0 }))).collect::<Vec<_>>(), s.efeito.params().to_vec())
                }).collect::<Vec<_>>()
            };
            // A forma acima ficou ruim para pegar valores por índice; vamos fazer de forma mais simples.
            drop(snapshot);

            let info_pedais: Vec<PedalUi> = {
                let r = self.rack.lock().unwrap();
                r.pedais.iter().enumerate().filter(|(_, s)| s.no_board).map(|(slot_idx, s)| {
                    let info = s.efeito.info();
                    let controles = info.controles.iter().enumerate().map(|(ci, c)| ControleUi {
                        idx: ci,
                        rotulo: c.rotulo.to_string(),
                        opcoes: c.opcoes.map(|o| o.iter().map(|x| x.to_string()).collect()),
                        valor: s.efeito.get(ci),
                    }).collect();
                    PedalUi {
                        slot_idx,
                        id: s.id().to_string(),
                        ativo: s.ativo,
                        marca: info.marca.to_string(),
                        modelo: info.modelo.to_string(),
                        controles,
                    }
                }).collect()
            };

            let largura_disponivel = ui.available_width();
            let gap = 18.0f32;
            let cols = ((largura_disponivel + gap) / (224.0 + gap)).floor().max(1.0);
            let card_w = ((largura_disponivel - gap * (cols - 1.0)) / cols).min(280.0);
            if info_pedais.is_empty() {
                ui.add_space(20.0);
                ui.label(RichText::new("Comece pelo seu primeiro pedal.").size(20.0).strong());
                if ui.button("Abrir catálogo").clicked() { self.tela = Tela::Catalogo; }
                ui.add_space(20.0);
            }

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
                for p in &info_pedais {
                    let resp = pedal_card(ui, p, card_w);
                    if let Some(a) = resp { acoes.push(a); }
                }
            });

            ui.add_space(18.0);

            ui.label(RichText::new("AMPLIFICADOR").small().strong().color(rgb(162, 175, 191)));
            ui.add_space(4.0);
            // Amp
            let amp_ui = {
                let r = self.rack.lock().unwrap();
                let s = &r.amp;
                let info = s.efeito.info();
                let controles = info.controles.iter().enumerate().map(|(ci, c)| ControleUi {
                    idx: ci,
                    rotulo: c.rotulo.to_string(),
                    opcoes: c.opcoes.map(|o| o.iter().map(|x| x.to_string()).collect()),
                    valor: s.efeito.get(ci),
                }).collect();
                PedalUi { slot_idx: usize::MAX, id: s.id().to_string(), ativo: s.ativo, marca: info.marca.to_string(), modelo: info.modelo.to_string(), controles }
            };
            if let Some(a) = amp_card(ui, &amp_ui, largura_disponivel.min(1100.0)) {
                acoes.push(a);
            }

            // aplicar ações
            if !acoes.is_empty() {
                let mut r = self.rack.lock().unwrap();
                for a in acoes {
                    match a {
                        Acao::TogglePedal(i) => { if let Some(s) = r.pedais.get_mut(i) { s.ativo = !s.ativo; } }
                        Acao::ToggleAmp => { r.amp.ativo = !r.amp.ativo; }
                        Acao::SetPedal(i, ci, v) => { if let Some(s) = r.pedais.get_mut(i) { s.efeito.set(ci, v); } }
                        Acao::SetAmp(ci, v) => { r.amp.efeito.set(ci, v); }
                        Acao::MoverPedal(i, delta) => { let _ = r.mover(i, delta); }
                    }
                }
            }
        });
    }

    fn cadeia(&mut self, ui: &mut Ui) {
        let (itens, amp_ativo) = {
            let r = self.rack.lock().unwrap();
            let itens: Vec<(usize, String, bool, String)> = r.pedais.iter().enumerate().filter(|(_, s)| s.no_board).map(|(i, s)| {
                let sk = skin_de(s.id());
                (i, sk.sigla.to_string(), s.ativo, s.id().to_string())
            }).collect();
            (itens, r.amp.ativo)
        };
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            badge(ui, "GTR", Color32::from_rgb(0xec, 0xf0, 0xf6), Color32::from_rgb(0x29, 0x33, 0x40), true);
            seta(ui);
            for (_i, sigla, ativo, id) in &itens {
                let sk = skin_de(id);
                let (bg, fg) = if *ativo { (sk.corpo, if claro(sk.corpo) { rgb(0x14,0x14,0x14) } else { rgb(0xf5,0xf5,0xf5) }) } else { (rgb(0x2a,0x25,0x20), rgb(0xa2, 0xaf, 0xbf)) };
                badge(ui, sigla, fg, bg, *ativo);
                seta(ui);
            }
            let (bg, fg) = if amp_ativo { (rgb(0xd9,0xb6,0x5e), rgb(0x1a,0x14,0x08)) } else { (rgb(0x2a,0x25,0x20), rgb(0xa2, 0xaf, 0xbf)) };
            badge(ui, "AMP", fg, bg, amp_ativo);
        });
    }
}

fn claro(c: Color32) -> bool { (0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32) > 140.0 }

fn badge(ui: &mut Ui, text: &str, fg: Color32, bg: Color32, _ativo: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new((text.chars().count() as f32) * 8.0 + 16.0, 22.0), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, CornerRadius::same(5), bg);
    p.text(rect.center(), Align2::CENTER_CENTER, text, FontId::proportional(11.5), fg);
}
fn seta(ui: &mut Ui) {
    ui.label(RichText::new("→").color(Color32::from_rgb(0x6a, 0x62, 0x56)));
}

#[derive(Clone)]
struct ControleUi {
    idx: usize,
    rotulo: String,
    opcoes: Option<Vec<String>>,
    valor: f32,
}
#[derive(Clone)]
struct PedalUi {
    slot_idx: usize,
    id: String,
    ativo: bool,
    marca: String,
    modelo: String,
    controles: Vec<ControleUi>,
}

enum Acao {
    TogglePedal(usize),
    ToggleAmp,
    SetPedal(usize, usize, f32),
    SetAmp(usize, f32),
    MoverPedal(usize, isize),
}

fn knob_control(ui: &mut Ui, label: &str, valor: f32, opcoes: Option<&[String]>, cor_knob: Color32, cor_ponteiro: Color32, cor_texto: Color32, _cor_fundo: Color32) -> Option<f32> {
    let desired = Vec2::new(58.0, 74.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click_and_drag());
    let p = ui.painter_at(rect);

    let center = Pos2::new(rect.center().x, rect.min.y + 22.0);
    let radius = 18.0f32;

    // knob body
    p.circle_filled(center + Vec2::new(0.0, 2.0), radius + 1.0, Color32::from_black_alpha(60));
    p.circle_filled(center, radius, cor_knob);
    p.circle_stroke(center, radius, Stroke::new(1.0_f32, clarear(cor_knob, 0.25)));
    p.circle_filled(center, radius - 5.0, escurecer(cor_knob, 0.85));
    p.circle_stroke(center, radius - 5.0, Stroke::new(1.0_f32, clarear(cor_knob, 0.15)));

    // pointer
    let frac = if let Some(ops) = opcoes {
        if ops.len() <= 1 { 0.0 } else { (valor.round().clamp(0.0, (ops.len() - 1) as f32)) / (ops.len() - 1) as f32 }
    } else { valor.clamp(0.0, 1.0) };
    let angle = std::f32::consts::PI * 0.75 + frac * std::f32::consts::PI * 1.5; // 135deg to 405deg
    let dir = Vec2::new(angle.cos(), angle.sin());
    let p1 = center + dir * 5.0;
    let p2 = center + dir * (radius - 4.0);
    p.line_segment([p1, p2], Stroke::new(2.5_f32, cor_ponteiro));
    p.circle_filled(p2, 2.0, cor_ponteiro);

    // min/max ticks
    for tick in 0..=10 {
        let t = tick as f32 / 10.0;
        let a = std::f32::consts::PI * 0.75 + t * std::f32::consts::PI * 1.5;
        let d = Vec2::new(a.cos(), a.sin());
        p.line_segment([center + d * (radius + 2.0), center + d * (radius + 5.0)], Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(cor_texto.r(), cor_texto.g(), cor_texto.b(), 120)));
    }

    // label
    p.text(Pos2::new(rect.center().x, rect.min.y + 48.0), Align2::CENTER_TOP, label, FontId::proportional(10.5), cor_texto);

    // value text
    let vtxt = if let Some(ops) = opcoes {
        let i = (valor.round() as usize).min(ops.len().saturating_sub(1));
        ops[i].clone()
    } else {
        format!("{:.0}", frac * 10.0)
    };
    p.text(Pos2::new(rect.center().x, rect.min.y + 61.0), Align2::CENTER_TOP, vtxt, FontId::proportional(9.0), Color32::from_rgba_unmultiplied(cor_texto.r(), cor_texto.g(), cor_texto.b(), 160));

    let mut novo = valor;
    let mut mudou = false;
    if resp.dragged() {
        let delta = -resp.drag_delta().y * 0.005;
        if let Some(ops) = opcoes {
            // drag acumulado por passos
            if resp.drag_delta().y.abs() > 0.0 {
                // usa mudança total mais simples: passo quando arrasta o suficiente
            }
            let _step = if resp.drag_delta().y < -2.0 { 0.1 } else if resp.drag_delta().y > 2.0 { -0.1 } else { 0.0 };
            // melhor: acumulado
            let d = -resp.drag_delta().y * 0.02;
            novo = (valor + d).clamp(0.0, (ops.len() - 1) as f32);
        } else {
            novo = (valor + delta).clamp(0.0, 1.0);
        }
        mudou = (novo - valor).abs() > 0.0001;
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll.abs() > 0.0 {
            if let Some(ops) = opcoes {
                let step = if scroll > 0.0 { 1.0 } else { -1.0 };
                novo = (valor + step).clamp(0.0, (ops.len() - 1) as f32);
            } else {
                novo = (valor + scroll * 0.002).clamp(0.0, 1.0);
            }
            mudou = (novo - valor).abs() > 0.0001;
        }
    }

    if mudou { Some(novo) } else { None }
}

fn pedal_card(ui: &mut Ui, p: &PedalUi, w: f32) -> Option<Acao> {
    let sk = skin_de(&p.id);
    let h = if sk.layout == LayoutKind::Wah { 340.0 } else { 320.0 };
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let painter = ui.painter_at(rect);

    // shadow
    painter.rect_filled(rect.translate(Vec2::new(3.0, 4.0)), CornerRadius::same(14), Color32::from_black_alpha(50));

    // body
    let body = rect;
    painter.rect_filled(body, CornerRadius::same(14), sk.corpo);
    // top highlight
    let hi = Rect::from_min_max(body.min, Pos2::new(body.max.x, body.min.y + 28.0));
    painter.rect_filled(hi, CornerRadius { nw: 14, ne: 14, sw: 0, se: 0 }, Color32::from_white_alpha(18));
    // border
    painter.rect_stroke(body, CornerRadius::same(14), Stroke::new(1.0_f32, escurecer(sk.corpo, 0.55)), StrokeKind::Inside);
    painter.rect_stroke(body.shrink(2.0), CornerRadius::same(12), Stroke::new(1.0_f32, Color32::from_white_alpha(25)), StrokeKind::Inside);

    let mut acao: Option<Acao> = None;

    // header: brand / model
    let brand_y = body.min.y + 12.0;
    painter.text(Pos2::new(body.center().x, brand_y), Align2::CENTER_TOP, &p.marca, FontId::proportional(10.0), Color32::from_rgba_unmultiplied(sk.texto.r(), sk.texto.g(), sk.texto.b(), 180));
    painter.text(Pos2::new(body.center().x, brand_y + 14.0), Align2::CENTER_TOP, truncar(&p.modelo, 24), FontId::proportional(14.0), sk.texto);

    // LED
    let led_center = Pos2::new(body.min.x + 18.0, body.min.y + 22.0);
    let led_color = if p.ativo { sk.led } else { Color32::from_rgb(0x3b, 0x14, 0x14) };
    if p.ativo {
        painter.circle_filled(led_center, 7.0, Color32::from_rgba_unmultiplied(sk.led.r(), sk.led.g(), sk.led.b(), 60));
    }
    painter.circle_filled(led_center, 4.5, led_color);
    painter.circle_stroke(led_center, 4.5, Stroke::new(1.0_f32, Color32::from_black_alpha(120)));

    // knobs area
    let knobs_y = body.min.y + 58.0;
    let knob_count = p.controles.len();
    if knob_count > 0 {
        let knob_w = 58.0;
        let cols = ((w - 28.0) / knob_w).floor().max(1.0) as usize;
        for (i, c) in p.controles.iter().enumerate() {
            let row = i / cols;
            let in_row = (knob_count - row * cols).min(cols);
            let start_x = body.center().x - in_row as f32 * knob_w / 2.0;
            let krect = Rect::from_min_size(Pos2::new(start_x + (i % cols) as f32 * knob_w, knobs_y + row as f32 * 80.0), Vec2::new(knob_w, 74.0));
            let mut child = ui.new_child(egui::UiBuilder::new().id_salt((&p.id, p.slot_idx, c.idx)).max_rect(krect).layout(egui::Layout::top_down(Align::Center)));
            let r = knob_control(&mut child, &c.rotulo, c.valor, c.opcoes.as_deref(), sk.knob, sk.ponteiro, sk.texto, sk.corpo);
            if let Some(nv) = r {
                if p.slot_idx == usize::MAX { acao = Some(Acao::SetAmp(c.idx, nv)); } else { acao = Some(Acao::SetPedal(p.slot_idx, c.idx, nv)); }
            }
        }
    }

    // type badge / art
    let art_y = body.max.y - 100.0;
    painter.text(Pos2::new(body.center().x, art_y), Align2::CENTER_TOP, sk.sigla, FontId::proportional(20.0), Color32::from_rgba_unmultiplied(sk.accent.r(), sk.accent.g(), sk.accent.b(), 70));

    // footswitch
    let sw_rect = Rect::from_center_size(Pos2::new(body.center().x, body.max.y - 38.0), Vec2::new(w - 36.0, 44.0));
    let sw_resp = ui.interact(sw_rect, ui.id().with(("sw", &p.id, p.slot_idx)), Sense::click());
    let sw_hover = sw_resp.hovered();
    let sw_bg = if p.ativo { escurecer(sk.corpo, 0.35) } else { escurecer(sk.corpo, 0.55) };
    let sw_bg = if sw_hover { clarear(sw_bg, 0.08) } else { sw_bg };
    painter.rect_filled(sw_rect, CornerRadius::same(8), sw_bg);
    painter.rect_stroke(sw_rect, CornerRadius::same(8), Stroke::new(1.0_f32, Color32::from_white_alpha(30)), StrokeKind::Inside);
    // screw dots
    for dx in [-1.0, 1.0] {
        for dy in [-1.0, 1.0] {
            let c = Pos2::new(sw_rect.center().x + dx * (sw_rect.width()/2.0 - 10.0), sw_rect.center().y + dy * (sw_rect.height()/2.0 - 8.0));
            painter.circle_filled(c, 2.0, Color32::from_rgba_unmultiplied(200,200,200,70));
        }
    }
    // label on switch
    let sw_label = if p.ativo { "ON" } else { "BYPASS" };
    painter.text(sw_rect.center(), Align2::CENTER_CENTER, sw_label, FontId::proportional(11.0), Color32::from_rgba_unmultiplied(sk.texto.r(), sk.texto.g(), sk.texto.b(), 170));
    if sw_resp.clicked() {
        acao = Some(if p.slot_idx == usize::MAX { Acao::ToggleAmp } else { Acao::TogglePedal(p.slot_idx) });
    }
    if sw_resp.hovered() { ui.ctx().set_cursor_icon(CursorIcon::PointingHand); }

    // move buttons for pedals
    if p.slot_idx != usize::MAX {
        let left_r = Rect::from_center_size(Pos2::new(body.min.x + 16.0, body.max.y - 10.0), Vec2::new(22.0, 16.0));
        let right_r = Rect::from_center_size(Pos2::new(body.max.x - 16.0, body.max.y - 10.0), Vec2::new(22.0, 16.0));
        let lresp = ui.interact(left_r, ui.id().with(("mvL", p.slot_idx)), Sense::click());
        let rresp = ui.interact(right_r, ui.id().with(("mvR", p.slot_idx)), Sense::click());
        painter.text(left_r.center(), Align2::CENTER_CENTER, "◀", FontId::proportional(10.0), if lresp.hovered() { sk.texto } else { Color32::from_rgba_unmultiplied(sk.texto.r(), sk.texto.g(), sk.texto.b(), 90) });
        painter.text(right_r.center(), Align2::CENTER_CENTER, "▶", FontId::proportional(10.0), if rresp.hovered() { sk.texto } else { Color32::from_rgba_unmultiplied(sk.texto.r(), sk.texto.g(), sk.texto.b(), 90) });
        if lresp.clicked() { acao = Some(Acao::MoverPedal(p.slot_idx, -1)); }
        if rresp.clicked() { acao = Some(Acao::MoverPedal(p.slot_idx, 1)); }
    }

    acao
}

fn amp_card(ui: &mut Ui, p: &PedalUi, w: f32) -> Option<Acao> {
    let h = 150.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let painter = ui.painter_at(rect);

    // shadow
    painter.rect_filled(rect.translate(Vec2::new(3.0, 4.0)), CornerRadius::same(10), Color32::from_black_alpha(50));

    // tolex body
    let tolex = Color32::from_rgb(0x14, 0x12, 0x10);
    painter.rect_filled(rect, CornerRadius::same(10), tolex);
    painter.rect_stroke(rect, CornerRadius::same(10), Stroke::new(1.0_f32, Color32::from_rgb(0x34, 0x40, 0x50)), StrokeKind::Inside);

    // gold panel
    let panel = Rect::from_min_max(Pos2::new(rect.min.x + 10.0, rect.min.y + 34.0), Pos2::new(rect.max.x - 10.0, rect.max.y - 18.0));
    let gold = Color32::from_rgb(0xd9, 0xb6, 0x5e);
    painter.rect_filled(panel, CornerRadius::same(4), gold);
    painter.rect_stroke(panel, CornerRadius::same(4), Stroke::new(1.0_f32, Color32::from_rgb(0xa8, 0x86, 0x3a)), StrokeKind::Inside);

    // logo
    painter.text(Pos2::new(rect.center().x, rect.min.y + 8.0), Align2::CENTER_TOP, "Marshall", FontId::proportional(20.0), Color32::from_rgb(0xf4, 0xef, 0xe2));
    painter.text(Pos2::new(rect.min.x + 22.0, panel.min.y + 10.0), Align2::LEFT_TOP, "SUPER LEAD", FontId::proportional(12.0), Color32::from_rgb(0x1a, 0x14, 0x08));
    painter.text(Pos2::new(rect.min.x + 22.0, panel.min.y + 26.0), Align2::LEFT_TOP, "1959 · 100W", FontId::proportional(10.0), Color32::from_rgb(0x4a, 0x3a, 0x1a));

    // knobs
    let mut acao: Option<Acao> = None;
    let knob_w = 60.0;
    let total_w = p.controles.len() as f32 * knob_w;
    let start_x = panel.center().x - total_w / 2.0 + 20.0;
    for (i, c) in p.controles.iter().enumerate() {
        let krect = Rect::from_min_size(Pos2::new(start_x + i as f32 * knob_w, panel.min.y + 8.0), Vec2::new(knob_w, 74.0));
        let mut child = ui.new_child(egui::UiBuilder::new().id_salt((&p.id, p.slot_idx, c.idx)).max_rect(krect).layout(egui::Layout::top_down(Align::Center)));
        let r = knob_control(&mut child, &c.rotulo, c.valor, c.opcoes.as_deref(), Color32::from_rgb(0x1a,0x1a,0x1a), Color32::from_rgb(0xd9,0xb6,0x5e), Color32::from_rgb(0x1a,0x14,0x08), gold);
        if let Some(nv) = r { acao = Some(Acao::SetAmp(c.idx, nv)); }
    }

    // power/jewel lamp
    let lamp = Pos2::new(rect.max.x - 60.0, panel.min.y + 28.0);
    let lamp_color = if p.ativo { Color32::from_rgb(0xff, 0x3b, 0x1f) } else { Color32::from_rgb(0x4a, 0x1a, 0x12) };
    if p.ativo { painter.circle_filled(lamp, 10.0, Color32::from_rgba_unmultiplied(255, 60, 30, 50)); }
    painter.circle_filled(lamp, 6.0, lamp_color);
    painter.circle_stroke(lamp, 6.0, Stroke::new(1.0_f32, Color32::from_rgb(0x80,0x70,0x50)));
    painter.text(Pos2::new(rect.max.x - 60.0, panel.min.y + 42.0), Align2::CENTER_TOP, if p.ativo { "ON" } else { "OFF" }, FontId::proportional(9.0), Color32::from_rgb(0x1a,0x14,0x08));

    let sw_rect = Rect::from_center_size(Pos2::new(rect.max.x - 60.0, panel.min.y + 72.0), Vec2::new(54.0, 24.0));
    let sw_resp = ui.interact(sw_rect, ui.id().with("amp_power"), Sense::click());
    let bg = if p.ativo { Color32::from_rgb(0x3a, 0x2a, 0x18) } else { Color32::from_rgb(0x2a, 0x22, 0x18) };
    painter.rect_filled(sw_rect, CornerRadius::same(4), bg);
    painter.text(sw_rect.center(), Align2::CENTER_CENTER, "POWER", FontId::proportional(9.5), Color32::from_rgb(0xf0,0xe6,0xd8));
    if sw_resp.clicked() { acao = Some(Acao::ToggleAmp); }
    if sw_resp.hovered() { ui.ctx().set_cursor_icon(CursorIcon::PointingHand); }

    // bottom grille
    let grille = Rect::from_min_max(Pos2::new(rect.min.x + 10.0, rect.max.y - 16.0), Pos2::new(rect.max.x - 10.0, rect.max.y - 6.0));
    painter.rect_filled(grille, CornerRadius::same(2), Color32::from_rgb(0x1b, 0x21, 0x29));
    // lines
    let mut x = grille.min.x + 4.0;
    while x < grille.max.x - 2.0 {
        painter.line_segment([Pos2::new(x, grille.min.y + 2.0), Pos2::new(x, grille.max.y - 2.0)], Stroke::new(1.0_f32, Color32::from_rgb(0x2a, 0x25, 0x20)));
        x += 6.0;
    }

    acao
}

impl App {
    fn tela_catalogo(&mut self, ui: &mut Ui) {
        ui.heading(RichText::new("Catálogo").color(Color32::from_rgb(0xec, 0xf0, 0xf6)));
        ui.label(RichText::new("Clique para colocar ou tirar um pedal do board.").color(Color32::from_rgb(0xa2, 0xaf, 0xbf)));
        ui.add_space(8.0);

        let mut toggle: Option<usize> = None;
        let itens: Vec<(usize, String, String, String, String, bool, u16, String)> = {
            let r = self.rack.lock().unwrap();
            r.pedais.iter().enumerate().map(|(i, s)| {
                let info = s.efeito.info();
                (i, info.marca.to_string(), info.modelo.to_string(), info.tipo.to_string(), info.descricao.to_string(), s.no_board, info.ano, s.id().to_string())
            }).collect()
        };

        egui::ScrollArea::vertical().auto_shrink([false,false]).show(ui, |ui| {
            for (i, marca, modelo, tipo, desc, no_board, ano, id) in &itens {
                let sk = skin_de(id);
                let frame = egui::Frame::new().fill(Color32::from_rgb(0x1c, 0x24, 0x2e)).corner_radius(CornerRadius::same(8)).inner_margin(egui::Margin::symmetric(12, 10)).stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x34, 0x40, 0x50)));
                frame.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        // color swatch
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(10.0, 36.0), Sense::hover());
                        ui.painter().rect_filled(rect, CornerRadius::same(3), sk.corpo);

                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("{} {}", marca, modelo)).strong().color(Color32::from_rgb(0xec, 0xf0, 0xf6)));
                                ui.label(RichText::new(format!("({})", ano)).small().color(Color32::from_rgb(0xa2, 0xaf, 0xbf)));
                                ui.label(RichText::new(tipo).small().color(Color32::from_rgb(0xc8,0x8a,0x2a)));
                            });
                            ui.label(RichText::new(desc).small().color(Color32::from_rgb(0xb6, 0xc2, 0xd1)));
                        });

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let label = if *no_board { "No board ✓" } else { "Adicionar" };
                            let bg = if *no_board { Color32::from_rgb(0x3a, 0x5a, 0x2a) } else { Color32::from_rgb(0x29, 0x33, 0x40) };
                            if ui.add(egui::Button::new(RichText::new(label).color(Color32::from_rgb(0xec, 0xf0, 0xf6))).fill(bg).corner_radius(CornerRadius::same(6))).clicked() {
                                toggle = Some(*i);
                            }
                        });
                    });
                });
                ui.add_space(6.0);
            }
        });

        if let Some(i) = toggle {
            let mut r = self.rack.lock().unwrap();
            if let Some(s) = r.pedais.get_mut(i) {
                s.no_board = !s.no_board;
                if !s.no_board { s.ativo = false; }
            }
        }
    }

    fn tela_log(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.heading(RichText::new("Log do motor de áudio").color(Color32::from_rgb(0xec, 0xf0, 0xf6)));
            if ui.small_button("Limpar").clicked() {
                if let Ok(mut l) = self.log.lock() { l.clear(); }
            }
        });
        ui.add_space(6.0);
        let linhas = self.log.lock().map(|v| v.clone()).unwrap_or_default();
        egui::ScrollArea::vertical().auto_shrink([false,false]).stick_to_bottom(true).show(ui, |ui| {
            if linhas.is_empty() {
                ui.label(RichText::new("(nenhuma mensagem ainda)").color(Color32::from_rgb(0xa2, 0xaf, 0xbf)));
            } else {
                for l in &linhas {
                    ui.label(RichText::new(l).monospace().color(Color32::from_rgb(0xd8,0xd0,0xc0)));
                }
            }
        });
    }
}




