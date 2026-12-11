//! Perfiles de reproducción (modos) del motor.
//!
//! Un perfil no toca el archivo: decide cómo suena al reproducir. Las reglas son puras
//! (sin Android ni E/S) y se prueban aquí. Los valores son propuestas que el dueño debe confirmar:
//!
//! | Perfil     | Ganancia                       | Techo (dBFS) | Mono |
//! |------------|--------------------------------|--------------|------|
//! | Cine       | ninguna                        | —            | no   |
//! | Balanceado | lleva a -23 LUFS (BS.1770)     | —            | no   |
//! | Dormilón   | -6 dB fijos                    | -3           | no   |
//! | Deportes   | lleva a -14 LUFS               | -1           | no   |
//! | Ahorro     | ninguna                        | —            | sí   |
//!
//! Límites: el remuestreo a una tasa menor no está implementado todavía, así que Ahorro solo
//! baja a mono. La ganancia de normalización se limita a +12 dB para no amplificar silencio ni
//! ruido de fondo sin control.

use crate::gosbi::Pcm;
use crate::meta::loud::{Loudness, OBJETIVO_LUFS, SILENCIO_LUFS};

/// Tope de ganancia de normalización, en dB.
pub const GANANCIA_MAX_DB: f64 = 12.0;

/// Los cinco modos de reproducción.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Perfil {
    Ahorro,
    Balanceado,
    Cine,
    Dormilon,
    Deportes,
}

/// Parámetros concretos de un perfil para una pista.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plan {
    /// Ganancia en dB aplicada a todas las muestras.
    pub ganancia_db: f64,
    /// Techo de pico en dBFS; ninguna muestra lo supera.
    pub techo_dbfs: Option<f64>,
    /// Baja a un canal promediando los canales.
    pub mono: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PerfilError {
    /// Las muestras no caben en un número entero de tramas.
    TramasIncompletas,
    /// Profundidad no soportada (solo 16 y 24 bits).
    Profundidad(u8),
    /// Sin canales.
    SinCanales,
}

impl std::fmt::Display for PerfilError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PerfilError::TramasIncompletas => write!(f, "muestras incompletas para los canales"),
            PerfilError::Profundidad(b) => write!(f, "profundidad no soportada: {b} bits"),
            PerfilError::SinCanales => write!(f, "sin canales"),
        }
    }
}

impl std::error::Error for PerfilError {}

/// Ganancia que lleva la pista al objetivo de sonoridad. Sin medida válida, o en silencio,
/// es 0. Nunca pasa de [`GANANCIA_MAX_DB`].
pub fn ganancia_normalizada(objetivo_lufs: f64, sonoridad: Option<&Loudness>) -> f64 {
    match sonoridad {
        Some(l) if l.integrated_lufs.is_finite() && l.integrated_lufs > SILENCIO_LUFS => {
            (objetivo_lufs - f64::from(l.integrated_lufs)).min(GANANCIA_MAX_DB)
        }
        _ => 0.0,
    }
}

/// Plan de un perfil para una pista con su sonoridad medida (si la tiene).
pub fn plan(perfil: Perfil, sonoridad: Option<&Loudness>) -> Plan {
    match perfil {
        Perfil::Cine => Plan { ganancia_db: 0.0, techo_dbfs: None, mono: false },
        Perfil::Balanceado => Plan {
            ganancia_db: ganancia_normalizada(OBJETIVO_LUFS, sonoridad),
            techo_dbfs: None,
            mono: false,
        },
        Perfil::Dormilon => Plan { ganancia_db: -6.0, techo_dbfs: Some(-3.0), mono: false },
        Perfil::Deportes => Plan {
            ganancia_db: ganancia_normalizada(-14.0, sonoridad),
            techo_dbfs: Some(-1.0),
            mono: false,
        },
        Perfil::Ahorro => Plan { ganancia_db: 0.0, techo_dbfs: None, mono: true },
    }
}

/// Aplica un plan a un PCM. Devuelve un PCM nuevo; la entrada no cambia.
pub fn aplica(plan: &Plan, pcm: &Pcm) -> Result<Pcm, PerfilError> {
    if pcm.channels == 0 {
        return Err(PerfilError::SinCanales);
    }
    if pcm.bits != 16 && pcm.bits != 24 {
        return Err(PerfilError::Profundidad(pcm.bits));
    }
    let canales = usize::from(pcm.channels);
    if !pcm.samples.len().is_multiple_of(canales) {
        return Err(PerfilError::TramasIncompletas);
    }

    let escala_max = f64::from((1i32 << (pcm.bits - 1)) - 1);
    let ganancia = 10f64.powf(plan.ganancia_db / 20.0);
    let techo = plan.techo_dbfs.map(|db| (10f64.powf(db / 20.0) * escala_max).min(escala_max));

    let procesa = |x: i32| -> f64 {
        let v = f64::from(x.clamp(-(escala_max as i32), escala_max as i32)) * ganancia;
        match techo {
            Some(t) => v.clamp(-t, t),
            None => v.clamp(-escala_max, escala_max),
        }
    };
    let cuantiza = |v: f64| -> i32 { v.round().clamp(-escala_max, escala_max) as i32 };

    let (canales_salida, muestras) = if plan.mono && canales > 1 {
        let tramas = pcm.samples.len() / canales;
        let mut out = Vec::with_capacity(tramas);
        for trama in pcm.samples.chunks_exact(canales) {
            let suma: f64 = trama.iter().map(|&x| procesa(x)).sum();
            out.push(cuantiza(suma / canales as f64));
        }
        (1u8, out)
    } else {
        (pcm.channels, pcm.samples.iter().map(|&x| cuantiza(procesa(x))).collect())
    };

    Ok(Pcm { sample_rate: pcm.sample_rate, channels: canales_salida, bits: pcm.bits, samples: muestras })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pcm(canales: u8, bits: u8, samples: Vec<i32>) -> Pcm {
        Pcm { sample_rate: 44_100, channels: canales, bits, samples }
    }

    fn medida(lufs: f32) -> Loudness {
        Loudness { integrated_lufs: lufs, sample_peak_dbfs: -1.0, track_gain_db: 0.0 }
    }

    #[test]
    fn cine_no_cambia_nada() {
        let entrada = pcm(2, 24, vec![1, -5, 100_000, -8_000_000]);
        let salida = aplica(&plan(Perfil::Cine, Some(&medida(-30.0))), &entrada).unwrap();
        assert_eq!(salida, entrada);
    }

    #[test]
    fn balanceado_lleva_al_objetivo_con_tope() {
        // -30 LUFS → -23: +7 dB.
        assert!((ganancia_normalizada(OBJETIVO_LUFS, Some(&medida(-30.0))) - 7.0).abs() < 1e-9);
        // -60 LUFS pediría +37 dB; se limita a +12.
        assert_eq!(ganancia_normalizada(OBJETIVO_LUFS, Some(&medida(-60.0))), GANANCIA_MAX_DB);
    }

    #[test]
    fn sin_medida_o_en_silencio_no_hay_ganancia() {
        assert_eq!(ganancia_normalizada(OBJETIVO_LUFS, None), 0.0);
        assert_eq!(ganancia_normalizada(OBJETIVO_LUFS, Some(&medida(SILENCIO_LUFS))), 0.0);
        assert_eq!(ganancia_normalizada(OBJETIVO_LUFS, Some(&medida(f32::NEG_INFINITY))), 0.0);
        assert_eq!(ganancia_normalizada(OBJETIVO_LUFS, Some(&medida(f32::NAN))), 0.0);
    }

    #[test]
    fn dormilon_baja_el_pico_y_respeta_el_techo() {
        let entrada = pcm(1, 24, vec![8_000_000, -8_000_000, 100]);
        let salida = aplica(&plan(Perfil::Dormilon, None), &entrada).unwrap();
        let techo = (10f64.powf(-3.0 / 20.0) * 8_388_607.0).ceil() as i32;
        assert!(salida.samples.iter().all(|x| x.abs() <= techo));
        assert!(salida.samples[0].abs() < entrada.samples[0].abs());
    }

    #[test]
    fn deportes_nunca_supera_el_techo_aunque_suba() {
        let entrada = pcm(1, 16, vec![30_000, -30_000, 1_000]);
        let p = plan(Perfil::Deportes, Some(&medida(-40.0)));
        let salida = aplica(&p, &entrada).unwrap();
        let techo = (10f64.powf(-1.0 / 20.0) * 32_767.0).ceil() as i32;
        assert!(salida.samples.iter().all(|x| x.abs() <= techo));
    }

    #[test]
    fn ahorro_baja_a_mono_promediando() {
        let entrada = pcm(2, 16, vec![1000, 3000, -2000, -4000]);
        let salida = aplica(&plan(Perfil::Ahorro, None), &entrada).unwrap();
        assert_eq!(salida.channels, 1);
        assert_eq!(salida.samples, vec![2000, -3000]);
        assert_eq!(salida.sample_rate, 44_100);
    }

    #[test]
    fn mono_de_entrada_se_queda_igual() {
        let entrada = pcm(1, 16, vec![5, -5]);
        let salida = aplica(&plan(Perfil::Ahorro, None), &entrada).unwrap();
        assert_eq!(salida.samples, entrada.samples);
    }

    #[test]
    fn muestras_fuera_de_rango_no_desbordan() {
        let entrada = pcm(1, 24, vec![i32::MAX, i32::MIN, 0]);
        let p = Plan { ganancia_db: 40.0, techo_dbfs: None, mono: false };
        let salida = aplica(&p, &entrada).unwrap();
        assert!(salida.samples.iter().all(|x| x.abs() <= 8_388_607));
    }

    #[test]
    fn entradas_malas_son_error_no_panic() {
        assert_eq!(
            aplica(&plan(Perfil::Cine, None), &pcm(2, 16, vec![1, 2, 3])),
            Err(PerfilError::TramasIncompletas)
        );
        assert_eq!(
            aplica(&plan(Perfil::Cine, None), &pcm(1, 8, vec![1])),
            Err(PerfilError::Profundidad(8))
        );
        assert_eq!(aplica(&plan(Perfil::Cine, None), &pcm(0, 16, vec![])), Err(PerfilError::SinCanales));
    }
}
