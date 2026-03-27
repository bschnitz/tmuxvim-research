use anyhow::{Context, Result};
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen};
use crossterm::ExecutableCommand;
use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Paragraph};
use std::env;
use std::fs;
use std::io::{self, stdout, Stdout};
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;
use tempfile::NamedTempFile;

/// Zustand der Anwendung
struct App {
    running: bool,
    error: Option<String>,
    temp_file: Option<NamedTempFile>,
    file_content: String,
}

impl App {
    fn new() -> Self {
        Self {
            running: true,
            error: None,
            temp_file: None,
            file_content: String::new(),
        }
    }
}

/// Startet tmux je nach Umgebung:
/// - Falls bereits in tmux: erzeugt eine temporäre Datei, öffnet sie in nvim mit automatischem Speichern
///   und teilt das Fenster horizontal (nvim rechts).
/// - Falls nicht in tmux: startet eine neue tmux-Sitzung mit einem Fenster (links diese App mit --in-tmux).
/// Gibt `Ok(true)` zurück, wenn die ursprüngliche App beendet werden soll (nur bei neuer Sitzung).
fn launch_tmux(app: &mut App) -> Result<bool> {
    // Prüfen, ob tmux verfügbar ist
    if Command::new("tmux").arg("--version").output().is_err() {
        anyhow::bail!("tmux ist nicht installiert oder nicht im PATH.");
    }

    // Falls TMUX gesetzt ist, sind wir bereits in einer tmux-Sitzung
    if env::var("TMUX").is_ok() {
        // Temporäre Datei erstellen
        let temp_file = NamedTempFile::new().context("Kann temporäre Datei nicht erstellen")?;
        let temp_path = temp_file.path().to_path_buf();
        app.temp_file = Some(temp_file);

        // nvim-Kommando mit automatischem Speichern bei jeder Änderung
        let nvim_cmd = format!(
            "nvim --cmd \"set updatetime=100\" --cmd \"autocmd TextChanged,TextChangedI * write\" \"{}\"",
            temp_path.display()
        );

        // Fenster horizontal teilen und nvim starten
        let status = Command::new("tmux")
            .args(["split-window", "-h", "-p", "50", &nvim_cmd])
            .status()
            .context("Fehler beim Ausführen von 'tmux split-window'")?;

        if !status.success() {
            anyhow::bail!("tmux split-window fehlgeschlagen (Code: {:?})", status.code());
        }

        // App läuft weiter (nicht beenden)
        Ok(false)
    } else {
        // Neue tmux-Sitzung mit unserer App (--in-tmux) im linken Bereich
        let exe_path = env::current_exe().context("Kann Pfad zur ausführbaren Datei nicht ermitteln")?;
        let exe_str = exe_path.to_str().context("Ungültiger Pfad zur ausführbaren Datei")?;

        let mut args: Vec<String> = env::args().skip(1).collect();
        args.retain(|a| a != "--in-tmux"); // Rekursion vermeiden

        let command_str = if args.is_empty() {
            format!("{} --in-tmux", exe_str)
        } else {
            format!("{} {} --in-tmux", exe_str, args.join(" "))
        };

        // Sitzung mit nur einem Fenster (unsere App) starten
        let status = Command::new("tmux")
            .args(["new-session", "-d", "-s", "ratatui-nvim", "-n", "main", &command_str])
            .status()
            .context("Fehler beim Starten der neuen tmux-Sitzung")?;

        if !status.success() {
            anyhow::bail!("tmux new-session fehlgeschlagen (Code: {:?})", status.code());
        }

        // Zur Sitzung wechseln
        let status = Command::new("tmux")
            .args(["attach-session", "-t", "ratatui-nvim"])
            .status()
            .context("Fehler beim Wechseln zur tmux-Sitzung")?;

        if !status.success() {
            anyhow::bail!("tmux attach-session fehlgeschlagen (Code: {:?})", status.code());
        }

        // Ursprüngliche App beenden
        Ok(true)
    }
}

/// Zeichnet die Benutzeroberfläche
fn draw(app: &App, frame: &mut Frame) {
    let text = if let Some(ref err) = app.error {
        format!("Fehler: {}", err)
    } else if let Some(ref temp_file) = app.temp_file {
        // Inhalt der temporären Datei anzeigen
        if app.file_content.is_empty() {
            "Die temporäre Datei ist leer.\nBeginne mit der Bearbeitung in nvim (rechts).".to_string()
        } else {
            app.file_content.clone()
        }
    } else {
        "Drücke 'n', um eine temporäre Datei zu erstellen\nund sie in nvim (rechts) zu bearbeiten.\n\nDrücke 'q', um zu beenden.".to_string()
    };

    let paragraph = Paragraph::new(text)
        .block(Block::default().borders(Borders::ALL).title("ratatui + tmux + nvim (Live-Vorschau)"))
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

        // Prüfen, ob eine temporäre Datei vorhanden ist und Inhalt aktualisieren
        if let Some(ref temp_file) = app.temp_file {
            let path = temp_file.path();
            if let Ok(content) = fs::read_to_string(path) {
                if content != app.file_content {
                    app.file_content = content;
                }
            } else if app.error.is_none() {
                app.error = Some(format!("Kann Datei nicht lesen: {}", path.display()));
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
                            // Nur starten, wenn noch keine temporäre Datei existiert
                            if app.temp_file.is_none() && app.error.is_none() {
                                match launch_tmux(app) {
                                    Ok(exit) => {
                                        if exit {
                                            app.running = false;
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
    let args: Vec<String> = env::args().collect();
    let in_tmux_mode = args.iter().any(|a| a == "--in-tmux");

    let mut app = App::new();

    // Falls wir bereits in tmux sind (durch das Flag --in-tmux), starten wir sofort nvim.
    // Das vermeidet das zweimalige Drücken von 'n'.
    if in_tmux_mode {
        if let Err(e) = launch_tmux(&mut app) {
            app.error = Some(e.to_string());
        }
    }

    if let Err(e) = run_tui(&mut app) {
        eprintln!("Fehler: {}", e);
        std::process::exit(1);
    }
    Ok(())
}
