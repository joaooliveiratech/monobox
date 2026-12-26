pub mod state;
pub mod update;
pub mod view;
pub mod view_modals;

use std::io;
use std::process::Command;
use std::sync::Arc;

use anyhow::Result;
use crossterm::event::{DisableMouseCapture, EnableMouseCapture, Event, EventStream};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use futures::StreamExt;
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use tokio::sync::mpsc;

use crate::domain::ContainerProvider;
use crate::pkg::config;
use crate::pkg::logging;

use state::{App, AppEvent, SPLASH_TICK_INTERVAL};

pub async fn run(provider: Option<Arc<dyn ContainerProvider>>, engine_name: String) -> Result<()> {
    let cfg = config::load();
    let (tx, mut rx) = mpsc::unbounded_channel::<AppEvent>();
    let mut app = App::new(provider, engine_name, cfg, tx);

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    terminal.clear()?;

    // Restore terminal even on panic
    let orig_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen, DisableMouseCapture);
        orig_hook(info);
    }));

    let run_result = run_event_loop(&mut terminal, &mut app, &mut rx).await;

    app.cancel_stream();
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    run_result
}

async fn run_event_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
    rx: &mut mpsc::UnboundedReceiver<AppEvent>,
) -> Result<()> {
    app.spawn_load_containers();
    app.spawn_load_stats();

    let mut events = EventStream::new();
    let mut splash_interval = tokio::time::interval(SPLASH_TICK_INTERVAL);
    let mut poll_duration = app.refresh_interval;
    let mut poll_interval = tokio::time::interval(poll_duration);
    poll_interval.tick().await; // consume immediate first tick

    while !app.quitting {
        // Handle pending interactive shell exec by suspending the TUI cleanly
        if let Some(req) = app.pending_exec.take() {
            disable_raw_mode()?;
            execute!(
                terminal.backend_mut(),
                LeaveAlternateScreen,
                DisableMouseCapture
            )?;
            terminal.show_cursor()?;

            let status = Command::new(&req.binary).args(&req.args).status();

            enable_raw_mode()?;
            execute!(
                terminal.backend_mut(),
                EnterAlternateScreen,
                EnableMouseCapture
            )?;
            terminal.clear()?;

            match status {
                Ok(s) if s.success() => app.set_status("✓ Shell session closed"),
                Ok(s) => app.set_status(format!("✗ Shell exited: {s}")),
                Err(e) => {
                    logging::error(&format!("exec shell: {e}"));
                    app.set_status(format!("✗ Shell exited: {e}"));
                }
            }
            app.spawn_load_containers();
            app.spawn_load_stats();
        }

        // Update poll interval if user changed settings
        if app.refresh_interval != poll_duration {
            poll_duration = app.refresh_interval;
            poll_interval = tokio::time::interval(poll_duration);
            poll_interval.tick().await;
        }

        terminal.draw(|f| view::draw(f, app))?;

        tokio::select! {
            maybe_ev = events.next() => {
                match maybe_ev {
                    Some(Ok(Event::Key(key))) => {
                        app.handle_key(key);
                    }
                    Some(Ok(Event::Mouse(mouse))) => {
                        app.handle_mouse(mouse);
                    }
                    Some(Ok(Event::Resize(w, h))) => {
                        app.width = w;
                        app.height = h;
                    }
                    Some(Err(e)) => {
                        logging::error(&format!("terminal event error: {e}"));
                    }
                    None => break,
                    _ => {}
                }
            }
            Some(app_ev) = rx.recv() => {
                app.handle_app_event(app_ev);
                // Drain any additional queued events before redrawing
                while let Ok(ev) = rx.try_recv() {
                    app.handle_app_event(ev);
                }
            }
            _ = splash_interval.tick() => {
                if app.show_splash || app.loading || app.redis_loading {
                    app.splash_frame = app.splash_frame.wrapping_add(1);
                    app.maybe_hide_splash();
                }
            }
            _ = poll_interval.tick() => {
                app.spawn_load_containers();
                app.spawn_load_stats();
            }
        }
    }

    Ok(())
}
