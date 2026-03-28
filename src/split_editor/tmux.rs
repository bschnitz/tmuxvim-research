// src/split_editor/tmux.rs
use anyhow::{Context, Result};
use std::env;
use std::path::Path;
use std::process::Command;

use super::common::{self, Multiplexer};

pub struct Tmux;

impl Multiplexer for Tmux {
    fn is_inside(&self) -> bool {
        env::var("TMUX").is_ok()
    }

    fn ensure_session(&self, args: &[String]) -> Result<bool> {
        if self.is_inside() {
            return Ok(false);
        }
        if Command::new("tmux").arg("--version").output().is_err() {
            anyhow::bail!("tmux ist nicht installiert oder nicht im PATH.");
        }

        let command_str = args.join(" ");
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

    fn launch_editor(&self, file_path: &Path, editor_cmd: Option<&str>) -> Result<()> {
        if !self.is_inside() {
            anyhow::bail!("Nicht in tmux – kann kein geteiltes Fenster erzeugen");
        }
        let editor = common::resolve_editor(editor_cmd);
        let cmd = format!("{} \"{}\"", editor, file_path.display());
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
}
