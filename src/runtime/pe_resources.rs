//! Pure-Rust FIPS 180-4 SHA-256 and ECMA-335 PE/CLI ManifestResource reader.
//! Reads embedded managed resources directly from .NET assemblies without loading
//! client DLLs or requiring a .NET runtime.

use crate::runtime::{BackendError, Res};

const SHA256_H0: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];

const SHA256_K: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

fn sha256_compress(state: &mut [u32; 8], block: &[u8; 64]) {
    let mut w = [0u32; 64];
    for (word, chunk) in w.iter_mut().take(16).zip(block.chunks_exact(4)) {
        *word = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
    }
    for i in 16..64 {
        let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
        let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16]
            .wrapping_add(s0)
            .wrapping_add(w[i - 7])
            .wrapping_add(s1);
    }

    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
    for i in 0..64 {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ ((!e) & g);
        let temp1 = h
            .wrapping_add(s1)
            .wrapping_add(ch)
            .wrapping_add(SHA256_K[i])
            .wrapping_add(w[i]);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let temp2 = s0.wrapping_add(maj);

        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(temp1);
        d = c;
        c = b;
        b = a;
        a = temp1.wrapping_add(temp2);
    }

    state[0] = state[0].wrapping_add(a);
    state[1] = state[1].wrapping_add(b);
    state[2] = state[2].wrapping_add(c);
    state[3] = state[3].wrapping_add(d);
    state[4] = state[4].wrapping_add(e);
    state[5] = state[5].wrapping_add(f);
    state[6] = state[6].wrapping_add(g);
    state[7] = state[7].wrapping_add(h);
}

pub fn sha256_hex(data: &[u8]) -> String {
    let mut state = SHA256_H0;
    let mut chunks = data.chunks_exact(64);
    for chunk in chunks.by_ref() {
        let block: &[u8; 64] = chunk.try_into().expect("64-byte SHA-256 block");
        sha256_compress(&mut state, block);
    }

    let rem = chunks.remainder();
    let mut tail = [0u8; 128];
    tail[..rem.len()].copy_from_slice(rem);
    tail[rem.len()] = 0x80;
    let total_len = if rem.len() < 56 { 64 } else { 128 };
    let bit_len = (data.len() as u64).wrapping_mul(8);
    tail[total_len - 8..total_len].copy_from_slice(&bit_len.to_be_bytes());

    let first: &[u8; 64] = tail[..64].try_into().expect("first tail block");
    sha256_compress(&mut state, first);
    if total_len == 128 {
        let second: &[u8; 64] = tail[64..128].try_into().expect("second tail block");
        sha256_compress(&mut state, second);
    }

    let mut out = String::with_capacity(64);
    for word in state {
        use std::fmt::Write;
        let _ = write!(&mut out, "{word:08x}");
    }
    out
}

#[derive(Debug, Clone)]
pub struct ManifestResourceEntry {
    pub name: String,
    pub offset: u32,
    pub is_external: bool,
}

#[derive(Debug)]
pub struct ManifestResources<'a> {
    pub entries: Vec<ManifestResourceEntry>,
    resources_data: &'a [u8],
}

impl<'a> ManifestResources<'a> {
    pub fn payload(&self, entry: &ManifestResourceEntry) -> Res<&'a [u8]> {
        if entry.is_external {
            return Err(catalog_err(format!("External resource: {}", entry.name)));
        }
        let offset = entry.offset as usize;
        if offset > self.resources_data.len().saturating_sub(4) {
            return Err(catalog_err("Invalid resource offset."));
        }
        let size = i32::from_le_bytes(
            self.resources_data[offset..offset + 4]
                .try_into()
                .expect("4-byte resource size"),
        );
        if size < 0 {
            return Err(catalog_err("Invalid resource length."));
        }
        let size = size as usize;
        let end = offset
            .checked_add(4)
            .and_then(|start| start.checked_add(size))
            .ok_or_else(|| catalog_err("Invalid resource length."))?;
        if end > self.resources_data.len() {
            return Err(catalog_err("Invalid resource length."));
        }
        Ok(&self.resources_data[offset + 4..end])
    }
}

fn catalog_err(message: impl Into<String>) -> BackendError {
    BackendError::new("PARAMETER_CATALOG_FAILED", message)
}

fn read_u16(bytes: &[u8], offset: usize) -> Res<u16> {
    let slice = bytes
        .get(offset..offset + 2)
        .ok_or_else(|| catalog_err("Truncated PE/CLI metadata."))?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32(bytes: &[u8], offset: usize) -> Res<u32> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| catalog_err("Truncated PE/CLI metadata."))?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u64(bytes: &[u8], offset: usize) -> Res<u64> {
    let slice = bytes
        .get(offset..offset + 8)
        .ok_or_else(|| catalog_err("Truncated PE/CLI metadata."))?;
    Ok(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn read_index(bytes: &[u8], offset: usize, width: usize) -> Res<u32> {
    match width {
        2 => Ok(u32::from(read_u16(bytes, offset)?)),
        4 => read_u32(bytes, offset),
        _ => Err(catalog_err("Invalid metadata index width.")),
    }
}

#[derive(Clone, Copy)]
struct Section {
    virtual_size: u32,
    virtual_address: u32,
    size_of_raw_data: u32,
    pointer_to_raw_data: u32,
}

fn rva_slice<'a>(bytes: &'a [u8], sections: &[Section], rva: u32, size: u32) -> Res<&'a [u8]> {
    if size == 0 {
        return Ok(&[]);
    }
    for section in sections {
        let span = section.virtual_size.max(section.size_of_raw_data);
        let Some(delta) = rva.checked_sub(section.virtual_address) else {
            continue;
        };
        if delta >= span {
            continue;
        }
        let end_in_section = delta
            .checked_add(size)
            .ok_or_else(|| catalog_err("RVA range overflow."))?;
        if end_in_section > section.size_of_raw_data {
            return Err(catalog_err("CLI directory extends past section raw data."));
        }
        let file_start = (section.pointer_to_raw_data as usize)
            .checked_add(delta as usize)
            .ok_or_else(|| catalog_err("File offset overflow."))?;
        let file_end = file_start
            .checked_add(size as usize)
            .ok_or_else(|| catalog_err("File range overflow."))?;
        return bytes
            .get(file_start..file_end)
            .ok_or_else(|| catalog_err("CLI directory extends past end of file."));
    }
    Err(catalog_err("Unable to map CLI RVA to PE section."))
}

fn read_strings_entry(strings_heap: &[u8], offset: u32) -> Res<String> {
    let start = offset as usize;
    let tail = strings_heap
        .get(start..)
        .ok_or_else(|| catalog_err("ManifestResource name offset out of bounds."))?;
    let end = tail
        .iter()
        .position(|&b| b == 0)
        .ok_or_else(|| catalog_err("Unterminated string in #Strings heap."))?;
    std::str::from_utf8(&tail[..end])
        .map(ToOwned::to_owned)
        .map_err(|_| catalog_err("Invalid UTF-8 in #Strings heap."))
}

fn table_row_size(table: usize, rows: &[u32; 64], heap_sizes: u8) -> Res<usize> {
    let str_sz = if (heap_sizes & 0x01) != 0 { 4 } else { 2 };
    let guid_sz = if (heap_sizes & 0x02) != 0 { 4 } else { 2 };
    let blob_sz = if (heap_sizes & 0x04) != 0 { 4 } else { 2 };
    let tbl = |id: usize| -> usize {
        if rows[id] < 65_536 {
            2
        } else {
            4
        }
    };
    let coded = |tag_bits: u32, targets: &[usize]| -> usize {
        let max_rows = targets.iter().map(|&t| rows[t]).max().unwrap_or(0);
        if max_rows < (1u32 << (16 - tag_bits)) {
            2
        } else {
            4
        }
    };

    let type_def_or_ref = coded(2, &[0x02, 0x01, 0x1B]);
    let has_constant = coded(2, &[0x04, 0x08, 0x17]);
    let has_custom_attribute = coded(
        5,
        &[
            0x06, 0x04, 0x01, 0x02, 0x08, 0x09, 0x0A, 0x00, 0x0E, 0x17, 0x14, 0x11, 0x1A, 0x1B,
            0x20, 0x23, 0x26, 0x27, 0x28, 0x2A, 0x2C, 0x2B,
        ],
    );
    let has_field_marshal = coded(1, &[0x04, 0x08]);
    let has_decl_security = coded(2, &[0x02, 0x06, 0x20]);
    let member_ref_parent = coded(3, &[0x02, 0x01, 0x1A, 0x06, 0x1B]);
    let has_semantics = coded(1, &[0x14, 0x17]);
    let method_def_or_ref = coded(1, &[0x06, 0x0A]);
    let member_forwarded = coded(1, &[0x04, 0x06]);
    let implementation = coded(2, &[0x26, 0x23, 0x27]);
    let custom_attribute_type = coded(3, &[0x06, 0x0A]);
    let resolution_scope = coded(2, &[0x00, 0x1A, 0x23, 0x01]);

    let size = match table {
        0x00 => 2 + str_sz + 3 * guid_sz,      // Module
        0x01 => resolution_scope + 2 * str_sz, // TypeRef
        0x02 => 4 + 2 * str_sz + type_def_or_ref + tbl(0x04) + tbl(0x06), // TypeDef
        0x03 => tbl(0x04),                     // FieldPtr
        0x04 => 2 + str_sz + blob_sz,          // Field
        0x05 => tbl(0x06),                     // MethodPtr
        0x06 => 8 + str_sz + blob_sz + tbl(0x08), // MethodDef
        0x07 => tbl(0x08),                     // ParamPtr
        0x08 => 4 + str_sz,                    // Param
        0x09 => tbl(0x02) + type_def_or_ref,   // InterfaceImpl
        0x0A => member_ref_parent + str_sz + blob_sz, // MemberRef
        0x0B => 2 + has_constant + blob_sz,    // Constant
        0x0C => has_custom_attribute + custom_attribute_type + blob_sz, // CustomAttribute
        0x0D => has_field_marshal + blob_sz,   // FieldMarshal
        0x0E => 2 + has_decl_security + blob_sz, // DeclSecurity
        0x0F => 6 + tbl(0x02),                 // ClassLayout
        0x10 => 4 + tbl(0x04),                 // FieldLayout
        0x11 => blob_sz,                       // StandAloneSig
        0x12 => tbl(0x02) + tbl(0x14),         // EventMap
        0x13 => tbl(0x14),                     // EventPtr
        0x14 => 2 + str_sz + type_def_or_ref,  // Event
        0x15 => tbl(0x02) + tbl(0x17),         // PropertyMap
        0x16 => tbl(0x17),                     // PropertyPtr
        0x17 => 2 + str_sz + blob_sz,          // Property
        0x18 => 2 + tbl(0x06) + has_semantics, // MethodSemantics
        0x19 => tbl(0x02) + 2 * method_def_or_ref, // MethodImpl
        0x1A => str_sz,                        // ModuleRef
        0x1B => blob_sz,                       // TypeSpec
        0x1C => 2 + member_forwarded + str_sz + tbl(0x1A), // ImplMap
        0x1D => 4 + tbl(0x04),                 // FieldRVA
        0x1E => 8,                             // ENCLog
        0x1F => 4,                             // ENCMap
        0x20 => 16 + blob_sz + 2 * str_sz,     // Assembly
        0x21 => 4,                             // AssemblyProcessor
        0x22 => 12,                            // AssemblyOS
        0x23 => 12 + 2 * blob_sz + 2 * str_sz, // AssemblyRef
        0x24 => 4 + tbl(0x23),                 // AssemblyRefProcessor
        0x25 => 12 + tbl(0x23),                // AssemblyRefOS
        0x26 => 4 + str_sz + blob_sz,          // File
        0x27 => 8 + 2 * str_sz + implementation, // ExportedType
        0x28 => 8 + str_sz + implementation,   // ManifestResource
        _ => {
            return Err(catalog_err(format!(
                "Unsupported metadata table: 0x{table:02x}"
            )))
        }
    };
    Ok(size)
}

pub fn parse_manifest_resources(bytes: &[u8]) -> Res<ManifestResources<'_>> {
    if bytes.len() < 0x40 || &bytes[0..2] != b"MZ" {
        return Err(catalog_err("Not a valid PE file."));
    }
    let pe_offset = read_u32(bytes, 0x3c)? as usize;
    if bytes.get(pe_offset..pe_offset + 4) != Some(b"PE\0\0") {
        return Err(catalog_err("Missing PE signature."));
    }
    let coff = pe_offset + 4;
    let num_sections = read_u16(bytes, coff + 2)? as usize;
    let opt_size = read_u16(bytes, coff + 16)? as usize;
    let opt = coff + 20;
    let opt_end = opt
        .checked_add(opt_size)
        .ok_or_else(|| catalog_err("Invalid PE optional header size."))?;
    if opt_end > bytes.len() || opt_size < 2 {
        return Err(catalog_err("Truncated PE optional header."));
    }

    let magic = read_u16(bytes, opt)?;
    let (rva_count_off, dd_off) = match magic {
        0x010b => (opt + 92, opt + 96),   // PE32
        0x020b => (opt + 108, opt + 112), // PE32+
        _ => return Err(catalog_err("Unsupported PE optional header magic.")),
    };
    if dd_off + 15 * 8 > opt_end {
        return Err(catalog_err("Missing CLI header data directory."));
    }
    let num_rvas = read_u32(bytes, rva_count_off)?;
    if num_rvas <= 14 {
        return Err(catalog_err("Missing CLI header data directory."));
    }
    let cli_rva = read_u32(bytes, dd_off + 14 * 8)?;
    let cli_size = read_u32(bytes, dd_off + 14 * 8 + 4)?;
    if cli_rva == 0 || cli_size < 72 {
        return Err(catalog_err("Missing CLI header."));
    }

    let mut sections = Vec::with_capacity(num_sections);
    for i in 0..num_sections {
        let base = opt_end
            .checked_add(i * 40)
            .ok_or_else(|| catalog_err("Section header offset overflow."))?;
        if base + 40 > bytes.len() {
            return Err(catalog_err("Truncated PE section table."));
        }
        sections.push(Section {
            virtual_size: read_u32(bytes, base + 8)?,
            virtual_address: read_u32(bytes, base + 12)?,
            size_of_raw_data: read_u32(bytes, base + 16)?,
            pointer_to_raw_data: read_u32(bytes, base + 20)?,
        });
    }

    let cli_header = rva_slice(bytes, &sections, cli_rva, cli_size)?;
    if read_u32(cli_header, 0)? < 72 {
        return Err(catalog_err("Invalid CLI header length."));
    }
    let metadata_rva = read_u32(cli_header, 8)?;
    let metadata_size = read_u32(cli_header, 12)?;
    let resources_rva = read_u32(cli_header, 24)?;
    let resources_size = read_u32(cli_header, 28)?;
    if metadata_rva == 0 || metadata_size < 20 {
        return Err(catalog_err("Missing CLI metadata directory."));
    }
    if resources_rva == 0 || resources_size == 0 {
        return Err(catalog_err("Missing CLI resource directory."));
    }

    let metadata = rva_slice(bytes, &sections, metadata_rva, metadata_size)?;
    let resources_data = rva_slice(bytes, &sections, resources_rva, resources_size)?;

    if metadata.get(0..4) != Some(b"BSJB") {
        return Err(catalog_err("Invalid CLI metadata signature."));
    }
    let version_len = read_u32(metadata, 12)? as usize;
    let stream_header_pos = 16usize
        .checked_add(version_len)
        .ok_or_else(|| catalog_err("Invalid CLI metadata version length."))?;
    let stream_count = read_u16(metadata, stream_header_pos + 2)? as usize;
    let mut cursor = stream_header_pos + 4;
    let mut tables_stream: Option<(&[u8], bool)> = None;
    let mut strings_heap: Option<&[u8]> = None;

    for _ in 0..stream_count {
        let offset = read_u32(metadata, cursor)? as usize;
        let size = read_u32(metadata, cursor + 4)? as usize;
        cursor += 8;
        let name_tail = metadata
            .get(cursor..)
            .ok_or_else(|| catalog_err("Truncated CLI stream header."))?;
        let name_len = name_tail
            .iter()
            .position(|&b| b == 0)
            .ok_or_else(|| catalog_err("Unterminated CLI stream name."))?;
        let name = std::str::from_utf8(&name_tail[..name_len])
            .map_err(|_| catalog_err("Invalid CLI stream name."))?;
        let aligned = (name_len + 1 + 3) & !3;
        cursor = cursor
            .checked_add(aligned)
            .ok_or_else(|| catalog_err("Stream header cursor overflow."))?;
        let stream_end = offset
            .checked_add(size)
            .ok_or_else(|| catalog_err("CLI stream range overflow."))?;
        let slice = metadata
            .get(offset..stream_end)
            .ok_or_else(|| catalog_err("CLI stream out of bounds."))?;
        match name {
            "#~" => tables_stream = Some((slice, false)),
            "#-" => tables_stream = Some((slice, true)),
            "#Strings" => strings_heap = Some(slice),
            _ => {}
        }
    }

    let (tables, is_uncompressed) =
        tables_stream.ok_or_else(|| catalog_err("Missing CLI #~ metadata stream."))?;
    let strings = strings_heap.ok_or_else(|| catalog_err("Missing CLI #Strings heap."))?;
    if tables.len() < 24 {
        return Err(catalog_err("Truncated CLI #~ header."));
    }

    let heap_sizes = tables[6];
    let valid = read_u64(tables, 8)?;
    let mut row_counts = [0u32; 64];
    let mut tpos = 24usize;
    for (table, slot) in row_counts.iter_mut().enumerate() {
        if (valid & (1u64 << table)) != 0 {
            *slot = read_u32(tables, tpos)?;
            tpos += 4;
        }
    }
    if is_uncompressed && (heap_sizes & 0x40) != 0 {
        tpos = tpos
            .checked_add(4)
            .ok_or_else(|| catalog_err("CLI table offset overflow."))?;
    }

    if (valid & (1u64 << 0x28)) == 0 {
        return Ok(ManifestResources {
            entries: vec![],
            resources_data,
        });
    }

    for table in 0..0x28 {
        if (valid & (1u64 << table)) == 0 {
            continue;
        }
        let row_size = table_row_size(table, &row_counts, heap_sizes)?;
        let bytes_len = (row_counts[table] as usize)
            .checked_mul(row_size)
            .ok_or_else(|| catalog_err("CLI table byte size overflow."))?;
        tpos = tpos
            .checked_add(bytes_len)
            .ok_or_else(|| catalog_err("CLI table cursor overflow."))?;
    }

    let str_sz = if (heap_sizes & 0x01) != 0 { 4 } else { 2 };
    let impl_max = [row_counts[0x26], row_counts[0x23], row_counts[0x27]]
        .into_iter()
        .max()
        .unwrap_or(0);
    let impl_sz = if impl_max < (1u32 << 14) { 2 } else { 4 };
    let manifest_rows = row_counts[0x28] as usize;
    let row_size = 8 + str_sz + impl_sz;
    let table_end = tpos
        .checked_add(
            manifest_rows
                .checked_mul(row_size)
                .ok_or_else(|| catalog_err("ManifestResource table size overflow."))?,
        )
        .ok_or_else(|| catalog_err("ManifestResource table end overflow."))?;
    if table_end > tables.len() {
        return Err(catalog_err(
            "ManifestResource table extends past #~ stream.",
        ));
    }

    let mut entries = Vec::with_capacity(manifest_rows);
    for i in 0..manifest_rows {
        let base = tpos + i * row_size;
        let offset = read_u32(tables, base)?;
        let name_idx = read_index(tables, base + 8, str_sz)?;
        let implementation = read_index(tables, base + 8 + str_sz, impl_sz)?;
        let name = read_strings_entry(strings, name_idx)?;
        entries.push(ManifestResourceEntry {
            name,
            offset,
            is_external: (implementation >> 2) != 0,
        });
    }

    Ok(ManifestResources {
        entries,
        resources_data,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_nist_standard_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        assert_eq!(
            sha256_hex(&vec![b'a'; 1_000_000]),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }

    fn build_synthetic_cli_pe(resources: &[(&str, &[u8], bool)]) -> Vec<u8> {
        // Minimal valid PE32 image with one `.text` section at RVA 0x2000, file offset 0x200.
        const SECTION_RVA: u32 = 0x2000;
        const SECTION_RAW: usize = 0x200;

        // Build #Strings heap and CLI resources blob.
        let mut strings = vec![0u8];
        let mut res_blob = Vec::new();
        let mut mr_rows = Vec::new();
        for &(name, data, external) in resources {
            let name_off = strings.len() as u16;
            strings.extend_from_slice(name.as_bytes());
            strings.push(0);

            let res_off = res_blob.len() as u32;
            if !external {
                res_blob.extend_from_slice(&(data.len() as u32).to_le_bytes());
                res_blob.extend_from_slice(data);
            }
            let impl_coded: u16 = if external { 1u16 << 2 } else { 0 };
            mr_rows.push((res_off, 1u32, name_off, impl_coded));
        }
        while !strings.len().is_multiple_of(4) {
            strings.push(0);
        }
        if res_blob.is_empty() {
            res_blob.extend_from_slice(&[0u8; 4]);
        }

        // Build #~ stream containing only table 0x28 (ManifestResource).
        let mut tables = Vec::new();
        tables.extend_from_slice(&0u32.to_le_bytes()); // Reserved
        tables.push(2); // MajorVersion
        tables.push(0); // MinorVersion
        tables.push(0); // HeapSizes (all 2-byte)
        tables.push(1); // Reserved
        tables.extend_from_slice(&(1u64 << 0x28).to_le_bytes()); // Valid
        tables.extend_from_slice(&0u64.to_le_bytes()); // Sorted
        tables.extend_from_slice(&(mr_rows.len() as u32).to_le_bytes());
        for (offset, flags, name_off, impl_coded) in mr_rows {
            tables.extend_from_slice(&offset.to_le_bytes());
            tables.extend_from_slice(&flags.to_le_bytes());
            tables.extend_from_slice(&name_off.to_le_bytes());
            tables.extend_from_slice(&impl_coded.to_le_bytes());
        }
        while !tables.len().is_multiple_of(4) {
            tables.push(0);
        }

        // Build BSJB metadata root with #~ and #Strings streams.
        let mut meta = Vec::new();
        meta.extend_from_slice(b"BSJB");
        meta.extend_from_slice(&1u16.to_le_bytes());
        meta.extend_from_slice(&1u16.to_le_bytes());
        meta.extend_from_slice(&0u32.to_le_bytes());
        let ver = b"v4.0.30319\0\0"; // 12 bytes (4-byte aligned)
        meta.extend_from_slice(&(ver.len() as u32).to_le_bytes());
        meta.extend_from_slice(ver);
        meta.extend_from_slice(&0u16.to_le_bytes()); // Flags
        meta.extend_from_slice(&2u16.to_le_bytes()); // Streams
                                                     // Header size = 16 + 12 + 4 + (8+4) + (8+12) = 64
        let tables_off = 64u32;
        let strings_off = tables_off + tables.len() as u32;
        meta.extend_from_slice(&tables_off.to_le_bytes());
        meta.extend_from_slice(&(tables.len() as u32).to_le_bytes());
        meta.extend_from_slice(b"#~\0\0");
        meta.extend_from_slice(&strings_off.to_le_bytes());
        meta.extend_from_slice(&(strings.len() as u32).to_le_bytes());
        meta.extend_from_slice(b"#Strings\0\0\0\0");
        assert_eq!(meta.len(), tables_off as usize);
        meta.extend_from_slice(&tables);
        meta.extend_from_slice(&strings);

        // Layout inside `.text`: [0..72] CLI header, [72..] metadata, then resources.
        let cli_rva = SECTION_RVA;
        let meta_rva = SECTION_RVA + 72;
        let res_rva = meta_rva + meta.len() as u32;
        let mut section = vec![0u8; 72];
        section[0..4].copy_from_slice(&72u32.to_le_bytes());
        section[8..12].copy_from_slice(&meta_rva.to_le_bytes());
        section[12..16].copy_from_slice(&(meta.len() as u32).to_le_bytes());
        section[24..28].copy_from_slice(&res_rva.to_le_bytes());
        section[28..32].copy_from_slice(&(res_blob.len() as u32).to_le_bytes());
        section.extend_from_slice(&meta);
        section.extend_from_slice(&res_blob);

        let mut pe = vec![0u8; SECTION_RAW + section.len()];
        pe[0..2].copy_from_slice(b"MZ");
        pe[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        let p = 0x80usize;
        pe[p..p + 4].copy_from_slice(b"PE\0\0");
        // COFF header (20 bytes)
        pe[p + 6..p + 8].copy_from_slice(&1u16.to_le_bytes()); // NumberOfSections
        let opt_size = 224u16; // standard PE32 optional header with 16 data directories
        pe[p + 20..p + 22].copy_from_slice(&opt_size.to_le_bytes());
        let opt = p + 24;
        pe[opt..opt + 2].copy_from_slice(&0x010bu16.to_le_bytes()); // PE32
        pe[opt + 92..opt + 96].copy_from_slice(&16u32.to_le_bytes()); // NumberOfRvaAndSizes
        let dd14 = opt + 96 + 14 * 8;
        pe[dd14..dd14 + 4].copy_from_slice(&cli_rva.to_le_bytes());
        pe[dd14 + 4..dd14 + 8].copy_from_slice(&72u32.to_le_bytes());
        // Section header (40 bytes)
        let sec = opt + opt_size as usize;
        pe[sec..sec + 5].copy_from_slice(b".text");
        let sec_len = section.len() as u32;
        pe[sec + 8..sec + 12].copy_from_slice(&sec_len.to_le_bytes());
        pe[sec + 12..sec + 16].copy_from_slice(&SECTION_RVA.to_le_bytes());
        pe[sec + 16..sec + 20].copy_from_slice(&sec_len.to_le_bytes());
        pe[sec + 20..sec + 24].copy_from_slice(&(SECTION_RAW as u32).to_le_bytes());
        pe[SECTION_RAW..].copy_from_slice(&section);
        pe
    }

    #[test]
    fn extracts_embedded_resources_and_flags_external_ones() {
        let pe = build_synthetic_cli_pe(&[
            (
                "Demo.Resources.buildin_types.json",
                br#"[{"name":"str"}]"#,
                false,
            ),
            ("Demo.Resources.external.blocks.json", b"", true),
        ]);
        let parsed = parse_manifest_resources(&pe).unwrap();
        assert_eq!(parsed.entries.len(), 2);
        assert_eq!(parsed.entries[0].name, "Demo.Resources.buildin_types.json");
        assert!(!parsed.entries[0].is_external);
        assert_eq!(
            parsed.payload(&parsed.entries[0]).unwrap(),
            br#"[{"name":"str"}]"#
        );
        assert!(parsed.entries[1].is_external);
        assert_eq!(
            parsed.payload(&parsed.entries[1]).unwrap_err().code,
            "PARAMETER_CATALOG_FAILED"
        );
    }

    #[test]
    fn rejects_corrupt_or_truncated_pe_cleanly() {
        for bad in [&b""[..], &b"not-a-pe"[..], &b"MZ\0\0"[..]] {
            assert_eq!(
                parse_manifest_resources(bad).unwrap_err().code,
                "PARAMETER_CATALOG_FAILED"
            );
        }
    }
}
