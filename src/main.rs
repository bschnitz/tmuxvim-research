mod split_editor;

use anyhow::{Context, Result};
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen};
use crossterm::ExecutableCommand;
use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Paragraph};
use split_editor::{EditorState, Multiplexer, MultiplexerType};
use std::io::stdout;
use std::time::Duration;

const MULTIPLEXER: MultiplexerType = MultiplexerType::Byobu; // Hier kannst du umschalten

struct App {
    running: bool,
    error: Option<String>,
    editor: Option<EditorState>,
    multiplexer: Option<Box<dyn Multiplexer>>,
}

impl App {
    fn new(multiplexer: Option<Box<dyn Multiplexer>>) -> Self {
        Self {
            running: true,
            error: None,
            editor: None,
            multiplexer,
        }
    }

    fn ensure_session(&mut self) -> Result<bool> {
        if let Some(mux) = &self.multiplexer {
            let exe_path = std::env::current_exe()?;
            let exe_str = exe_path.to_str().context("Ungültiger Pfad")?;
            let mut full_args = vec![exe_str.to_string()];
            full_args.extend(std::env::args().skip(1));
            return mux.ensure_session(&full_args);
        }
        Ok(false)
    }
}

fn draw(app: &App, frame: &mut Frame) {
    let text = if let Some(ref err) = app.error {
        format!("Fehler: {}", err)
    } else if let Some(ref editor) = app.editor {
        let content = editor.content();
        if content.is_empty() {
            "Die Datei ist leer.\nBeginne mit der Bearbeitung im rechten Fenster.".to_string()
        } else {
            content.to_string()
        }
    } else {
        "Drücke 'n', um eine temporäre Datei zu erstellen\nund sie im Editor (rechts) zu bearbeiten.\n\nDrücke 'q', um zu beenden.".to_string()
    };

    let paragraph = Paragraph::new(text)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title("ratatui + Multiplexer + Editor (Live-Vorschau)"),
        )
        .alignment(Alignment::Left)
        .wrap(ratatui::widgets::Wrap { trim: true });

    frame.render_widget(paragraph, frame.area());
}

fn run_tui(app: &mut App) -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = stdout();
    stdout.execute(EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    while app.running {
        terminal.draw(|f| draw(app, f))?;

        if let Some(editor) = &mut app.editor {
            if editor.check_changes().is_some() {}
        }

        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    match key.code {
                        KeyCode::Char('q') => app.running = false,
                        KeyCode::Char('n') => {
                            if app.editor.is_none() && app.error.is_none() {
                                match EditorState::new(None) {
                                    Ok(editor_state) => {
                                        if let Some(mux) = &app.multiplexer {
                                            if let Err(e) = mux.launch_editor(editor_state.path(), None) {
                                                app.error = Some(e.to_string());
                                            } else {
                                                app.editor = Some(editor_state);
                                            }
                                        } else {
                                            app.error = Some("Kein Multiplexer aktiv – kann Editor nicht starten".to_string());
                                        }
                                    }
                                    Err(e) => app.error = Some(e.to_string()),
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    disable_raw_mode()?;
    terminal.backend_mut().execute(LeaveAlternateScreen)?;
    Ok(())
}

fn main() -> Result<()> {
    let multiplexer: Option<Box<dyn Multiplexer>> = match MULTIPLEXER {
        MultiplexerType::Tmux => Some(Box::new(split_editor::Tmux)),
        MultiplexerType::Screen => Some(Box::new(split_editor::Screen)),
        MultiplexerType::Byobu => Some(Box::new(split_editor::Byobu)),
        MultiplexerType::Zellij => Some(Box::new(split_editor::Zellij)),
    };

    let mut app = App::new(multiplexer);

    // Neue Sitzung starten, falls nötig
    if let Ok(true) = app.ensure_session() {
        return Ok(());
    }

    if let Err(e) = run_tui(&mut app) {
        eprintln!("Fehler: {}", e);
        std::process::exit(1);
    }

    Ok(())
}
