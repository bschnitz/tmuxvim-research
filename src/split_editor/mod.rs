pub mod common;
pub mod tmux;
pub mod screen;
pub mod byobu;
pub mod zellij;

// Re‑exportiere nur die Typen, die tatsächlich von außen benötigt werden.
pub use common::{EditorState, Multiplexer, MultiplexerType, detect_multiplexer, get_active_multiplexer};
pub use tmux::Tmux;
pub use screen::Screen;
pub use byobu::Byobu;
pub use zellij::Zellij;
