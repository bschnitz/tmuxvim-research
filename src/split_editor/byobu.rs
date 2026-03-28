use anyhow::{Context, Result};
use std::env;
use std::path::Path;
use std::process::Command;

use super::common::{self, Multiplexer};

/// Repräsentiert byobu als Multiplexer.
pub struct Byobu;

impl Multiplexer for Byobu {
    fn is_inside(&self) -> bool {
        env::var("BYOBU_SESSION").is_ok() || env::var("BYOBU_RUN_DIR").is_ok()
    }

    fn ensure_session(&self, args: &[String]) -> Result<bool> {
        let app_command = args.join(" ");
        if self.is_inside() {
            return Ok(false);
        }
        if Command::new("byobu").arg("--version").output().is_err() {
            anyhow::bail!("byobu ist nicht installiert oder nicht im PATH.");
        }
        use std::time::SystemTime;
        let timestamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let session_name = format!("ratatui-app-{}", timestamp);

        let status = Command::new("byobu")
            .args(["new-session", "-d", "-s", &session_name, &app_command])
            .status()
            .context("Fehler beim Starten der neuen byobu‑Sitzung")?;
        if !status.success() {
            anyhow::bail!(
                "byobu new-session fehlgeschlagen (Code: {:?})",
                status.code()
            );
        }

        let status = Command::new("byobu")
            .args(["attach", "-t", &session_name])
            .status()
            .context("Fehler beim Wechseln zur byobu‑Sitzung")?;
        if !status.success() {
            anyhow::bail!("byobu attach fehlgeschlagen (Code: {:?})", status.code());
        }

        Ok(true)
    }

    fn launch_editor(&self, file_path: &Path, editor_cmd: Option<&str>) -> Result<()> {
        if !self.is_inside() {
            anyhow::bail!("Nicht in byobu – kann kein Fenster teilen");
        }
        let editor = common::resolve_editor(editor_cmd);
        let cmd = format!("{} \"{}\"", editor, file_path.display());
        let status = Command::new("byobu")
            .args(["split-window", "-h", "-p", "50", &cmd])
            .status()
            .context("Fehler beim Ausführen von 'byobu split-window'")?;
        if !status.success() {
            anyhow::bail!(
                "byobu split-window fehlgeschlagen (Code: {:?})",
                status.code()
            );
        }
        Ok(())
    }
}
