//! Desenho da interface no terminal com ratatui: rack superior, cadeia de
//! sinal, gabinetes dos pedais com visual fiel aos reais, cabeçote Marshall,
//! catálogo, log e seletor de dispositivos.

use super::skins::{
    claro, escurecer, skin_de, Layout, Skin, AMBAR, BORDA_RACK, FUNDO_BOARD, FUNDO_RACK,
    LED_APAGADO, TEXTO_CREME, TEXTO_DIM,
};
use super::{App, EquipAlvo, Foco, Hitbox, Tela, AlvoHit};
use crate::pedais::{Controle, Efeito};
use crate::rack::Rack;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::Frame;

const PONTEIROS: &[char] = &['↙', '←', '↖', '↑', '↗', '→', '↘'];

fn ponteiro(fracao: f32) -> char {
    let idx = (fracao.clamp(0.0, 1.0) * (PONTEIROS.len() - 1) as f32).round() as usize;
    PONTEIROS[idx]
}

fn fracao_controle(eq: &dyn Efeito, idx: usize) -> f32 {
    let c = &eq.info().controles[idx];
    let v = eq.get(idx);
    match c.opcoes {
        Some(op) if op.len() > 1 => (v / (op.len() - 1) as f32).clamp(0.0, 1.0),
        Some(_) => 0.0,
        None => v.clamp(0.0, 1.0),
    }
}

/// Superfície com recorte automático para suportar rolagem vertical sem cortes fora dos limites.
struct TelaRecortada<'a> {
    buf: &'a mut Buffer,
    clip: Rect,
}

impl<'a> TelaRecortada<'a> {
    fn nova(buf: &'a mut Buffer, clip: Rect) -> Self {
        let area = buf.area;
        Self { buf, clip: clip.intersection(area) }
    }

    fn preencher(&mut self, x: i32, y: i32, w: u16, h: u16, bg: Color) {
        let x0 = x.max(self.clip.x as i32);
        let y0 = y.max(self.clip.y as i32);
        let x1 = (x + w as i32).min(self.clip.right() as i32);
        let y1 = (y + h as i32).min(self.clip.bottom() as i32);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let st = Style::default().bg(bg);
        for py in y0..y1 {
            for px in x0..x1 {
                if let Some(cell) = self.buf.cell_mut((px as u16, py as u16)) {
                    cell.set_char(' ').set_style(st);
                }
            }
        }
    }

    fn texto(&mut self, x: i32, y: i32, s: &str, style: Style) {
        if y < self.clip.y as i32 || y >= self.clip.bottom() as i32 {
            return;
        }
        let mut cx = x;
        for ch in s.chars() {
            if cx >= self.clip.right() as i32 {
                break;
            }
            if cx >= self.clip.x as i32 {
                if let Some(cell) = self.buf.cell_mut((cx as u16, y as u16)) {
                    let mut tmp = [0u8; 4];
                    cell.set_symbol(ch.encode_utf8(&mut tmp)).set_style(style);
                }
            }
            cx += 1;
        }
    }

    fn centralizar(&mut self, x: i32, y: i32, w: u16, s: &str, style: Style) {
        let len = s.chars().count() as i32;
        let pad = ((w as i32 - len).max(0)) / 2;
        let recorte: String = s.chars().take(w as usize).collect();
        self.texto(x + pad, y, &recorte, style);
    }

    fn ret_visivel(&self, x: i32, y: i32, w: u16, h: u16) -> Option<Rect> {
        let x0 = x.max(self.clip.x as i32);
        let y0 = y.max(self.clip.y as i32);
        let x1 = (x + w as i32).min(self.clip.right() as i32);
        let y1 = (y + h as i32).min(self.clip.bottom() as i32);
        if x0 < x1 && y0 < y1 {
            Some(Rect::new(x0 as u16, y0 as u16, (x1 - x0) as u16, (y1 - y0) as u16))
        } else {
            None
        }
    }
}

pub fn desenhar(f: &mut Frame, app: &mut App, rack: &Rack) {
    app.hitboxes.clear();
    let area = f.area();
    if area.width < 20 || area.height < 10 {
        return;
    }

    let buf = f.buffer_mut();
    // Fundo geral escuro do pedalboard.
    for y in area.y..area.bottom() {
        for x in area.x..area.right() {
            if let Some(c) = buf.cell_mut((x, y)) {
                c.set_char(' ').set_bg(FUNDO_BOARD);
            }
        }
    }

    let mut t = TelaRecortada::nova(buf, area);

    // 1) Rack superior (3 linhas)
    let rack_h = 3u16;
    desenhar_rack(&mut t, Rect::new(area.x, area.y, area.width, rack_h), app, rack);

    // 2) Barra de abas / cadeia de sinal (1 linha)
    let cadeia_y = area.y + rack_h;
    if app.tela == Tela::Board {
        desenhar_cadeia(&mut t, Rect::new(area.x, cadeia_y, area.width, 1), app, rack);
    } else {
        desenhar_subtitulo(&mut t, Rect::new(area.x, cadeia_y, area.width, 1), app);
    }

    // 3) Conteúdo principal
    let rodape_h = 1u16;
    let body_y = cadeia_y + 1;
    let body_h = area.height.saturating_sub(rack_h + 1 + rodape_h);
    let body_rect = Rect::new(area.x, body_y, area.width, body_h);

    match app.tela {
        Tela::Board => desenhar_board(&mut t, body_rect, app, rack),
        Tela::Catalogo => desenhar_catalogo(&mut t, body_rect, app, rack),
        Tela::Log => desenhar_log(&mut t, body_rect, app),
    }

    // 4) Rodapé
    let rodape_rect = Rect::new(area.x, area.bottom().saturating_sub(1), area.width, 1);
    desenhar_rodape(&mut t, rodape_rect, app);

    // 5) Modal de seleção de dispositivo (se aberto)
    if app.modal.is_some() {
        desenhar_modal(&mut t, area, app);
    }
}

fn desenhar_rack(t: &mut TelaRecortada, rect: Rect, app: &mut App, rack: &Rack) {
    t.preencher(rect.x as i32, rect.y as i32, rect.width, rect.height, FUNDO_RACK);
    let borda = Style::default().fg(BORDA_RACK).bg(FUNDO_RACK);
    let linha_borda: String = "─".repeat(rect.width as usize);
    t.texto(rect.x as i32, rect.y as i32 + 2, &linha_borda, borda);

    // Logo musicfx + abas na linha 0
    t.texto(
        rect.x as i32 + 1,
        rect.y as i32,
        "musicfx",
        Style::default().fg(AMBAR).bg(FUNDO_RACK).add_modifier(Modifier::BOLD),
    );
    t.texto(
        rect.x as i32 + 9,
        rect.y as i32,
        &format!("{} Hz", rack.fs as u32),
        Style::default().fg(TEXTO_DIM).bg(FUNDO_RACK),
    );

    // Abas [F1 Board] [F2 Catálogo] [F3 Log]
    let mut tab_x = rect.x as i32 + 20;
    for (tela, rotulo) in [
        (Tela::Board, "F1 Board"),
        (Tela::Catalogo, "F2 Catálogo"),
        (Tela::Log, "F3 Log"),
    ] {
        let ativo = app.tela == tela;
        let label = format!(" {rotulo} ");
        let len = label.chars().count() as u16;
        let st = if ativo {
            Style::default().fg(FUNDO_BOARD).bg(AMBAR).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(TEXTO_CREME).bg(Color::Rgb(0x2d, 0x27, 0x20))
        };
        t.texto(tab_x, rect.y as i32, &label, st);
        if let Some(r) = t.ret_visivel(tab_x, rect.y as i32, len, 1) {
            app.hitboxes.push(Hitbox { rect: r, alvo: AlvoHit::Tab(tela) });
        }
        tab_x += len as i32 + 1;
    }

    // Linha 1: INPUT, OUTPUT, MASTER + VU, POWER, REC
    let y1 = rect.y as i32 + 1;
    let mut cx = rect.x as i32 + 1;
    let max_x = rect.right() as i32 - 1;

    // INPUT
    let in_nome = app.entrada_sel.as_deref().unwrap_or("(nenhum)");
    let in_lbl = format!(" IN: {} ", truncar(in_nome, 18));
    let in_w = in_lbl.chars().count() as u16;
    if cx + in_w as i32 <= max_x {
        t.texto(
            cx,
            y1,
            &in_lbl,
            Style::default().fg(TEXTO_CREME).bg(Color::Rgb(0x2b, 0x26, 0x20)),
        );
        if let Some(r) = t.ret_visivel(cx, y1, in_w, 1) {
            app.hitboxes.push(Hitbox { rect: r, alvo: AlvoHit::Entrada });
        }
        cx += in_w as i32 + 1;
    }

    // OUTPUT
    let out_nome = app.saida_sel.as_deref().unwrap_or("(nenhum)");
    let out_lbl = format!(" OUT: {} ", truncar(out_nome, 18));
    let out_w = out_lbl.chars().count() as u16;
    if cx + out_w as i32 <= max_x {
        t.texto(
            cx,
            y1,
            &out_lbl,
            Style::default().fg(TEXTO_CREME).bg(Color::Rgb(0x2b, 0x26, 0x20)),
        );
        if let Some(r) = t.ret_visivel(cx, y1, out_w, 1) {
            app.hitboxes.push(Hitbox { rect: r, alvo: AlvoHit::Saida });
        }
        cx += out_w as i32 + 2;
    }

    // MASTER fader + VU
    let fader_w = 20i32;
    if cx + 8 + fader_w + 10 <= max_x {
        let fader_foco = matches!(app.foco, Foco::Master);
        t.texto(
            cx,
            y1,
            "MASTER ",
            Style::default()
                .fg(if fader_foco { AMBAR } else { TEXTO_DIM })
                .bg(FUNDO_RACK)
                .add_modifier(Modifier::BOLD),
        );
        cx += 7;
        let trilho = 14usize;
        let pos = (rack.volume.clamp(0.0, 1.0) * (trilho - 1) as f32).round() as usize;
        if let Some(r) = t.ret_visivel(cx, y1, trilho as u16 + 2, 1) {
            app.hitboxes.push(Hitbox { rect: r, alvo: AlvoHit::Master(r) });
        }
        t.texto(cx, y1, "▕", Style::default().fg(BORDA_RACK).bg(FUNDO_RACK));
        for i in 0..trilho {
            let (ch, fg) = if i == pos {
                ("█", if fader_foco { Color::Rgb(0xff, 0xd1, 0x66) } else { TEXTO_CREME })
            } else if i < pos {
                ("━", Color::Rgb(0xe8, 0xa3, 0x3d))
            } else {
                ("─", Color::Rgb(0x5a, 0x53, 0x48))
            };
            t.texto(cx + 1 + i as i32, y1, ch, Style::default().fg(fg).bg(FUNDO_RACK));
        }
        t.texto(cx + 1 + trilho as i32, y1, "▏", Style::default().fg(BORDA_RACK).bg(FUNDO_RACK));
        t.texto(
            cx + 2 + trilho as i32,
            y1,
            &format!("{:3}%", (rack.volume * 100.0).round() as u8),
            Style::default().fg(TEXTO_CREME).bg(FUNDO_RACK),
        );
        cx += trilho as i32 + 7;

        // Medidor VU (6 blocos)
        let vu_w = 6usize;
        let nivel = (app.vu_pico.clamp(0.0, 1.0) * vu_w as f32).round() as usize;
        for i in 0..vu_w {
            let cor = if i >= nivel {
                Color::Rgb(0x2f, 0x2a, 0x24)
            } else if i >= vu_w - 1 {
                Color::Rgb(0xff, 0x3b, 0x1f)
            } else if i >= vu_w - 2 {
                AMBAR
            } else {
                Color::Rgb(0x4a, 0xb8, 0x48)
            };
            t.texto(cx + i as i32, y1, "▮", Style::default().fg(cor).bg(FUNDO_RACK));
        }
    }

    // Lado direito: POWER + REC + STOP
    let mut rx = rect.right() as i32 - 1;

    // Botão STOP (quando há gravação)
    let tem_gravacao = rack.gravando || !rack.gravacao.is_empty();
    let stop_lbl = if tem_gravacao { " ■ SALVAR " } else { " ■ STOP " };
    let stop_w = stop_lbl.chars().count() as u16;
    rx -= stop_w as i32;
    if rx > rect.x as i32 + 10 {
        let st = if tem_gravacao {
            Style::default().fg(TEXTO_CREME).bg(Color::Rgb(0x4a, 0x28, 0x20)).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(TEXTO_DIM).bg(Color::Rgb(0x28, 0x24, 0x1f))
        };
        t.texto(rx, y1, stop_lbl, st);
        if let Some(r) = t.ret_visivel(rx, y1, stop_w, 1) {
            app.hitboxes.push(Hitbox { rect: r, alvo: AlvoHit::PararGravacao });
        }
        rx -= 1;
    }

    // Botão REC + timer
    let segs = app.segundos_gravacao();
    let rec_txt = format!(" ● REC {:02}:{:02} ", segs / 60, segs % 60);
    let rec_w = rec_txt.chars().count() as u16;
    rx -= rec_w as i32;
    if rx > rect.x as i32 + 10 {
        let bg = if rack.gravando {
            Color::Rgb(0x5a, 0x14, 0x10)
        } else {
            Color::Rgb(0x28, 0x24, 0x1f)
        };
        let fg = if rack.gravando {
            Color::Rgb(0xff, 0x3b, 0x1f)
        } else if !rack.gravacao.is_empty() {
            AMBAR
        } else {
            TEXTO_DIM
        };
        t.texto(rx, y1, " ● ", Style::default().fg(fg).bg(bg).add_modifier(Modifier::BOLD));
        t.texto(
            rx + 3,
            y1,
            &format!("REC {:02}:{:02} ", segs / 60, segs % 60),
            Style::default().fg(TEXTO_CREME).bg(bg),
        );
        if let Some(r) = t.ret_visivel(rx, y1, rec_w, 1) {
            app.hitboxes.push(Hitbox { rect: r, alvo: AlvoHit::Gravador });
        }
        rx -= 1;
    }

    // Botão POWER
    let ligado = app.motor.is_some();
    let pwr_txt = if ligado { " ◆ AUDIO ON " } else { " ◆ AUDIO OFF " };
    let pwr_w = pwr_txt.chars().count() as u16;
    rx -= pwr_w as i32;
    if rx > rect.x as i32 + 10 {
        let bg = if ligado {
            Color::Rgb(0x3a, 0x2d, 0x12)
        } else {
            Color::Rgb(0x28, 0x24, 0x1f)
        };
        t.texto(
            rx,
            y1,
            " ◆ ",
            Style::default()
                .fg(if ligado { AMBAR } else { Color::Rgb(0x5a, 0x45, 0x20) })
                .bg(bg)
                .add_modifier(Modifier::BOLD),
        );
        t.texto(
            rx + 3,
            y1,
            if ligado { "AUDIO ON " } else { "AUDIO OFF " },
            Style::default()
                .fg(if ligado { TEXTO_CREME } else { TEXTO_DIM })
                .bg(bg)
                .add_modifier(Modifier::BOLD),
        );
        if let Some(r) = t.ret_visivel(rx, y1, pwr_w, 1) {
            app.hitboxes.push(Hitbox { rect: r, alvo: AlvoHit::Power });
        }
    }
}

fn desenhar_cadeia(t: &mut TelaRecortada, rect: Rect, app: &mut App, rack: &Rack) {
    let bg = Color::Rgb(0x1b, 0x17, 0x13);
    t.preencher(rect.x as i32, rect.y as i32, rect.width, 1, bg);
    let mut cx = rect.x as i32 + 1;
    let y = rect.y as i32;

    t.texto(cx, y, "GTR", Style::default().fg(TEXTO_CREME).bg(bg).add_modifier(Modifier::BOLD));
    cx += 3;

    for (idx, slot) in rack.pedais.iter().enumerate() {
        if !slot.no_board {
            continue;
        }
        if cx + 6 >= rect.right() as i32 {
            break;
        }
        t.texto(cx, y, "──", Style::default().fg(Color::Rgb(0x5a, 0x53, 0x48)).bg(bg));
        cx += 2;
        let skin = skin_de(slot.id());
        let badge = format!(" {} ", skin.sigla);
        let w = badge.chars().count() as u16;
        let st = if slot.ativo {
            let fg = if claro(skin.corpo) { Color::Rgb(0x11, 0x11, 0x11) } else { Color::Rgb(0xf6, 0xf6, 0xf6) };
            Style::default().fg(fg).bg(skin.corpo).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(TEXTO_DIM).bg(Color::Rgb(0x28, 0x23, 0x1d))
        };
        t.texto(cx, y, &badge, st);
        if let Some(r) = t.ret_visivel(cx, y, w, 1) {
            app.hitboxes.push(Hitbox { rect: r, alvo: AlvoHit::CadeiaPedal(idx) });
        }
        cx += w as i32;
    }

    if cx + 8 < rect.right() as i32 {
        t.texto(cx, y, "──", Style::default().fg(Color::Rgb(0x5a, 0x53, 0x48)).bg(bg));
        cx += 2;
        let skin = skin_de(rack.amp.id());
        let badge = format!(" {} ", skin.sigla);
        let w = badge.chars().count() as u16;
        let st = if rack.amp.ativo {
            Style::default().fg(Color::Rgb(0x1a, 0x14, 0x08)).bg(skin.corpo).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(TEXTO_DIM).bg(Color::Rgb(0x28, 0x23, 0x1d))
        };
        t.texto(cx, y, &badge, st);
        if let Some(r) = t.ret_visivel(cx, y, w, 1) {
            app.hitboxes.push(Hitbox { rect: r, alvo: AlvoHit::CadeiaAmp });
        }
    }
}

fn desenhar_subtitulo(t: &mut TelaRecortada, rect: Rect, app: &App) {
    let bg = Color::Rgb(0x1b, 0x17, 0x13);
    t.preencher(rect.x as i32, rect.y as i32, rect.width, 1, bg);
    let txt = match app.tela {
        Tela::Catalogo => "CATÁLOGO  [Espaço/Enter/Clique] Põe ou tira do pedalboard  [↑/↓] Navegar",
        Tela::Log => "LOG DO MOTOR DE ÁUDIO  [↑/↓/Scroll] Rolar",
        Tela::Board => "",
    };
    t.texto(rect.x as i32 + 1, rect.y as i32, txt, Style::default().fg(TEXTO_CREME).bg(bg));
}

fn desenhar_board(t: &mut TelaRecortada, rect: Rect, app: &mut App, rack: &Rack) {
    let mut clipped = TelaRecortada::nova(t.buf, rect);
    let scroll = app.scroll_y as i32;

    // Organiza os pedais visíveis em linhas de largura responsiva.
    let visiveis: Vec<usize> = rack
        .pedais
        .iter()
        .enumerate()
        .filter(|(_, s)| s.no_board)
        .map(|(i, _)| i)
        .collect();

    let pad_x = 2u16;
    let gap_x = 2u16;
    let disp_w = rect.width.saturating_sub(pad_x * 2).max(20);

    let mut linhas: Vec<Vec<(usize, u16)>> = Vec::new();
    let mut linha_atual: Vec<(usize, u16)> = Vec::new();
    let mut x_usado = 0u16;
    for idx in visiveis {
        let w = skin_de(rack.pedais[idx].id()).largura.max(18);
        let extra = if linha_atual.is_empty() { w } else { gap_x + w };
        if !linha_atual.is_empty() && x_usado + extra > disp_w {
            linhas.push(std::mem::take(&mut linha_atual));
            x_usado = 0;
        }
        x_usado += if linha_atual.is_empty() { w } else { gap_x + w };
        linha_atual.push((idx, w));
    }
    if !linha_atual.is_empty() {
        linhas.push(linha_atual);
    }

    let pedal_h = 16i32;
    let row_gap = 1i32;
    let amp_h = 9i32;
    let total_h = (linhas.len() as i32) * (pedal_h + row_gap) + amp_h + 2;
    let max_scroll = (total_h - rect.height as i32).max(0) as u16;
    if app.scroll_y > max_scroll {
        app.scroll_y = max_scroll;
    }

    let mut cur_y = rect.y as i32 + 1 - scroll;
    for row in &linhas {
        let row_w: u16 = row.iter().map(|(_, w)| *w).sum::<u16>()
            + gap_x * (row.len().saturating_sub(1) as u16);
        let start_x = rect.x as i32 + ((rect.width.saturating_sub(row_w)) / 2) as i32;
        let mut cur_x = start_x;
        for &(slot_idx, w) in row {
            let slot = &rack.pedais[slot_idx];
            let skin = skin_de(slot.id());
            let ctrl_foco = match app.foco {
                Foco::Pedal { slot_idx: s, ctrl_idx } if s == slot_idx => Some(ctrl_idx),
                _ => None,
            };
            desenhar_pedal(
                &mut clipped,
                cur_x,
                cur_y,
                w,
                pedal_h as u16,
                slot_idx,
                &*slot.efeito,
                slot.ativo,
                skin,
                ctrl_foco,
                &mut app.hitboxes,
            );
            cur_x += w as i32 + gap_x as i32;
        }
        cur_y += pedal_h + row_gap;
    }

    // Cabeçote Marshall Plexi embaixo do board.
    let amp_w = rect.width.saturating_sub(4).clamp(60, 108);
    let amp_x = rect.x as i32 + ((rect.width.saturating_sub(amp_w)) / 2) as i32;
    let amp_foco = match app.foco {
        Foco::Amp { ctrl_idx } => Some(ctrl_idx),
        _ => None,
    };
    desenhar_amp(
        &mut clipped,
        amp_x,
        cur_y,
        amp_w,
        amp_h as u16,
        &*rack.amp.efeito,
        rack.amp.ativo,
        skin_de(rack.amp.id()),
        amp_foco,
        &mut app.hitboxes,
    );

    // Barra de rolagem discreta à direita se o conteúdo exceder a tela.
    if max_scroll > 0 && rect.height >= 4 {
        let sb_x = rect.right() as i32 - 1;
        let thumb_y = rect.y as i32
            + ((app.scroll_y as f32 / max_scroll as f32) * (rect.height - 1) as f32).round() as i32;
        for y in rect.y as i32..rect.bottom() as i32 {
            let ch = if y == thumb_y { "┃" } else { "│" };
            let fg = if y == thumb_y { AMBAR } else { Color::Rgb(0x3a, 0x33, 0x2b) };
            clipped.texto(sb_x, y, ch, Style::default().fg(fg).bg(FUNDO_BOARD));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn desenhar_pedal(
    t: &mut TelaRecortada,
    x: i32,
    y: i32,
    w: u16,
    h: u16,
    slot_idx: usize,
    eq: &dyn Efeito,
    ativo: bool,
    skin: &Skin,
    ctrl_foco: Option<usize>,
    hitboxes: &mut Vec<Hitbox>,
) {
    let equip = EquipAlvo::Pedal(slot_idx);
    let focado = ctrl_foco.is_some();

    match skin.layout {
        Layout::Round => {
            // Fuzz Face redondo com tampas em meia-blocos.
            tampa_redonda(t, x, y, w, 2, skin.corpo, true);
            t.preencher(x, y + 2, w, 9, skin.corpo);
            tampa_redonda(t, x, y + 11, w, 2, skin.corpo, false);

            // Olhos (knobs)
            desenhar_linha_knobs(t, x, y + 2, w, eq, &[0, 1], skin, equip, ctrl_foco, hitboxes);
            // LED central
            desenhar_led(t, x, y + 7, w, "", ativo, skin, true);
            // Nariz (footswitch)
            desenhar_stomp(t, x, y + 8, w, 2, ativo, skin, equip, hitboxes);
            // Boca (arte + rodapé)
            if let Some(a) = skin.arte.first() {
                let mut st = Style::default().fg(a.cor).bg(skin.corpo);
                if a.negrito {
                    st = st.add_modifier(Modifier::BOLD);
                }
                if a.italico {
                    st = st.add_modifier(Modifier::ITALIC);
                }
                t.centralizar(x, y + 10, w, a.texto, st);
            }
            t.centralizar(x, y + 11, w, skin.rodape, Style::default().fg(skin.texto).bg(skin.corpo));
        }
        Layout::Boss => {
            t.preencher(x, y, w, h - 1, skin.corpo);
            desenhar_led(t, x, y, w, "CHECK", ativo, skin, false);
            let idxs: Vec<usize> = (0..eq.info().controles.len()).collect();
            desenhar_linha_knobs(t, x, y + 1, w, eq, &idxs, skin, equip, ctrl_foco, hitboxes);

            // Dobradiça metálica
            let dob: String = "▁".repeat(w as usize);
            t.texto(x, y + 7, &dob, Style::default().fg(escurecer(skin.corpo, 0.65)).bg(skin.corpo));

            // Nome + modelo
            let (nome, modelo) = skin.nome_boss;
            let titulo = format!("{nome}  {modelo}");
            t.centralizar(
                x,
                y + 8,
                w,
                &titulo,
                Style::default().fg(skin.texto).bg(skin.corpo).add_modifier(Modifier::BOLD),
            );

            // Pad de borracha BOSS (5 linhas: y+9..y+14)
            desenhar_boss_pad(t, x, y + 9, w, 5, ativo, skin, equip, hitboxes);
        }
        Layout::Ts => {
            t.preencher(x, y, w, h - 1, skin.corpo);
            desenhar_led(t, x, y, w, "", ativo, skin, true);
            // TS808: DRIVE (0) e LEVEL (2) em cima, TONE (1) centralizado abaixo.
            desenhar_linha_knobs(t, x, y + 1, w, eq, &[0, 2], skin, equip, ctrl_foco, hitboxes);
            desenhar_linha_knobs(t, x, y + 6, w, eq, &[1], skin, equip, ctrl_foco, hitboxes);
            if let Some(a) = skin.arte.first() {
                t.centralizar(
                    x,
                    y + 11,
                    w,
                    a.texto,
                    Style::default().fg(a.cor).bg(skin.corpo),
                );
            }
            // Chapa retangular Ibanez TS808 (y+12..y+15)
            desenhar_ts_pad(t, x, y + 12, w, 3, skin, equip, hitboxes);
        }
        Layout::Wah => {
            t.preencher(x, y, w, h - 1, skin.corpo);
            t.centralizar(
                x,
                y,
                w,
                skin.rodape,
                Style::default().fg(skin.texto).bg(skin.corpo).add_modifier(Modifier::BOLD),
            );
            desenhar_treadle(t, x, y + 1, w, 10, eq, skin, equip, ctrl_foco == Some(0), hitboxes);
            desenhar_stomp(t, x, y + 11, w, 2, ativo, skin, equip, hitboxes);
            desenhar_led(t, x, y + 13, w, "TOE SWITCH", ativo, skin, false);
        }
        Layout::Stomp | Layout::Amp => {
            t.preencher(x, y, w, h - 1, skin.corpo);
            desenhar_led(t, x, y, w, "", ativo, skin, true);
            let idxs: Vec<usize> = (0..eq.info().controles.len()).collect();
            desenhar_linha_knobs(t, x, y + 1, w, eq, &idxs, skin, equip, ctrl_foco, hitboxes);
            let mut ay = y + 6;
            for a in skin.arte.iter().take(4) {
                let mut st = Style::default().fg(a.cor).bg(skin.corpo);
                if a.negrito {
                    st = st.add_modifier(Modifier::BOLD);
                }
                if a.italico {
                    st = st.add_modifier(Modifier::ITALIC);
                }
                t.centralizar(x, ay, w, a.texto, st);
                ay += 1;
            }
            desenhar_stomp(t, x, y + 10, w, 2, ativo, skin, equip, hitboxes);
            if !skin.rodape.is_empty() {
                t.centralizar(
                    x,
                    y + 13,
                    w,
                    skin.rodape,
                    Style::default().fg(skin.texto).bg(skin.corpo).add_modifier(Modifier::BOLD),
                );
            }
        }
    }

    // Faixa discreta embaixo do pedal (linha y + h - 1): indica foco e setas < > para mover na cadeia.
    let fy = y + h as i32 - 1;
    t.preencher(x, fy, w, 1, FUNDO_BOARD);
    if focado {
        let fg_acao = Style::default().fg(AMBAR).bg(FUNDO_BOARD).add_modifier(Modifier::BOLD);
        t.texto(x, fy, " ◄ ", fg_acao);
        if let Some(r) = t.ret_visivel(x, fy, 3, 1) {
            hitboxes.push(Hitbox { rect: r, alvo: AlvoHit::MoverPedal { slot_idx, delta: -1 } });
        }
        let estado_txt = if ativo { "● ON" } else { "○ BYP" };
        t.centralizar(
            x + 3,
            fy,
            w.saturating_sub(6),
            estado_txt,
            Style::default()
                .fg(if ativo { skin.led } else { TEXTO_DIM })
                .bg(FUNDO_BOARD)
                .add_modifier(Modifier::BOLD),
        );
        t.texto(x + w as i32 - 3, fy, " ► ", fg_acao);
        if let Some(r) = t.ret_visivel(x + w as i32 - 3, fy, 3, 1) {
            hitboxes.push(Hitbox { rect: r, alvo: AlvoHit::MoverPedal { slot_idx, delta: 1 } });
        }
    } else if ativo {
        t.centralizar(
            x,
            fy,
            w,
            "▔▔▔▔▔▔",
            Style::default().fg(escurecer(skin.corpo, 0.85)).bg(FUNDO_BOARD),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn desenhar_amp(
    t: &mut TelaRecortada,
    x: i32,
    y: i32,
    w: u16,
    _h: u16,
    eq: &dyn Efeito,
    ativo: bool,
    skin: &Skin,
    ctrl_foco: Option<usize>,
    hitboxes: &mut Vec<Hitbox>,
) {
    let tolex = Color::Rgb(0x12, 0x11, 0x10);
    let grade_bg = Color::Rgb(0x18, 0x15, 0x12);
    let grade_fg = Color::Rgb(0x2a, 0x24, 0x1d);

    // Topo tolex preto com logo Marshall branco
    t.preencher(x, y, w, 1, tolex);
    t.centralizar(
        x,
        y,
        w,
        "Marshall",
        Style::default()
            .fg(Color::Rgb(0xf4, 0xef, 0xe2))
            .bg(tolex)
            .add_modifier(Modifier::BOLD | Modifier::ITALIC),
    );

    // Painel dourado (5 linhas) com moldura tolex de 1 coluna nas laterais
    t.preencher(x, y + 1, 1, 6, tolex);
    t.preencher(x + w as i32 - 1, y + 1, 1, 6, tolex);
    let inner_x = x + 1;
    let inner_w = w.saturating_sub(2);
    t.preencher(inner_x, y + 1, inner_w, 5, skin.corpo);

    // Esquerda: modelo
    t.texto(
        inner_x + 1,
        y + 2,
        "SUPER LEAD",
        Style::default().fg(skin.texto).bg(skin.corpo).add_modifier(Modifier::BOLD),
    );
    t.texto(
        inner_x + 1,
        y + 3,
        "MODEL 1959",
        Style::default().fg(skin.texto).bg(skin.corpo),
    );
    t.texto(
        inner_x + 1,
        y + 4,
        "100W · PLEXI",
        Style::default().fg(escurecer(skin.texto, 0.7)).bg(skin.corpo),
    );

    // Centro: 6 knobs
    let knob_x = inner_x + 14;
    let knob_w = inner_w.saturating_sub(24);
    let idxs: Vec<usize> = (0..eq.info().controles.len()).collect();
    desenhar_linha_knobs(
        t,
        knob_x,
        y + 1,
        knob_w,
        eq,
        &idxs,
        skin,
        EquipAlvo::Amp,
        ctrl_foco,
        hitboxes,
    );

    // Direita: jewel lamp + chave POWER
    let pwr_x = inner_x + inner_w as i32 - 9;
    let lamp_fg = if ativo { skin.led } else { Color::Rgb(0x4a, 0x1a, 0x12) };
    t.texto(
        pwr_x,
        y + 2,
        " ◆ ",
        Style::default().fg(lamp_fg).bg(skin.corpo).add_modifier(Modifier::BOLD),
    );
    t.texto(
        pwr_x + 3,
        y + 2,
        if ativo { " ON " } else { " OFF" },
        Style::default()
            .fg(Color::Rgb(0xf0, 0xf0, 0xf0))
            .bg(Color::Rgb(0x15, 0x15, 0x15))
            .add_modifier(Modifier::BOLD),
    );
    t.texto(
        pwr_x + 1,
        y + 3,
        "POWER",
        Style::default().fg(skin.texto).bg(skin.corpo).add_modifier(Modifier::BOLD),
    );
    if let Some(r) = t.ret_visivel(pwr_x, y + 2, 8, 2) {
        hitboxes.push(Hitbox { rect: r, alvo: AlvoHit::Footswitch(EquipAlvo::Amp) });
    }

    // Tecido ortofônico (grade) embaixo
    t.preencher(inner_x, y + 6, inner_w, 2, grade_bg);
    let traco: String = "▒".repeat(inner_w as usize);
    t.texto(inner_x, y + 6, &traco, Style::default().fg(grade_fg).bg(grade_bg));
    t.texto(inner_x, y + 7, &traco, Style::default().fg(grade_fg).bg(grade_bg));
    t.preencher(x, y + 8, w, 1, tolex);
}

#[allow(clippy::too_many_arguments)]
fn desenhar_linha_knobs(
    t: &mut TelaRecortada,
    x: i32,
    y: i32,
    w: u16,
    eq: &dyn Efeito,
    idxs: &[usize],
    skin: &Skin,
    equip: EquipAlvo,
    ctrl_foco: Option<usize>,
    hitboxes: &mut Vec<Hitbox>,
) {
    if idxs.is_empty() {
        return;
    }
    let ctrls = eq.info().controles;
    let largs: Vec<u16> = idxs
        .iter()
        .map(|&i| (ctrls[i].rotulo.chars().count() as u16 + 1).max(6))
        .collect();
    let soma: u16 = largs.iter().sum();
    let sobra = w.saturating_sub(soma);
    let espaco = if idxs.len() > 1 { sobra / (idxs.len() as u16 + 1) } else { sobra / 2 };
    let mut kx = x + espaco as i32;
    let extra_inicial = if idxs.len() == 1 { 0 } else { (sobra - espaco * (idxs.len() as u16 + 1)) / 2 };
    kx += extra_inicial as i32;

    for (&idx, &kw) in idxs.iter().zip(largs.iter()) {
        let focado = ctrl_foco == Some(idx);
        desenhar_knob(t, kx, y, kw, eq, idx, &ctrls[idx], skin, equip, focado, hitboxes);
        kx += kw as i32 + espaco as i32;
    }
}

#[allow(clippy::too_many_arguments)]
fn desenhar_knob(
    t: &mut TelaRecortada,
    x: i32,
    y: i32,
    w: u16,
    eq: &dyn Efeito,
    ctrl_idx: usize,
    ctrl: &Controle,
    skin: &Skin,
    equip: EquipAlvo,
    focado: bool,
    hitboxes: &mut Vec<Hitbox>,
) {
    let frac = fracao_controle(eq, ctrl_idx);
    let ptr = ponteiro(frac);
    let borda = Style::default().fg(skin.knob).bg(skin.corpo);
    let cap = Style::default()
        .fg(if focado { skin.foco } else { skin.ponteiro })
        .bg(skin.knob)
        .add_modifier(Modifier::BOLD);

    let pad = (w.saturating_sub(5) / 2) as i32;
    t.texto(x + pad, y, " ▄▄▄ ", borda);
    t.texto(x + pad, y + 1, "▐", borda);
    t.texto(x + pad + 1, y + 1, &format!(" {ptr} "), cap);
    t.texto(x + pad + 4, y + 1, "▌", borda);
    t.texto(x + pad, y + 2, " ▀▀▀ ", borda);

    let rot_st = Style::default()
        .fg(if focado { skin.foco } else { skin.texto })
        .bg(skin.corpo)
        .add_modifier(Modifier::BOLD);
    t.centralizar(x, y + 3, w, ctrl.rotulo, rot_st);

    let info = if let Some(op) = ctrl.opcoes {
        let i = (eq.get(ctrl_idx).round() as usize).min(op.len().saturating_sub(1));
        op[i].to_string()
    } else if focado {
        format!("{:.1}", frac * 10.0)
    } else {
        String::new()
    };
    let mut info_st = Style::default().fg(if focado { skin.foco } else { skin.texto }).bg(skin.corpo);
    if !focado {
        info_st = info_st.add_modifier(Modifier::DIM);
    }
    t.centralizar(x, y + 4, w, &info, info_st);

    if let Some(r) = t.ret_visivel(x, y, w, 5) {
        hitboxes.push(Hitbox { rect: r, alvo: AlvoHit::Knob { equip, ctrl_idx } });
    }
}

#[allow(clippy::too_many_arguments)]
fn desenhar_treadle(
    t: &mut TelaRecortada,
    x: i32,
    y: i32,
    w: u16,
    h: u16,
    eq: &dyn Efeito,
    skin: &Skin,
    equip: EquipAlvo,
    focado: bool,
    hitboxes: &mut Vec<Hitbox>,
) {
    let frac = fracao_controle(eq, 0);
    let pos = ((1.0 - frac) * (h.saturating_sub(1) as f32)).round() as u16;
    let borracha = Style::default().fg(Color::Rgb(0x3a, 0x3a, 0x3a)).bg(Color::Rgb(0x20, 0x20, 0x20));
    let logo = Style::default()
        .fg(Color::Rgb(0xf2, 0xf2, 0xf2))
        .bg(Color::Rgb(0x20, 0x20, 0x20))
        .add_modifier(Modifier::BOLD | Modifier::ITALIC);
    let marca = Style::default()
        .fg(if focado { skin.foco } else { Color::Rgb(0xd8, 0xd8, 0xd8) })
        .bg(skin.corpo)
        .add_modifier(Modifier::BOLD);

    let meio = w.saturating_sub(4);
    t.preencher(x + 2, y, meio, h, Color::Rgb(0x20, 0x20, 0x20));
    for i in 0..h {
        let py = y + i as i32;
        if i == pos {
            t.texto(x, py, "▶", marca);
            t.texto(x + w as i32 - 1, py, "◀", marca);
        }
        if i + 2 == h {
            t.centralizar(x + 2, py, meio, "cry baby", logo);
        } else if i % 2 == 0 {
            let friso: String = "▬".repeat(meio.saturating_sub(2) as usize);
            t.centralizar(x + 2, py, meio, &friso, borracha);
        }
    }

    if let Some(r) = t.ret_visivel(x, y, w, h) {
        hitboxes.push(Hitbox { rect: r, alvo: AlvoHit::Treadle { equip, ctrl_idx: 0 } });
    }
}

fn desenhar_led(
    t: &mut TelaRecortada,
    x: i32,
    y: i32,
    w: u16,
    rotulo: &str,
    ativo: bool,
    skin: &Skin,
    centro: bool,
) {
    let fg = if ativo { skin.led } else { LED_APAGADO };
    let mut dot_st = Style::default().fg(fg).bg(skin.corpo);
    if ativo {
        dot_st = dot_st.add_modifier(Modifier::BOLD);
    }
    if centro && rotulo.is_empty() {
        t.centralizar(x, y, w, "●", dot_st);
    } else if rotulo.is_empty() {
        t.texto(x + 2, y, "●", dot_st);
    } else {
        let total = 2 + rotulo.chars().count() as u16;
        let sx = x + ((w.saturating_sub(total)) / 2) as i32;
        t.texto(sx, y, "●", dot_st);
        t.texto(
            sx + 2,
            y,
            rotulo,
            Style::default().fg(skin.texto).bg(skin.corpo).add_modifier(Modifier::DIM),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn desenhar_boss_pad(
    t: &mut TelaRecortada,
    x: i32,
    y: i32,
    w: u16,
    h: u16,
    _ativo: bool,
    skin: &Skin,
    equip: EquipAlvo,
    hitboxes: &mut Vec<Hitbox>,
) {
    let pad_bg = Color::Rgb(0x15, 0x15, 0x15);
    let borracha = Style::default().fg(Color::Rgb(0x2d, 0x2d, 0x2d)).bg(pad_bg);
    let logo = Style::default()
        .fg(Color::Rgb(0xe6, 0xe6, 0xe6))
        .bg(pad_bg)
        .add_modifier(Modifier::BOLD);
    let borda = Style::default().fg(pad_bg).bg(skin.corpo);

    let inner = w.saturating_sub(4) as usize;
    t.texto(x + 1, y, &format!("▗{}▖", "▄".repeat(inner)), borda);
    for i in 1..h - 1 {
        let py = y + i as i32;
        t.preencher(x + 1, py, w.saturating_sub(2), 1, pad_bg);
        if i == h - 2 {
            t.centralizar(x + 1, py, w.saturating_sub(2), "B O S S", logo);
        } else if i % 2 == 1 {
            let friso: String = "─".repeat(w.saturating_sub(6) as usize);
            t.centralizar(x + 1, py, w.saturating_sub(2), &friso, borracha);
        }
    }
    t.texto(x + 1, y + h as i32 - 1, &format!("▝{}▘", "▀".repeat(inner)), borda);

    if let Some(r) = t.ret_visivel(x + 1, y, w.saturating_sub(2), h) {
        hitboxes.push(Hitbox { rect: r, alvo: AlvoHit::Footswitch(equip) });
    }
}

#[allow(clippy::too_many_arguments)]
fn desenhar_ts_pad(
    t: &mut TelaRecortada,
    x: i32,
    y: i32,
    w: u16,
    h: u16,
    skin: &Skin,
    equip: EquipAlvo,
    hitboxes: &mut Vec<Hitbox>,
) {
    let inner = w.saturating_sub(2);
    let chapa = Style::default().fg(Color::Rgb(0x2c, 0x6a, 0x29)).bg(skin.switch);
    let borda = Style::default().fg(Color::Rgb(0x2a, 0x5f, 0x27)).bg(skin.corpo);
    let logo = Style::default()
        .fg(Color::Rgb(0xf1, 0xf1, 0xe6))
        .bg(skin.switch)
        .add_modifier(Modifier::BOLD);

    let linha_m: String = "━".repeat(inner as usize);
    t.texto(x + 1, y, &linha_m, borda);
    t.preencher(x + 1, y + 1, inner, 1, skin.switch);
    t.centralizar(x + 1, y + 1, inner, "Ibanez · TS808", logo);
    let dots: String = "·".repeat(inner as usize);
    if h > 2 {
        t.texto(x + 1, y + 2, &dots, chapa);
    }

    if let Some(r) = t.ret_visivel(x + 1, y, inner, h) {
        hitboxes.push(Hitbox { rect: r, alvo: AlvoHit::Footswitch(equip) });
    }
}

#[allow(clippy::too_many_arguments)]
fn desenhar_stomp(
    t: &mut TelaRecortada,
    x: i32,
    y: i32,
    w: u16,
    _h: u16,
    ativo: bool,
    skin: &Skin,
    equip: EquipAlvo,
    hitboxes: &mut Vec<Hitbox>,
) {
    let metal = Style::default().fg(skin.switch).bg(skin.corpo);
    let topo = Style::default()
        .fg(if ativo { Color::Rgb(0xf5, 0xf5, 0xf5) } else { skin.switch })
        .bg(skin.corpo);
    t.centralizar(x, y, w, "▄███▄", topo);
    t.centralizar(x, y + 1, w, "▀███▀", metal);

    let px = x + ((w.saturating_sub(7)) / 2) as i32;
    if let Some(r) = t.ret_visivel(px, y, 7, 2) {
        hitboxes.push(Hitbox { rect: r, alvo: AlvoHit::Footswitch(equip) });
    }
}

fn tampa_redonda(
    t: &mut TelaRecortada,
    x: i32,
    y: i32,
    largura: u16,
    linhas: u16,
    cor: Color,
    topo: bool,
) {
    let altura_px = (linhas * 2) as f32;
    let cx = (largura as f32 - 1.0) / 2.0;

    let dentro = |px: f32, py: f32| -> bool {
        let dy = if topo { (altura_px - py - 0.5) / altura_px } else { (py + 0.5) / altura_px };
        if dy >= 1.0 {
            return false;
        }
        let meia = (largura as f32 / 2.0) * (1.0 - dy * dy).sqrt();
        (px - cx).abs() <= meia - 0.3
    };

    let st = Style::default().fg(cor).bg(FUNDO_BOARD);
    for r in 0..linhas {
        for col in 0..largura {
            let a = dentro(col as f32, (2 * r) as f32);
            let b = dentro(col as f32, (2 * r + 1) as f32);
            let ch = match (a, b) {
                (true, true) => "█",
                (true, false) => "▀",
                (false, true) => "▄",
                (false, false) => " ",
            };
            t.texto(x + col as i32, y + r as i32, ch, st);
        }
    }
}

fn desenhar_catalogo(t: &mut TelaRecortada, rect: Rect, app: &mut App, rack: &Rack) {
    let lista_w = (rect.width / 2).clamp(34, 56);
    let det_x = rect.x as i32 + lista_w as i32 + 1;
    let det_w = rect.width.saturating_sub(lista_w + 2);

    t.preencher(rect.x as i32, rect.y as i32, rect.width, rect.height, FUNDO_BOARD);

    // Lista à esquerda
    for (i, slot) in rack.pedais.iter().enumerate() {
        let py = rect.y as i32 + 1 + i as i32;
        if py >= rect.bottom() as i32 - 1 {
            break;
        }
        let skin = skin_de(slot.id());
        let sel = i == app.cat_idx;
        let bg = if sel { Color::Rgb(0x2b, 0x25, 0x1e) } else { FUNDO_BOARD };
        t.preencher(rect.x as i32 + 1, py, lista_w.saturating_sub(1), 1, bg);

        t.texto(rect.x as i32 + 2, py, "██", Style::default().fg(skin.corpo).bg(bg));
        let mark = if slot.no_board { "[x]" } else { "[ ]" };
        t.texto(
            rect.x as i32 + 5,
            py,
            mark,
            Style::default()
                .fg(if slot.no_board { AMBAR } else { TEXTO_DIM })
                .bg(bg)
                .add_modifier(Modifier::BOLD),
        );
        let info = slot.efeito.info();
        let titulo = format!("{} {}", info.marca, info.modelo);
        t.texto(
            rect.x as i32 + 9,
            py,
            &truncar(&titulo, lista_w.saturating_sub(18) as usize),
            Style::default()
                .fg(if sel { TEXTO_CREME } else { Color::Rgb(0xd2, 0xc8, 0xb6) })
                .bg(bg),
        );
        t.texto(
            rect.x as i32 + lista_w as i32 - 10,
            py,
            &truncar(info.tipo, 9),
            Style::default().fg(TEXTO_DIM).bg(bg),
        );

        if let Some(r) = t.ret_visivel(rect.x as i32 + 1, py, lista_w.saturating_sub(1), 1) {
            app.hitboxes.push(Hitbox { rect: r, alvo: AlvoHit::CatItem(i) });
        }
    }

    // Painel de detalhe à direita
    if let Some(slot) = rack.pedais.get(app.cat_idx) {
        if det_w >= 24 {
            let info = slot.efeito.info();
            let skin = skin_de(slot.id());
            let bg = Color::Rgb(0x1d, 0x19, 0x14);
            t.preencher(det_x, rect.y as i32 + 1, det_w, rect.height.saturating_sub(2), bg);

            t.texto(det_x + 2, rect.y as i32 + 2, "████", Style::default().fg(skin.corpo).bg(bg));
            t.texto(
                det_x + 7,
                rect.y as i32 + 2,
                &format!("{} {} ({})", info.marca, info.modelo, info.ano),
                Style::default().fg(TEXTO_CREME).bg(bg).add_modifier(Modifier::BOLD),
            );
            t.texto(
                det_x + 7,
                rect.y as i32 + 3,
                &format!(
                    "{}  ·  {}",
                    info.tipo,
                    if slot.no_board { "No pedalboard" } else { "Guardado" }
                ),
                Style::default().fg(AMBAR).bg(bg),
            );

            // Descrição com quebra de linha simples
            let mut dy = rect.y as i32 + 5;
            for linha in quebrar_texto(info.descricao, det_w.saturating_sub(4) as usize) {
                t.texto(det_x + 2, dy, &linha, Style::default().fg(TEXTO_CREME).bg(bg));
                dy += 1;
            }
            dy += 1;
            t.texto(
                det_x + 2,
                dy,
                "CONTROLES:",
                Style::default().fg(TEXTO_DIM).bg(bg).add_modifier(Modifier::BOLD),
            );
            dy += 1;
            let nomes: Vec<&str> = info.controles.iter().map(|c| c.rotulo).collect();
            for linha in quebrar_texto(&nomes.join(" · "), det_w.saturating_sub(4) as usize) {
                t.texto(det_x + 2, dy, &linha, Style::default().fg(Color::Rgb(0xcf, 0xc6, 0xb4)).bg(bg));
                dy += 1;
            }
        }
    }
}

fn desenhar_log(t: &mut TelaRecortada, rect: Rect, app: &App) {
    let linhas = app.log.lock().map(|v| v.clone()).unwrap_or_default();
    let visiveis = rect.height.saturating_sub(2) as usize;
    let total = linhas.len();
    let inicio = total.saturating_sub(visiveis + app.log_scroll);
    let fim = (inicio + visiveis).min(total);

    if linhas.is_empty() {
        t.texto(
            rect.x as i32 + 2,
            rect.y as i32 + 2,
            "(nenhuma mensagem do motor de áudio ainda)",
            Style::default().fg(TEXTO_DIM).bg(FUNDO_BOARD),
        );
        return;
    }

    for (i, linha) in linhas[inicio..fim].iter().enumerate() {
        t.texto(
            rect.x as i32 + 2,
            rect.y as i32 + 1 + i as i32,
            &truncar(linha, rect.width.saturating_sub(4) as usize),
            Style::default().fg(TEXTO_CREME).bg(FUNDO_BOARD),
        );
    }
}

fn desenhar_rodape(t: &mut TelaRecortada, rect: Rect, app: &App) {
    let bg = FUNDO_RACK;
    t.preencher(rect.x as i32, rect.y as i32, rect.width, 1, bg);

    if let Some((ref msg, erro, _)) = app.toast {
        let fg = if erro { Color::Rgb(0xff, 0x55, 0x44) } else { AMBAR };
        t.texto(
            rect.x as i32 + 1,
            rect.y as i32,
            &truncar(msg, rect.width.saturating_sub(2) as usize),
            Style::default().fg(fg).bg(bg).add_modifier(Modifier::BOLD),
        );
        return;
    }

    let ajuda = match app.tela {
        Tela::Board => "Tab/←→: foco  ↑↓/Scroll: girar  Espaço: ligar/desligar  </>: mover  F5: áudio  F6: REC  F7: salvar  Ctrl+Q: sair",
        Tela::Catalogo => "↑↓: escolher  Espaço/Enter: pôr ou tirar do board  F1: voltar ao board  Ctrl+Q: sair",
        Tela::Log => "↑↓/PgUp/PgDn: rolar  F1: board  Ctrl+Q: sair",
    };
    t.texto(
        rect.x as i32 + 1,
        rect.y as i32,
        &truncar(ajuda, rect.width.saturating_sub(2) as usize),
        Style::default().fg(TEXTO_DIM).bg(bg),
    );
}

fn desenhar_modal(
    t: &mut TelaRecortada,
    area: Rect,
    app: &mut App,
) {
    let (entrada, opcoes, selecionado) = match app.modal.as_ref() {
        Some(m) => (m.entrada, m.opcoes.clone(), m.selecionado),
        None => return,
    };
    let w = area.width.saturating_sub(8).clamp(32, 68);
    let itens_visiveis = opcoes.len().clamp(1, 12) as u16;
    let h = itens_visiveis + 4;
    let mx = area.x as i32 + ((area.width.saturating_sub(w)) / 2) as i32;
    let my = area.y as i32 + ((area.height.saturating_sub(h)) / 2) as i32;

    let bg = Color::Rgb(0x24, 0x1f, 0x19);
    t.preencher(mx, my, w, h, bg);
    let borda = Style::default().fg(AMBAR).bg(bg);
    t.texto(mx, my, &format!("┌{}┐", "─".repeat(w as usize - 2)), borda);
    t.texto(mx, my + h as i32 - 1, &format!("└{}┘", "─".repeat(w as usize - 2)), borda);
    for r in 1..h - 1 {
        t.texto(mx, my + r as i32, "│", borda);
        t.texto(mx + w as i32 - 1, my + r as i32, "│", borda);
    }

    let titulo = if entrada { " Selecionar Entrada (INPUT) " } else { " Selecionar Saída (OUTPUT) " };
    t.texto(mx + 2, my, titulo, Style::default().fg(AMBAR).bg(bg).add_modifier(Modifier::BOLD));

    if opcoes.is_empty() {
        t.centralizar(mx + 1, my + 2, w - 2, "(nenhum dispositivo encontrado)", Style::default().fg(TEXTO_DIM).bg(bg));
    } else {
        let start = selecionado.saturating_sub(itens_visiveis as usize - 1);
        for (row, idx) in (start..(start + itens_visiveis as usize).min(opcoes.len())).enumerate() {
            let py = my + 2 + row as i32;
            let sel = idx == selecionado;
            let item_bg = if sel { AMBAR } else { bg };
            let item_fg = if sel { FUNDO_BOARD } else { TEXTO_CREME };
            t.preencher(mx + 2, py, w - 4, 1, item_bg);
            t.texto(
                mx + 3,
                py,
                &truncar(&opcoes[idx], w as usize - 6),
                Style::default().fg(item_fg).bg(item_bg),
            );
            if let Some(r) = t.ret_visivel(mx + 2, py, w - 4, 1) {
                app.hitboxes.push(Hitbox { rect: r, alvo: AlvoHit::ModalItem(idx) });
            }
        }
    }

    t.centralizar(
        mx + 1,
        my + h as i32 - 2,
        w - 2,
        "Enter/Clique: confirmar · Esc: fechar",
        Style::default().fg(TEXTO_DIM).bg(bg),
    );
    if let Some(r) = t.ret_visivel(mx + w as i32 - 4, my, 3, 1) {
        app.hitboxes.push(Hitbox { rect: r, alvo: AlvoHit::ModalFechar });
    }
}

fn truncar(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else if max > 1 {
        let mut out: String = s.chars().take(max - 1).collect();
        out.push('…');
        out
    } else {
        String::new()
    }
}

fn quebrar_texto(s: &str, largura: usize) -> Vec<String> {
    let mut linhas = Vec::new();
    let mut atual = String::new();
    for palavra in s.split_whitespace() {
        if atual.is_empty() {
            atual.push_str(palavra);
        } else if atual.chars().count() + 1 + palavra.chars().count() <= largura {
            atual.push(' ');
            atual.push_str(palavra);
        } else {
            linhas.push(std::mem::take(&mut atual));
            atual.push_str(palavra);
        }
    }
    if !atual.is_empty() {
        linhas.push(atual);
    }
    linhas
}


