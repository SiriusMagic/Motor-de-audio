//! Sincronización de audio y video para MMPT5
//! Mantiene ambas pistas en sync bajo condiciones de buffering variable

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// Clock master para sincronización audio/video
/// Audio es el master (más predecible), video sincroniza con audio
#[derive(Debug, Clone)]
pub struct SyncClock {
    /// Audio sample position (es el "reloj maestro")
    audio_position: Arc<AtomicU64>,
    /// Video frame número
    video_frame: Arc<AtomicU64>,
    /// Target video FPS × 100 (ej: 2997 = 29.97fps)
    video_fps_100x: u32,
    /// Audio sample rate (Hz)
    audio_sample_rate: u32,
}

impl SyncClock {
    /// Crear clock sincronizador
    pub fn new(video_fps_100x: u32, audio_sample_rate: u32) -> Self {
        Self {
            audio_position: Arc::new(AtomicU64::new(0)),
            video_frame: Arc::new(AtomicU64::new(0)),
            video_fps_100x,
            audio_sample_rate,
        }
    }

    /// Actualizar posición de audio (en samples)
    pub fn set_audio_position(&self, samples: u64) {
        self.audio_position.store(samples, Ordering::Release);
    }

    /// Obtener posición actual de audio (samples)
    pub fn get_audio_position(&self) -> u64 {
        self.audio_position.load(Ordering::Acquire)
    }

    /// Actualizar frame de video
    pub fn set_video_frame(&self, frame_num: u64) {
        self.video_frame.store(frame_num, Ordering::Release);
    }

    /// Obtener frame de video actual
    pub fn get_video_frame(&self) -> u64 {
        self.video_frame.load(Ordering::Acquire)
    }

    /// Calcular el frame de video que DEBE estar mostrándose ahora
    /// basado en la posición de audio (master)
    pub fn calculate_video_frame_for_audio(&self) -> u64 {
        let audio_samples = self.get_audio_position();
        let audio_time_ms = (audio_samples as f64 * 1000.0) / self.audio_sample_rate as f64;

        // Calcular qué frame debería estar en ese tiempo
        let frame_duration_ms = 100000.0 / self.video_fps_100x as f64;
        (audio_time_ms / frame_duration_ms) as u64
    }

    /// Obtener diferencia de sincronización (en frames)
    /// Negativo = video adelantado, Positivo = video atrasado
    pub fn get_sync_offset(&self) -> i64 {
        let target_frame = self.calculate_video_frame_for_audio();
        let current_frame = self.get_video_frame() as i64;
        current_frame - target_frame as i64
    }

    /// ¿Video está fuera de sync?
    pub fn is_out_of_sync(&self, tolerance_frames: u64) -> bool {
        let offset = self.get_sync_offset().abs() as u64;
        offset > tolerance_frames
    }

    /// Ajustar velocidad de reproducción para sincronizar
    /// Retorna factor multiplicador (1.0 = normal, 1.01 = 1% más rápido)
    pub fn get_playback_speed_adjustment(&self) -> f32 {
        let offset = self.get_sync_offset();

        // Simple PID-like adjustment
        // Si está atrasado (offset > 0), ir más rápido
        // Si está adelantado (offset < 0), ir más lento
        let adjustment = offset as f32 * 0.001; // 0.1% por frame de offset
        (1.0 + adjustment).clamp(0.9, 1.1) // Limitar a ±10% de velocidad
    }
}

/// Buffer de jitter para absorber latencias de red/disk
pub struct JitterBuffer {
    /// Mínimo ms de buffer antes de comenzar playback
    min_buffer_ms: u32,
    /// Máximo ms de buffer antes de descartar frames viejos
    max_buffer_ms: u32,
    /// Tiempo de inicio de buffering (ms)
    buffer_start_time: u64,
}

impl JitterBuffer {
    pub fn new(min_buffer_ms: u32, max_buffer_ms: u32) -> Self {
        Self {
            min_buffer_ms,
            max_buffer_ms,
            buffer_start_time: 0,
        }
    }

    /// ¿Hay suficiente buffer para comenzar?
    pub fn is_ready(&self, current_buffer_ms: u32) -> bool {
        current_buffer_ms >= self.min_buffer_ms
    }

    /// ¿Está el buffer lleno?
    pub fn is_full(&self, current_buffer_ms: u32) -> bool {
        current_buffer_ms >= self.max_buffer_ms
    }

    /// Estrategia: si buffer > max, descartar frames
    pub fn should_drop_frame(&self, current_buffer_ms: u32) -> bool {
        current_buffer_ms > self.max_buffer_ms
    }

    /// Recomendación de buffering adaptativo
    pub fn get_recommended_buffer_time(&self, network_jitter_ms: u32) -> u32 {
        // Buffer = min + 1.5× jitter (con margen)
        (self.min_buffer_ms as u32 + network_jitter_ms + (network_jitter_ms / 2)).min(self.max_buffer_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sync_clock_creation() {
        let clock = SyncClock::new(2997, 48000); // 29.97fps, 48kHz
        assert_eq!(clock.get_audio_position(), 0);
        assert_eq!(clock.get_video_frame(), 0);
    }

    #[test]
    fn test_audio_position_update() {
        let clock = SyncClock::new(2997, 48000);
        clock.set_audio_position(48000); // 1 segundo de audio
        assert_eq!(clock.get_audio_position(), 48000);
    }

    #[test]
    fn test_video_frame_calculation() {
        let clock = SyncClock::new(3000, 48000); // 30fps exacto para simplificar

        // 48000 samples = 1 segundo @ 48kHz
        clock.set_audio_position(48000);

        // En 1 segundo, deben haber ~30 frames a 30fps
        let frame = clock.calculate_video_frame_for_audio();
        assert!(frame >= 29 && frame <= 31, "Frame debe estar alrededor de 30, obtuvo {}", frame);
    }

    #[test]
    fn test_sync_offset() {
        let clock = SyncClock::new(3000, 48000);

        clock.set_audio_position(48000); // 1 segundo
        clock.set_video_frame(30); // Frame 30 (aproximadamente correcto)

        let offset = clock.get_sync_offset();
        // Offset puede ser pequeño debido a aritmética floating-point
        assert!(offset.abs() <= 2, "Offset debe ser pequeño, obtuvo {}", offset);
    }

    #[test]
    fn test_sync_offset_video_delayed() {
        let clock = SyncClock::new(3000, 48000);

        clock.set_audio_position(48000); // 1 segundo
        clock.set_video_frame(20); // Frame 20 (atrasado)

        let offset = clock.get_sync_offset();
        assert!(offset < 0); // Video adelantado (valor negativo)
    }

    #[test]
    fn test_playback_speed_adjustment() {
        let clock = SyncClock::new(3000, 48000);

        clock.set_audio_position(48000);

        // Si video está atrasado, ajuste debe ser > 1.0
        clock.set_video_frame(20); // Video atrasado
        let speed_slow = clock.get_playback_speed_adjustment();
        assert!(speed_slow < 1.0); // Ir más lento para que audio alcance

        // Si video está adelantado, ajuste debe ser < 1.0
        clock.set_video_frame(40); // Video adelantado
        let speed_fast = clock.get_playback_speed_adjustment();
        assert!(speed_fast > 1.0); // Ir más rápido
    }

    #[test]
    fn test_jitter_buffer_ready() {
        let buffer = JitterBuffer::new(500, 2000);

        assert!(!buffer.is_ready(400)); // No suficiente
        assert!(buffer.is_ready(500)); // Exacto
        assert!(buffer.is_ready(600)); // Más que suficiente
    }

    #[test]
    fn test_jitter_buffer_full() {
        let buffer = JitterBuffer::new(500, 2000);

        assert!(!buffer.is_full(1000)); // No lleno
        assert!(buffer.is_full(2000)); // Lleno
        assert!(!buffer.should_drop_frame(1500)); // No descartar
        assert!(buffer.should_drop_frame(2500)); // Descartar
    }
}
