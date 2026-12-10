mod audio;
mod dsp;
mod pedais;
mod rack;
mod ui;

use crate::rack::Rack;
use crate::ui::App;
use ratatui::crossterm::event::{DisableMouseCapture, EnableMouseCapture};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen};
use ratatui::prelude::CrosstermBackend;
use ratatui::Terminal;
use std::io;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn main() -> io::Result<()> {
    // Panic hook: restaura o terminal antes de mostrar o panic.
    let hook_original = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = restaurar_terminal();
        hook_original(info);
    }));

    let estado = rack::carregar_estado();
    let mut r = Rack::novo(48_000.0);
    r.restaurar(&estado);
    let rack = Arc::new(Mutex::new(r));
    let log: audio::Log = Arc::new(Mutex::new(Vec::new()));
    let mut app = App::novo(rack.clone(), log.clone(), &estado);

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let resultado = loop_principal(&mut terminal, &mut app);

    // Salva estado e para áudio/gravação.
    {
        let mut r = rack.lock().unwrap();
        if r.gravando {
            r.gravando = false;
        }
        // Se havia gravação pendente, salva automaticamente ao sair.
        if !r.gravacao.is_empty() {
            let fs = r.fs as u32;
            let amostras = std::mem::take(&mut r.gravacao);
            if let Err(e) = audio::salvar_wav(&amostras, fs) {
                let _ = e; // já estamos saindo
            }
        }
    }
    // drop do motor (para streams)
    app.motor = None;
    app.salvar_estado();

    restaurar_terminal()?;
    terminal.show_cursor()?;

    if let Err(e) = resultado {
        eprintln!("Erro: {e}");
    }
    Ok(())
}

fn loop_principal(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
) -> io::Result<()> {
    let tick_rate = Duration::from_millis(33); // ~30 fps
    let mut ultimo_tick = Instant::now();

    loop {
        // Atualiza VU / toast
        app.tick();

        // Desenha (lock curto; o áudio usa try_lock e não bloqueia)
        {
            let rack_arc = app.rack.clone();
            let rack = rack_arc.lock().unwrap();
            terminal.draw(|f| ui::render::desenhar(f, app, &rack))?;
        }

        let timeout = tick_rate.saturating_sub(ultimo_tick.elapsed());
        if ratatui::crossterm::event::poll(timeout)? {
            let ev = ratatui::crossterm::event::read()?;
            if app.tratar_evento(ev) {
                return Ok(());
            }
        }
        if ultimo_tick.elapsed() >= tick_rate {
            ultimo_tick = Instant::now();
        }
    }
}

fn restaurar_terminal() -> io::Result<()> {
    disable_raw_mode()?;
    execute!(io::stdout(), LeaveAlternateScreen, DisableMouseCapture)?;
    Ok(())
}


