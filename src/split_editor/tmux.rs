// split_editor/tmux.rs
use anyhow::{Context, Result};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(feature = "tempfile")]
use tempfile::NamedTempFile;

/// Zustand des Editors – hält den Pfad zur Datei, den aktuellen Inhalt
/// und optional die temporäre Datei (falls Feature aktiviert).
pub struct EditorState {
    file_path: PathBuf,
    content: String,
    #[cfg(feature = "tempfile")]
    _temp_file: Option<NamedTempFile>, // behält die Datei, bis EditorState fällt
}

impl EditorState {
    /// Erzeugt einen neuen Editor‑Zustand.
    /// - `file_path`: optionaler Pfad zur Datei. Wenn `None` und Feature `tempfile` aktiv,
    ///   wird eine temporäre Datei angelegt. Andernfalls wird ein Fehler zurückgegeben.
    pub fn new(file_path: Option<PathBuf>) -> Result<Self> {
        let (file_path, temp_file) = match file_path {
            Some(path) => (path, None),
            None => {
                #[cfg(feature = "tempfile")]
                {
                    let temp = NamedTempFile::new()
                        .context("Kann temporäre Datei nicht erstellen")?;
                    let path = temp.path().to_path_buf();
                    (path, Some(temp))
                }
                #[cfg(not(feature = "tempfile"))]
                {
                    anyhow::bail!(
                        "Kein Dateipfad angegeben und Feature 'tempfile' nicht aktiviert"
                    );
                }
            }
        };
        let content = fs::read_to_string(&file_path).unwrap_or_default();
        Ok(Self {
            file_path,
            content,
            #[cfg(feature = "tempfile")]
            _temp_file: temp_file,
        })
    }

    /// Startet den Editor in einem geteilten tmux‑Fenster.
    /// - `editor_cmd`: optionaler Editor‑Befehl. Falls `None`, wird die Umgebungsvariable `EDITOR`
    ///   verwendet; ist auch diese nicht gesetzt, fällt der Befehl auf `"vi"` zurück.
    pub fn launch(&self, editor_cmd: Option<&str>) -> Result<()> {
        if env::var("TMUX").is_err() {
            anyhow::bail!("Nicht in tmux – kann kein geteiltes Fenster erzeugen");
        }
        let editor = editor_cmd
            .map(String::from)
            .or_else(|| env::var("EDITOR").ok())
            .unwrap_or_else(|| "vi".to_string());
        let cmd = format!("{} \"{}\"", editor, self.file_path.display());
        let status = Command::new("tmux")
            .args(["split-window", "-h", "-p", "50", &cmd])
            .status()
            .context("Fehler beim Ausführen von 'tmux split-window'")?;
        if !status.success() {
            anyhow::bail!(
                "tmux split-window fehlgeschlagen (Code: {:?})",
                status.code()
            );
        }
        Ok(())
    }

    /// Prüft, ob sich der Inhalt der Datei geändert hat.
    /// Gibt `Some(neuer Inhalt)` zurück, wenn eine Änderung festgestellt wurde,
    /// sonst `None`.
    pub fn check_changes(&mut self) -> Option<String> {
        if let Ok(new_content) = fs::read_to_string(&self.file_path) {
            if new_content != self.content {
                self.content = new_content.clone();
                return Some(new_content);
            }
        }
        None
    }

    /// Gibt den aktuellen Inhalt der Datei zurück (kann leer sein, falls Datei nicht existiert).
    pub fn content(&self) -> &str {
        &self.content
    }

    /// Gibt den Pfad der bearbeiteten Datei zurück.
    pub fn path(&self) -> &Path {
        &self.file_path
    }
}

/// Startet die Anwendung in einer neuen tmux‑Sitzung, falls sie noch nicht in tmux läuft.
/// Gibt `Ok(true)` zurück, wenn eine neue Sitzung gestartet wurde – die aktuelle Instanz
/// sollte sich dann beenden. `Ok(false)` bedeutet, dass bereits in tmux gearbeitet wird.
pub fn ensure_tmux() -> Result<bool> {
    if env::var("TMUX").is_ok() {
        return Ok(false);
    }
    if Command::new("tmux").arg("--version").output().is_err() {
        anyhow::bail!("tmux ist nicht installiert oder nicht im PATH.");
    }
    let exe_path = env::current_exe()
        .context("Kann Pfad zur ausführbaren Datei nicht ermitteln")?;
    let exe_str = exe_path
        .to_str()
        .context("Ungültiger Pfad zur ausführbaren Datei")?;
    let args: Vec<String> = env::args().skip(1).collect();
    let command_str = format!("{} {}", exe_str, args.join(" "));

    // Eindeutigen Sitzungsnamen mit Zeitstempel erzeugen
    use std::time::SystemTime;
    let timestamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let session_name = format!("ratatui-app-{}", timestamp);

    let status = Command::new("tmux")
        .args([
            "new-session",
            "-d",
            "-s",
            &session_name,
            "-n",
            "main",
            &command_str,
        ])
        .status()
        .context("Fehler beim Starten der neuen tmux‑Sitzung")?;
    if !status.success() {
        anyhow::bail!(
            "tmux new-session fehlgeschlagen (Code: {:?})",
            status.code()
        );
    }

    let status = Command::new("tmux")
        .args(["attach-session", "-t", &session_name])
        .status()
        .context("Fehler beim Wechseln zur tmux‑Sitzung")?;
    if !status.success() {
        anyhow::bail!(
            "tmux attach-session fehlgeschlagen (Code: {:?})",
            status.code()
        );
    }

    Ok(true)
}
