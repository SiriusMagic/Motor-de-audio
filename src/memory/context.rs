//! Contexto de reproducción - determina qué cargar en RAM

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenState {
    On,  // Pantalla encendida - mostrar todo
    Off, // Pantalla apagada - solo audio
}

#[derive(Debug, Clone, Copy)]
pub struct PlaybackContext {
    pub screen_state: ScreenState,
    pub is_foreground: bool,
}

impl PlaybackContext {
    /// ¿Cargar visuales (cover)?
    pub fn should_load_cover(&self) -> bool {
        self.screen_state == ScreenState::On && self.is_foreground
    }

    /// ¿Cargar letras?
    pub fn should_load_lyrics(&self) -> bool {
        self.screen_state == ScreenState::On && self.is_foreground
    }

    /// ¿Cargar metadata (artista, género, etc)?
    pub fn should_load_metadata(&self) -> bool {
        self.screen_state == ScreenState::On && self.is_foreground
    }

    /// Audio SIEMPRE se carga (es lo principal)
    pub fn should_load_audio(&self) -> bool {
        true
    }
}

impl Default for PlaybackContext {
    fn default() -> Self {
        Self {
            screen_state: ScreenState::On,
            is_foreground: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_screen_on_foreground() {
        let ctx = PlaybackContext {
            screen_state: ScreenState::On,
            is_foreground: true,
        };

        assert!(ctx.should_load_audio());
        assert!(ctx.should_load_cover());
        assert!(ctx.should_load_lyrics());
        assert!(ctx.should_load_metadata());
    }

    #[test]
    fn test_screen_off() {
        let ctx = PlaybackContext {
            screen_state: ScreenState::Off,
            is_foreground: false,
        };

        assert!(ctx.should_load_audio());
        assert!(!ctx.should_load_cover());
        assert!(!ctx.should_load_lyrics());
        assert!(!ctx.should_load_metadata());
    }

    #[test]
    fn test_background() {
        let ctx = PlaybackContext {
            screen_state: ScreenState::On,
            is_foreground: false,
        };

        assert!(ctx.should_load_audio());
        assert!(!ctx.should_load_cover()); // No mostrar UI
        assert!(!ctx.should_load_lyrics());
        assert!(!ctx.should_load_metadata());
    }
}
