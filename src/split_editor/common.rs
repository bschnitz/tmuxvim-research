use anyhow::{Context, Result};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[cfg(feature = "tempfile")]
use tempfile::NamedTempFile;

pub struct EditorState {
    file_path: PathBuf,
    content: String,
    #[cfg(feature = "tempfile")]
    _temp_file: Option<NamedTempFile>,
}

impl EditorState {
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

    pub fn check_changes(&mut self) -> Option<String> {
        if let Ok(new_content) = fs::read_to_string(&self.file_path) {
            if new_content != self.content {
                self.content = new_content.clone();
                return Some(new_content);
            }
        }
        None
    }

    pub fn content(&self) -> &str {
        &self.content
    }

    pub fn path(&self) -> &Path {
        &self.file_path
    }
}

pub trait Multiplexer: Send + Sync {
    fn is_inside(&self) -> bool;
    fn ensure_session(&self, args: &[String]) -> Result<bool>;
    fn launch_editor(&self, file_path: &Path, editor_cmd: Option<&str>) -> Result<()>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MultiplexerType {
    Tmux,
    Screen,
    Byobu,
    Zellij,
}

pub fn detect_multiplexer() -> Option<MultiplexerType> {
    if env::var("TMUX").is_ok() {
        Some(MultiplexerType::Tmux)
    } else if env::var("STY").is_ok() {
        Some(MultiplexerType::Screen)
    } else if env::var("BYOBU_SESSION").is_ok() || env::var("BYOBU_RUN_DIR").is_ok() {
        Some(MultiplexerType::Byobu)
    } else if env::var("ZELLIJ").is_ok() {
        Some(MultiplexerType::Zellij)
    } else {
        None
    }
}

pub fn get_active_multiplexer() -> Option<Box<dyn Multiplexer>> {
    match detect_multiplexer() {
        Some(MultiplexerType::Tmux) => Some(Box::new(crate::split_editor::tmux::Tmux)),
        Some(MultiplexerType::Screen) => Some(Box::new(crate::split_editor::screen::Screen)),
        Some(MultiplexerType::Byobu) => Some(Box::new(crate::split_editor::byobu::Byobu)),
        Some(MultiplexerType::Zellij) => Some(Box::new(crate::split_editor::zellij::Zellij)),
        None => None,
    }
}

pub fn resolve_editor(editor_cmd: Option<&str>) -> String {
    editor_cmd
        .map(String::from)
        .or_else(|| env::var("EDITOR").ok())
        .unwrap_or_else(|| "vi".to_string())
}
