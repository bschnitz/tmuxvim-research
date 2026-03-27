use anyhow::{Context, Result};
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen};
use crossterm::ExecutableCommand;
use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Paragraph};
use std::env;
use std::io::{self, stdout, Stdout};
use std::process::Command;

/// Zustand der Anwendung
struct App {
    running: bool,
    error: Option<String>,
}

impl App {
    fn new() -> Self {
        Self {
            running: true,
            error: None,
        }
    }
}

/// Startet tmux je nach Umgebung:
/// - Falls bereits in tmux: spaltet das aktuelle Fenster horizontal und startet nvim rechts.
/// - Falls nicht in tmux: startet eine neue tmux-Sitzung mit zwei Fenstern (links diese App, rechts nvim).
/// Gibt `Ok(true)` zurück, wenn die App beendet werden soll (nur bei neuer Sitzung).
fn launch_tmux() -> Result<bool> {
    // Prüfen, ob tmux verfügbar ist
    if Command::new("tmux").arg("--version").output().is_err() {
        anyhow::bail!("tmux ist nicht installiert oder nicht im PATH.");
    }

    // Falls TMUX gesetzt ist, sind wir bereits in einer tmux-Sitzung
    if env::var("TMUX").is_ok() {
        // Aktuelles Fenster horizontal teilen und nvim im neuen Bereich starten
        let status = Command::new("tmux")
            .args(["split-window", "-h", "-p", "50", "nvim"])
            .status()
            .context("Fehler beim Ausführen von 'tmux split-window'")?;

        if !status.success() {
            anyhow::bail!("tmux split-window fehlgeschlagen (Code: {:?})", status.code());
        }
        // Bleibe in der App (kein Beenden)
        Ok(false)
    } else {
        // Neue tmux-Sitzung erstellen, links diese App (mit --in-tmux-Flag), rechts nvim
        let exe_path = env::current_exe().context("Kann Pfad zur ausführbaren Datei nicht ermitteln")?;
        let exe_str = exe_path.to_str().context("Ungültiger Pfad zur ausführbaren Datei")?;

        // Ursprüngliche Argumente sammeln (ohne das erste, das ist der Programmname)
        let mut args: Vec<String> = env::args().skip(1).collect();
        // Entferne ein eventuell vorhandenes --in-tmux, um Rekursion zu vermeiden
        args.retain(|a| a != "--in-tmux");

        // Kommando für den linken Bereich zusammenbauen (mit Quoting, falls Pfad Leerzeichen enthält)
        let quoted_exe = if exe_str.contains(' ') {
            format!("\"{}\"", exe_str)
        } else {
            exe_str.to_string()
        };
        let command_str = if args.is_empty() {
            format!("{} --in-tmux", quoted_exe)
        } else {
            format!("{} {} --in-tmux", quoted_exe, args.join(" "))
        };

        // tmux-Befehl: neue Sitzung, erstes Fenster mit unserer App, dann horizontale Teilung mit nvim, dann wechsel zur Sitzung
        let status = Command::new("tmux")
            .args([
                "new-session",
                "-d",
                "-s",
                "ratatui-nvim",
                "-n",
                "main",
                &command_str,
                ";",
                "split-window",
                "-h",
                "-p",
                "50",
                "nvim",
                ";",
                "attach-session",
                "-t",
                "ratatui-nvim",
            ])
            .status()
            .context("Fehler beim Starten der neuen tmux-Sitzung")?;

        if !status.success() {
            anyhow::bail!("tmux new-session fehlgeschlagen (Code: {:?})", status.code());
        }

        // Ursprüngliche App beenden, weil wir jetzt in der neuen Sitzung sind
        Ok(true)
    }
}

/// Zeichnet die Benutzeroberfläche
fn draw(app: &App, frame: &mut Frame) {
    let text = if let Some(ref err) = app.error {
        format!("Fehler: {}", err)
    } else {
        "Drücke 'n', um tmux mit nvim rechts zu starten.\nDrücke 'q', um zu beenden.".to_string()
    };
    let paragraph = Paragraph::new(text)
        .block(Block::default().borders(Borders::ALL).title("ratatui + tmux + nvim"))
        .alignment(Alignment::Center);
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

        if let Event::Key(key) = event::read()? {
            if key.kind == KeyEventKind::Press {
                match key.code {
                    KeyCode::Char('q') => {
                        app.running = false;
                    }
                    KeyCode::Char('n') => {
                        // Keine doppelten Aufrufe, wenn schon ein Fehler vorliegt
                        if app.error.is_none() {
                            match launch_tmux() {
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

    // Terminal zurücksetzen
    disable_raw_mode()?;
    terminal.backend_mut().execute(LeaveAlternateScreen)?;
    Ok(())
}

fn main() -> Result<()> {
    // Prüfe, ob das Flag --in-tmux gesetzt ist (nur für Rekursionsvermeidung, ansonsten irrelevant)
    let args: Vec<String> = env::args().collect();
    let in_tmux_mode = args.iter().any(|a| a == "--in-tmux");

    // Starte die App (in_tmux_mode wird nicht benötigt, da die App immer die gleiche Logik hat)
    let mut app = App::new();
    if let Err(e) = run_tui(&mut app) {
        eprintln!("Fehler: {}", e);
        std::process::exit(1);
    }
    Ok(())
}
