use std::path::Path;
use thiserror::Error;

pub const UF2_MAGIC_START0: u32 = 0x0A324655; // "UF2\n"
pub const UF2_MAGIC_START1: u32 = 0x9E5D5157;
pub const UF2_MAGIC_END: u32 = 0x0AB16F30;
pub const UF2_FLAG_FAMILY_ID_PRESENT: u32 = 0x0000_2000;

pub const FAMILY_RP2040: u32 = 0xE48B_FF56;
pub const FAMILY_RP2350_ARM_S: u32 = 0xE48B_FF59;
pub const FAMILY_RP2350_RISCV: u32 = 0xE48B_FF5A;
pub const FAMILY_SAMD21: u32 = 0x68ED_2B88;

const PAYLOAD_SIZE: usize = 256;

#[derive(Debug, Error)]
pub enum Uf2Error {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Invalid 32-bit little-endian ELF file: {0}")]
    InvalidElf(&'static str),
    #[error("ELF contains no loadable PT_LOAD segments")]
    NoLoadableSegments,
}

pub fn family_id_for_board(board_id: &str) -> u32 {
    match board_id {
        "rpi-pico-2" => FAMILY_RP2350_ARM_S,
        "arduino-nano-33-iot" => FAMILY_SAMD21,
        _ => FAMILY_RP2040,
    }
}

/// Convert a 32-bit little-endian ELF binary into a UF2 byte image ready for Raspberry Pi Pico / Pico 2 BOOTSEL drives.
pub fn elf_bytes_to_uf2(elf: &[u8], family_id: u32) -> Result<Vec<u8>, Uf2Error> {
    if elf.len() < 52 {
        return Err(Uf2Error::InvalidElf("file shorter than ELF32 header"));
    }
    if &elf[0..4] != b"\x7fELF" {
        return Err(Uf2Error::InvalidElf("missing ELF magic"));
    }
    if elf[4] != 1 {
        return Err(Uf2Error::InvalidElf("expected 32-bit ELF (ELFCLASS32)"));
    }
    if elf[5] != 1 {
        return Err(Uf2Error::InvalidElf("expected little-endian ELF"));
    }

    let phoff = read_u32_le(elf, 28) as usize;
    let phentsize = read_u16_le(elf, 42) as usize;
    let phnum = read_u16_le(elf, 44) as usize;

    if phentsize < 32 {
        return Err(Uf2Error::InvalidElf("invalid program header entry size"));
    }

    let mut chunks: Vec<(u32, Vec<u8>)> = Vec::new();
    for idx in 0..phnum {
        let off = phoff + idx * phentsize;
        if off + 32 > elf.len() {
            return Err(Uf2Error::InvalidElf("program header out of bounds"));
        }
        let p_type = read_u32_le(elf, off);
        if p_type != 1 {
            // PT_LOAD = 1
            continue;
        }
        let p_offset = read_u32_le(elf, off + 4) as usize;
        let p_vaddr = read_u32_le(elf, off + 8);
        let p_paddr = read_u32_le(elf, off + 12);
        let p_filesz = read_u32_le(elf, off + 16) as usize;

        if p_filesz == 0 {
            continue;
        }
        if p_offset + p_filesz > elf.len() {
            return Err(Uf2Error::InvalidElf("segment data out of bounds"));
        }

        let base_addr = if p_paddr != 0 { p_paddr } else { p_vaddr };
        let seg = &elf[p_offset..p_offset + p_filesz];

        let mut pos = 0usize;
        while pos < seg.len() {
            let take = (seg.len() - pos).min(PAYLOAD_SIZE);
            chunks.push((base_addr + pos as u32, seg[pos..pos + take].to_vec()));
            pos += take;
        }
    }

    if chunks.is_empty() {
        return Err(Uf2Error::NoLoadableSegments);
    }

    let total_blocks = chunks.len() as u32;
    let mut out = Vec::with_capacity(chunks.len() * 512);

    for (block_no, (addr, data)) in chunks.into_iter().enumerate() {
        let mut block = [0u8; 512];
        write_u32_le(&mut block, 0, UF2_MAGIC_START0);
        write_u32_le(&mut block, 4, UF2_MAGIC_START1);
        write_u32_le(&mut block, 8, UF2_FLAG_FAMILY_ID_PRESENT);
        write_u32_le(&mut block, 12, addr);
        write_u32_le(&mut block, 16, data.len() as u32);
        write_u32_le(&mut block, 20, block_no as u32);
        write_u32_le(&mut block, 24, total_blocks);
        write_u32_le(&mut block, 28, family_id);
        block[32..32 + data.len()].copy_from_slice(&data);
        write_u32_le(&mut block, 508, UF2_MAGIC_END);
        out.extend_from_slice(&block);
    }

    Ok(out)
}

pub fn convert_elf_file_to_uf2(
    elf_path: &Path,
    uf2_out_path: &Path,
    family_id: u32,
) -> Result<usize, Uf2Error> {
    let bytes = std::fs::read(elf_path)?;
    let uf2 = elf_bytes_to_uf2(&bytes, family_id)?;
    let blocks = uf2.len() / 512;
    std::fs::write(uf2_out_path, &uf2)?;
    Ok(blocks)
}

fn read_u16_le(buf: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([buf[off], buf[off + 1]])
}

fn read_u32_le(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

fn write_u32_le(buf: &mut [u8], off: usize, val: u32) {
    buf[off..off + 4].copy_from_slice(&val.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_minimal_elf32_to_valid_uf2() {
        // Construct a minimal 32-bit LE ELF with 1 PT_LOAD segment containing 300 bytes
        let mut elf = vec![0u8; 52 + 32 + 300];
        elf[0..4].copy_from_slice(b"\x7fELF");
        elf[4] = 1; // ELFCLASS32
        elf[5] = 1; // ELFDATA2LSB
        write_u32_le(&mut elf, 28, 52); // e_phoff
        elf[42..44].copy_from_slice(&32u16.to_le_bytes()); // e_phentsize
        elf[44..46].copy_from_slice(&1u16.to_le_bytes()); // e_phnum

        // Program header at offset 52
        write_u32_le(&mut elf, 52, 1); // PT_LOAD
        write_u32_le(&mut elf, 56, 84); // p_offset
        write_u32_le(&mut elf, 60, 0x1000_0000); // p_vaddr
        write_u32_le(&mut elf, 64, 0x1000_0000); // p_paddr
        write_u32_le(&mut elf, 68, 300); // p_filesz
        write_u32_le(&mut elf, 72, 300); // p_memsz

        for i in 0..300 {
            elf[84 + i] = (i & 0xFF) as u8;
        }

        let uf2 = elf_bytes_to_uf2(&elf, FAMILY_RP2040).expect("valid uf2");
        assert_eq!(uf2.len(), 2 * 512);
        assert_eq!(read_u32_le(&uf2, 0), UF2_MAGIC_START0);
        assert_eq!(read_u32_le(&uf2, 4), UF2_MAGIC_START1);
        assert_eq!(read_u32_le(&uf2, 12), 0x1000_0000);
        assert_eq!(read_u32_le(&uf2, 24), 2);
        assert_eq!(read_u32_le(&uf2, 28), FAMILY_RP2040);
        assert_eq!(read_u32_le(&uf2, 508), UF2_MAGIC_END);
        assert_eq!(read_u32_le(&uf2, 512 + 12), 0x1000_0100);
        assert_eq!(read_u32_le(&uf2, 512 + 16), 44);
    }
}
