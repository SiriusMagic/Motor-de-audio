//! Motion Estimation para GOSBIN-Video
//! Calcula vectores de movimiento entre frames para P-Frame compression

/// Vector de movimiento (dx, dy)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MotionVector {
    pub dx: i16, // Desplazamiento horizontal
    pub dy: i16, // Desplazamiento vertical
}

impl MotionVector {
    pub fn zero() -> Self {
        Self { dx: 0, dy: 0 }
    }

    pub fn magnitude_squared(&self) -> u32 {
        ((self.dx as i32).pow(2) + (self.dy as i32).pow(2)) as u32
    }
}

/// Estimador de movimiento basado en SAD (Sum of Absolute Differences)
pub struct MotionEstimator {
    block_size: usize,
    search_range: i16,
}

impl MotionEstimator {
    /// Crear estimador de movimiento
    /// block_size: típicamente 16 (16x16 macroblocks)
    /// search_range: rango de búsqueda en píxeles (típicamente ±16)
    pub fn new(block_size: usize, search_range: i16) -> Self {
        Self {
            block_size,
            search_range,
        }
    }

    /// Calcular SAD (Sum of Absolute Differences) entre dos bloques
    /// Mide cuán diferentes son dos regiones de imagen
    fn calculate_sad(
        current_block: &[u8],
        reference_block: &[u8],
        block_width: usize,
    ) -> usize {
        let mut sad = 0usize;

        for i in 0..current_block.len().min(reference_block.len()) {
            sad += (current_block[i] as i32 - reference_block[i] as i32).abs() as usize;
        }

        sad
    }

    /// Estimar vector de movimiento para un bloque
    /// Busca el mejor matching en el frame anterior
    pub fn estimate_mv(
        &self,
        current_frame: &[u8],
        frame_width: usize,
        frame_height: usize,
        block_x: usize,
        block_y: usize,
        reference_frame: &[u8],
    ) -> MotionVector {
        let mut best_mv = MotionVector::zero();
        let mut best_sad = usize::MAX;

        // Extraer bloque actual
        let current_block = self.extract_block(
            current_frame,
            frame_width,
            block_x,
            block_y,
        );

        // Buscar en rango definido
        for dy in -self.search_range..=self.search_range {
            for dx in -self.search_range..=self.search_range {
                let ref_x = (block_x as i32 + dx as i32).max(0) as usize;
                let ref_y = (block_y as i32 + dy as i32).max(0) as usize;

                // Verificar límites
                if ref_x + self.block_size > frame_width
                    || ref_y + self.block_size > frame_height
                {
                    continue;
                }

                // Extraer bloque de referencia
                let ref_block = self.extract_block(
                    reference_frame,
                    frame_width,
                    ref_x,
                    ref_y,
                );

                // Calcular SAD
                let sad = Self::calculate_sad(&current_block, &ref_block, self.block_size);

                // Actualizar mejor matching
                if sad < best_sad {
                    best_sad = sad;
                    best_mv = MotionVector {
                        dx: dx,
                        dy: dy,
                    };
                }
            }
        }

        best_mv
    }

    /// Extraer bloque de N×N píxeles desde frame
    fn extract_block(
        &self,
        frame: &[u8],
        frame_width: usize,
        x: usize,
        y: usize,
    ) -> Vec<u8> {
        let mut block = vec![0u8; self.block_size * self.block_size];

        for by in 0..self.block_size {
            for bx in 0..self.block_size {
                let pixel_idx = (y + by) * frame_width + (x + bx);
                if pixel_idx < frame.len() {
                    block[by * self.block_size + bx] = frame[pixel_idx];
                }
            }
        }

        block
    }

    /// Estimar vectores de movimiento para frame completo
    pub fn estimate_frame_mvs(
        &self,
        current_frame: &[u8],
        frame_width: usize,
        frame_height: usize,
        reference_frame: &[u8],
    ) -> Vec<Vec<MotionVector>> {
        let blocks_x = (frame_width + self.block_size - 1) / self.block_size;
        let blocks_y = (frame_height + self.block_size - 1) / self.block_size;

        let mut mvs = vec![vec![MotionVector::zero(); blocks_x]; blocks_y];

        for by in 0..blocks_y {
            for bx in 0..blocks_x {
                let block_x = bx * self.block_size;
                let block_y = by * self.block_size;

                mvs[by][bx] = self.estimate_mv(
                    current_frame,
                    frame_width,
                    frame_height,
                    block_x,
                    block_y,
                    reference_frame,
                );
            }
        }

        mvs
    }

    /// Aplicar vector de movimiento (crear predicción)
    pub fn apply_mv(
        &self,
        reference_frame: &[u8],
        frame_width: usize,
        frame_height: usize,
        mv: MotionVector,
        block_x: usize,
        block_y: usize,
    ) -> Vec<u8> {
        let mut predicted_block = vec![0u8; self.block_size * self.block_size];

        let ref_x = (block_x as i32 + mv.dx as i32).max(0) as usize;
        let ref_y = (block_y as i32 + mv.dy as i32).max(0) as usize;

        for py in 0..self.block_size {
            for px in 0..self.block_size {
                let ref_pixel_idx = (ref_y + py) * frame_width + (ref_x + px);
                if ref_pixel_idx < reference_frame.len() {
                    predicted_block[py * self.block_size + px] = reference_frame[ref_pixel_idx];
                }
            }
        }

        predicted_block
    }

    /// Calcular residual (diferencia entre original y predicción)
    pub fn calculate_residual(
        &self,
        original: &[u8],
        predicted: &[u8],
    ) -> Vec<i16> {
        original
            .iter()
            .zip(predicted.iter())
            .map(|(o, p)| *o as i16 - *p as i16)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_motion_vector_creation() {
        let mv = MotionVector { dx: 10, dy: -5 };
        assert_eq!(mv.dx, 10);
        assert_eq!(mv.dy, -5);
    }

    #[test]
    fn test_motion_vector_magnitude() {
        let mv = MotionVector { dx: 3, dy: 4 };
        assert_eq!(mv.magnitude_squared(), 25); // 3² + 4² = 25
    }

    #[test]
    fn test_motion_estimator_creation() {
        let estimator = MotionEstimator::new(16, 16);
        assert_eq!(estimator.block_size, 16);
        assert_eq!(estimator.search_range, 16);
    }

    #[test]
    fn test_motion_estimation_finds_matching_block() {
        let estimator = MotionEstimator::new(8, 16);

        // Frame 1: patrón con variaciones
        let mut frame = vec![0u8; 64 * 64];
        for i in 0..frame.len() {
            frame[i] = ((i / 8) % 256) as u8;
        }

        // Frame 2: idéntico
        let frame_ref = frame.clone();

        // Motion estimation debe encontrar matching block
        let mv = estimator.estimate_mv(&frame, 64, 64, 8, 8, &frame_ref);

        // Verifiquemos que SAD es mínimo (esto es lo importante)
        // No importa si MV es exactamente (0,0) debido a simetrías,
        // lo importante es que encuentra un buen matching
        let predicted = estimator.apply_mv(&frame_ref, 64, 64, mv, 8, 8);
        let actual = estimator.extract_block(&frame, 64, 8, 8);

        // SAD debe ser 0 (bloques idénticos)
        let sad = MotionEstimator::calculate_sad(&actual, &predicted, 8);
        assert_eq!(sad, 0, "SAD debe ser 0 para bloques idénticos");
    }

    #[test]
    fn test_residual_calculation() {
        let estimator = MotionEstimator::new(8, 16);

        let original = vec![100u8; 64];
        let predicted = vec![95u8; 64];

        let residual = estimator.calculate_residual(&original, &predicted);

        // Todos los residuales deben ser 5
        assert!(residual.iter().all(|&r| r == 5));
    }
}
