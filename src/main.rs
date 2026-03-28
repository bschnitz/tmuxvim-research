// main.rs
mod split_editor; // deklariert das Modul (die Datei liegt unter src/split_editor/mod.rs)

use anyhow::Result;
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen};
use crossterm::ExecutableCommand;
use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Paragraph};
use split_editor::tmux::{EditorState, ensure_tmux};
use std::io::stdout;
use std::time::Duration;

/// Zustand der Anwendung
struct App {
    running: bool,
    error: Option<String>,
    editor: Option<EditorState>, // Editor-Zustand, wenn gestartet
}

impl App {
    fn new() -> Self {
        Self {
            running: true,
            error: None,
            editor: None,
        }
    }
}

/// Zeichnet die Benutzeroberfläche
fn draw(app: &App, frame: &mut Frame) {
    let text = if let Some(ref err) = app.error {
        format!("Fehler: {}", err)
    } else if let Some(ref editor) = app.editor {
        // Inhalt der Datei anzeigen
        let content = editor.content();
        if content.is_empty() {
            "Die Datei ist leer.\nBeginne mit der Bearbeitung im rechten Fenster.".to_string()
        } else {
            content.to_string()
        }
    } else {
        "Drücke 'n', um eine temporäre Datei zu erstellen\nund sie im rechten tmux-Fenster zu bearbeiten.\n\nDrücke 'q', um zu beenden.".to_string()
    };

    let paragraph = Paragraph::new(text)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title("ratatui + tmux + Editor (Live-Vorschau)"),
        )
        .alignment(Alignment::Left)
        .wrap(ratatui::widgets::Wrap { trim: true });

    frame.render_widget(paragraph, frame.area());
}

/// Hauptschleife der TUI
fn run_tui(app: &mut App) -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = stdout();
    stdout.execute(EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    while app.running {
        terminal.draw(|f| draw(app, f))?;

        // Prüfen, ob sich der Inhalt der Datei geändert hat
        if let Some(editor) = &mut app.editor {
            if let Some(new_content) = editor.check_changes() {
                // Hier könnte man zusätzlich eine Benachrichtigung ausgeben,
                // aber für die Anzeige reicht es, dass der Inhalt aktualisiert wurde.
                // Die nächste draw() wird den neuen Inhalt anzeigen.
                // Falls gewünscht, kann man einen kurzen Hinweis in die Statuszeile setzen.
            }
        }

        // Auf Tastendruck warten (mit Timeout, damit die Datei regelmäßig geprüft wird)
        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    match key.code {
                        KeyCode::Char('q') => {
                            app.running = false;
                        }
                        KeyCode::Char('n') => {
                            // Nur starten, wenn noch kein Editor läuft und kein Fehler vorliegt
                            if app.editor.is_none() && app.error.is_none() {
                                match EditorState::new(None) {
                                    // None = temporäre Datei (benötigt Feature "tempfile")
                                    Ok(editor_state) => {
                                        if let Err(e) = editor_state.launch(None) {
                                            // None = Standard-Editor aus EDITOR-Umgebungsvariable oder vi
                                            app.error = Some(e.to_string());
                                        } else {
                                            app.editor = Some(editor_state);
                                        }
                                    }
                                    Err(e) => {
                                        app.error = Some(e.to_string());
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    // Terminal zurücksetzen
    disable_raw_mode()?;
    terminal.backend_mut().execute(LeaveAlternateScreen)?;
    Ok(())
}

fn main() -> Result<()> {
    // 1. In tmux starten, falls nötig (und beenden, falls neue Sitzung erzeugt wurde)
    if ensure_tmux()? {
        return Ok(());
    }

    let mut app = App::new();

    if let Err(e) = run_tui(&mut app) {
        eprintln!("Fehler: {}", e);
        std::process::exit(1);
    }
    Ok(())
}
