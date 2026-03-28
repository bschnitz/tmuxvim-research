use anyhow::{Context, Result};
use std::env;
use std::path::Path;
use std::process::Command;

use super::common::{self, Multiplexer};

/// Repräsentiert screen als Multiplexer.
pub struct Screen;

impl Multiplexer for Screen {
    fn is_inside(&self) -> bool {
        env::var("STY").is_ok()
    }

    fn ensure_session(&self, args: &[String]) -> Result<bool> {
        if self.is_inside() {
            return Ok(false);
        }
        if Command::new("screen").arg("--version").output().is_err() {
            anyhow::bail!("screen ist nicht installiert oder nicht im PATH.");
        }
        use std::time::SystemTime;
        let timestamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let session_name = format!("ratatui-app-{}", timestamp);

        let app_command = args.join(" ");
        let status = Command::new("screen")
            .args(["-S", &session_name, "-d", "-m", &app_command])
            .status()
            .context("Fehler beim Starten der neuen screen‑Sitzung")?;
        if !status.success() {
            anyhow::bail!(
                "screen -S -d -m fehlgeschlagen (Code: {:?})",
                status.code()
            );
        }

        let status = Command::new("screen")
            .args(["-r", &session_name])
            .status()
            .context("Fehler beim Wechseln zur screen‑Sitzung")?;
        if !status.success() {
            anyhow::bail!("screen -r fehlgeschlagen (Code: {:?})", status.code());
        }

        Ok(true)
    }

    fn launch_editor(&self, file_path: &Path, editor_cmd: Option<&str>) -> Result<()> {
        if !self.is_inside() {
            anyhow::bail!("Nicht in screen – kann kein neues Fenster erzeugen");
        }
        let editor = common::resolve_editor(editor_cmd);
        let cmd = format!("{} \"{}\"", editor, file_path.display());
        let status = Command::new("screen")
            .args(["-X", "screen", &cmd])
            .status()
            .context("Fehler beim Ausführen von 'screen -X screen'")?;
        if !status.success() {
            anyhow::bail!(
                "screen -X screen fehlgeschlagen (Code: {:?})",
                status.code()
            );
        }
        Ok(())
    }
}
