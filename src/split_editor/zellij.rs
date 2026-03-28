use anyhow::{Context, Result};
use std::env;
use std::io::Write;
use std::path::Path;
use std::process::Command;
use tempfile::NamedTempFile;

use super::common::{self, Multiplexer};

pub struct Zellij;

impl Multiplexer for Zellij {
    fn is_inside(&self) -> bool {
        env::var("ZELLIJ").is_ok()
    }

    fn ensure_session(&self, args: &[String]) -> Result<bool> {
        if self.is_inside() {
            return Ok(false);
        }
        if Command::new("zellij").arg("--version").output().is_err() {
            anyhow::bail!("zellij ist nicht installiert oder nicht im PATH.");
        }

        // Temporäre Layout‑Datei im KDL‑Format erstellen
        let mut layout_file = NamedTempFile::new()
            .context("Kann temporäre Layout-Datei nicht erstellen")?;
        let command_str = args.join(" ");
        let layout_content = format!(
            "layout {{
                tab {{
                    pane command=\"{}\"
                }}
            }}",
            command_str
        );
        layout_file
            .write_all(layout_content.as_bytes())
            .context("Fehler beim Schreiben der Layout-Datei")?;
        let layout_path = layout_file.path().to_path_buf();

        // Zellij mit Layout starten (blockiert, bis Sitzung beendet wird)
        let status = Command::new("zellij")
            .args(["--layout", &layout_path.to_string_lossy()])
            .status()
            .context("Fehler beim Starten von zellij mit Layout")?;
        if !status.success() {
            anyhow::bail!(
                "zellij --layout fehlgeschlagen (Code: {:?})",
                status.code()
            );
        }

        // layout_file wird beim Verlassen des Scopes gelöscht (nachdem zellij beendet wurde)
        Ok(true)
    }

    fn launch_editor(&self, file_path: &Path, editor_cmd: Option<&str>) -> Result<()> {
        if !self.is_inside() {
            anyhow::bail!("Nicht in zellij – kann keine neue Pane erzeugen");
        }
        let editor = common::resolve_editor(editor_cmd);
        let file_path_str = file_path
            .to_str()
            .context("Ungültiger Dateipfad")?;

        let status = Command::new("zellij")
            .args([
                "action",
                "new-pane",
                "-d",
                "right",
                "--",
                &editor,
                file_path_str,
            ])
            .status()
            .context("Fehler beim Ausführen von 'zellij action new-pane'")?;
        if !status.success() {
            anyhow::bail!(
                "zellij new-pane fehlgeschlagen (Code: {:?})",
                status.code()
            );
        }
        Ok(())
    }
}
