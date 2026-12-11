//! Escritor por partes del contenedor MMPT v2: para archivos grandes (vídeo `.mmpt5`) que no caben en memoria.
//!
//! Mismo formato que [`crate::v2::write`] con la tabla al final: cabecera, bloques en orden y tabla. Un bloque
//! se puede escribir entero ([`Escritor::bloque`]) o por trozos ([`Escritor::abre`], [`Escritor::escribe`],
//! [`Escritor::cierra`]); su longitud y su CRC se calculan al cerrarlo. [`Escritor::termina`] escribe la tabla y
//! la cabecera. HEAD, si lo hay, debe ser el primer bloque (queda dentro de los primeros 4 KB).

use std::io::{self, Seek, SeekFrom, Write};

use crate::v2::{
    check_type, crc32_sigue, write_header, Block, BLOCK_HEADER_LEN, ENTRY_LEN, HEADER_LEN,
    HEAD_WINDOW, PROFILE_MUSIC, PROFILE_VIDEO,
};

/// Bloque abierto: tipo, desplazamiento de su cabecera, longitud y CRC hasta ahora.
struct Abierto {
    ty: [u8; 4],
    off: u64,
    len: u64,
    crc: u32,
}

/// Escritor de un contenedor v2 sobre cualquier destino con `Write + Seek`.
pub struct Escritor<W: Write + Seek> {
    w: W,
    perfil: u8,
    pos: u64,
    tabla: Vec<([u8; 4], u64, u64, u32)>,
    head_off: u64,
    abierto: Option<Abierto>,
}

fn invalido(m: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, m)
}

impl<W: Write + Seek> Escritor<W> {
    /// Empieza el archivo: deja sitio para la cabecera.
    pub fn new(mut w: W, perfil: u8) -> io::Result<Self> {
        if perfil != PROFILE_MUSIC && perfil != PROFILE_VIDEO {
            return Err(invalido("perfil no válido"));
        }
        w.write_all(&[0u8; HEADER_LEN])?;
        Ok(Escritor { w, perfil, pos: HEADER_LEN as u64, tabla: Vec::new(), head_off: 0, abierto: None })
    }

    /// Escribe un bloque completo.
    pub fn bloque(&mut self, b: &Block<'_>) -> io::Result<()> {
        self.abre(b.ty, b.flags, b.version)?;
        self.escribe(b.payload)?;
        self.cierra()
    }

    /// Abre un bloque nuevo; su carga llega con [`Escritor::escribe`].
    pub fn abre(&mut self, ty: [u8; 4], flags: u8, version: u8) -> io::Result<()> {
        if self.abierto.is_some() {
            return Err(invalido("ya hay un bloque abierto"));
        }
        check_type(ty).map_err(|_| invalido("tipo de bloque no válido"))?;
        if ty == *b"HEAD" {
            if !self.tabla.is_empty() || self.head_off != 0 {
                return Err(invalido("HEAD debe ser el primer bloque"));
            }
            self.head_off = self.pos;
        }
        let mut cab = [0u8; BLOCK_HEADER_LEN];
        cab[..4].copy_from_slice(&ty);
        cab[4] = flags;
        cab[5] = version;
        self.w.write_all(&cab)?;
        self.abierto = Some(Abierto { ty, off: self.pos, len: 0, crc: 0xFFFF_FFFF });
        self.pos += BLOCK_HEADER_LEN as u64;
        Ok(())
    }

    /// Añade bytes a la carga del bloque abierto.
    pub fn escribe(&mut self, datos: &[u8]) -> io::Result<()> {
        let a = self.abierto.as_mut().ok_or_else(|| invalido("no hay bloque abierto"))?;
        self.w.write_all(datos)?;
        a.len += datos.len() as u64;
        a.crc = crc32_sigue(a.crc, datos);
        self.pos += datos.len() as u64;
        Ok(())
    }

    /// Bytes de carga que lleva el bloque abierto (para desplazamientos dentro de él).
    pub fn largo_abierto(&self) -> u64 {
        self.abierto.as_ref().map_or(0, |a| a.len)
    }

    /// Cierra el bloque abierto: escribe su longitud en su cabecera.
    pub fn cierra(&mut self) -> io::Result<()> {
        let a = self.abierto.take().ok_or_else(|| invalido("no hay bloque abierto"))?;
        if a.ty == *b"HEAD" && a.off + BLOCK_HEADER_LEN as u64 + a.len > HEAD_WINDOW as u64 {
            return Err(invalido("HEAD fuera de los primeros 4 KB"));
        }
        self.w.seek(SeekFrom::Start(a.off + 8))?;
        self.w.write_all(&a.len.to_le_bytes())?;
        self.w.seek(SeekFrom::Start(self.pos))?;
        self.tabla.push((a.ty, a.off, a.len, !a.crc));
        Ok(())
    }

    /// Escribe la tabla y la cabecera, y devuelve el destino.
    pub fn termina(mut self) -> io::Result<W> {
        if self.abierto.is_some() {
            return Err(invalido("queda un bloque abierto"));
        }
        let tabla_off = self.pos;
        let mut tabla = vec![0u8; self.tabla.len() * ENTRY_LEN];
        for (i, (ty, off, len, crc)) in self.tabla.iter().enumerate() {
            let e = i * ENTRY_LEN;
            tabla[e..e + 4].copy_from_slice(ty);
            tabla[e + 4..e + 12].copy_from_slice(&off.to_le_bytes());
            tabla[e + 12..e + 20].copy_from_slice(&len.to_le_bytes());
            tabla[e + 20..e + 24].copy_from_slice(&crc.to_le_bytes());
        }
        self.w.write_all(&tabla)?;
        let mut cab = [0u8; HEADER_LEN];
        write_header(&mut cab, self.perfil, 0, self.tabla.len(), tabla_off as usize, self.head_off);
        self.w.seek(SeekFrom::Start(0))?;
        self.w.write_all(&cab)?;
        self.w.seek(SeekFrom::End(0))?;
        self.w.flush()?;
        Ok(self.w)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v2::{self, crc32};
    use std::io::Cursor;

    fn bloques<'a>(grande: &'a [u8]) -> Vec<Block<'a>> {
        vec![
            Block { ty: *b"HEAD", flags: v2::BLOCK_CRITICAL, version: 1, payload: b"ficha" },
            Block { ty: *b"TAGS", flags: 0, version: 1, payload: b"" },
            Block { ty: *b"VIDF", flags: v2::BLOCK_CRITICAL, version: 1, payload: grande },
        ]
    }

    #[test]
    fn igual_que_escribir_en_memoria() {
        let grande: Vec<u8> = (0..100_000u32).map(|i| (i * 7 + i / 300) as u8).collect();
        let esperado = v2::write(PROFILE_VIDEO, 0, &bloques(&grande)).unwrap();

        let mut e = Escritor::new(Cursor::new(Vec::new()), PROFILE_VIDEO).unwrap();
        let bs = bloques(&grande);
        e.bloque(&bs[0]).unwrap();
        e.bloque(&bs[1]).unwrap();
        e.abre(*b"VIDF", v2::BLOCK_CRITICAL, 1).unwrap();
        for trozo in grande.chunks(777) {
            e.escribe(trozo).unwrap();
        }
        assert_eq!(e.largo_abierto(), grande.len() as u64);
        e.cierra().unwrap();
        let hecho = e.termina().unwrap().into_inner();
        assert_eq!(hecho, esperado);
        let c = v2::Mmpt2::open(&hecho).unwrap();
        assert_eq!(c.block(*b"VIDF").unwrap().payload, &grande[..]);
    }

    #[test]
    fn crc_por_partes() {
        let d: Vec<u8> = (0..1000u32).map(|i| (i * 31) as u8).collect();
        let mut s = 0xFFFF_FFFF;
        for t in d.chunks(13) {
            s = crc32_sigue(s, t);
        }
        assert_eq!(!s, crc32(&d));
    }

    #[test]
    fn usos_malos() {
        assert!(Escritor::new(Cursor::new(Vec::new()), 3).is_err());
        let mut e = Escritor::new(Cursor::new(Vec::new()), PROFILE_MUSIC).unwrap();
        assert!(e.escribe(b"x").is_err());
        assert!(e.cierra().is_err());
        e.abre(*b"TAGS", 0, 1).unwrap();
        assert!(e.abre(*b"TAGS", 0, 1).is_err());
        e.cierra().unwrap();
        assert!(e.abre(*b"HEAD", 0, 1).is_err(), "HEAD tras otro bloque");
        assert!(e.abre(*b"tags", 0, 1).is_err());
        e.abre(*b"WAVE", 0, 1).unwrap();
        assert!(e.termina().is_err(), "bloque sin cerrar");
    }
}
