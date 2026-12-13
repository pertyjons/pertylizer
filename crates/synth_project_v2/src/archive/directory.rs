//! Bounded ZIP metadata admission without constructing the eager library index.
use super::{ArchiveError, ArchiveLimits, ZipOffset};
use crate::format::ByteLength;
use std::io::{Read, Seek, SeekFrom};

#[derive(Debug)]
pub(super) struct Entry {
    pub name: Vec<u8>,
    raw_name: Vec<u8>,
    unicode_override: bool,
    local_name: Vec<u8>,
    pub local: ZipOffset,
    pub data: ZipOffset,
    pub compressed: ByteLength,
    pub decoded: ByteLength,
    pub crc: u32,
    pub method: u16,
    pub flags: u16,
    external: u32,
    system: u16,
}
#[derive(Debug)]
pub(super) struct Directory {
    pub entries: Vec<Entry>,
    start: ZipOffset,
    end: ZipOffset,
    footer: ZipOffset,
}
struct Footer {
    start: ZipOffset,
    end: ZipOffset,
    footer: ZipOffset,
    count: usize,
    used: ByteLength,
}

pub(super) fn read<R: Read + Seek>(
    reader: &mut R,
    limits: ArchiveLimits,
) -> Result<Directory, ArchiveError> {
    let footer = footer(reader, limits)?;
    let mut entries = Vec::new();
    let mut at = footer.start;
    while at < footer.end {
        if entries.len() >= footer.count {
            return Err(ArchiveError::Structure(
                "directory count differs from its entries",
            ));
        }
        reader.seek(SeekFrom::Start(at.get()))?;
        let mut header = [0_u8; 46];
        reader.read_exact(&mut header)?;
        if header.get(..4) != Some(b"PK\x01\x02") {
            return Err(ArchiveError::Structure("invalid central header"));
        }
        if u16_at(&header, 10)? == 99 {
            return Err(ArchiveError::Structure("unsupported AES member method"));
        }
        let name_len = usize::from(u16_at(&header, 28)?);
        let extra_len = usize::from(u16_at(&header, 30)?);
        let comment_len = u64::from(u16_at(&header, 32)?);
        let bytes = 46_u64
            .checked_add(u64::try_from(name_len).map_err(|_| ArchiveError::Overflow)?)
            .and_then(|n| n.checked_add(u64::try_from(extra_len).ok()?))
            .and_then(|n| n.checked_add(comment_len))
            .ok_or(ArchiveError::Overflow)?;
        let next = at.add(ByteLength::new(bytes))?;
        if next > footer.end {
            return Err(ArchiveError::Structure("central header escapes directory"));
        }
        let name = read_bytes(reader, name_len)?;
        let extra = read_bytes(reader, extra_len)?;
        let sizes = expanded(
            &extra,
            u32_at(&header, 24)?,
            u32_at(&header, 20)?,
            u32_at(&header, 42)?,
            u16_at(&header, 34)?,
        )?;
        if sizes.disk != 0 {
            return Err(ArchiveError::Structure("multipart member"));
        }
        entries.try_reserve(1)?;
        let (effective_name, unicode_override) = effective_name(&name, &extra)?;
        entries.push(Entry {
            name: effective_name,
            raw_name: name,
            unicode_override,
            local_name: Vec::new(),
            local: ZipOffset::new(sizes.offset),
            data: ZipOffset::new(0),
            compressed: ByteLength::new(sizes.compressed),
            decoded: ByteLength::new(sizes.decoded),
            crc: u32_at(&header, 16)?,
            method: u16_at(&header, 10)?,
            flags: u16_at(&header, 8)?,
            external: u32_at(&header, 38)?,
            system: u16_at(&header, 4)?,
        });
        at = next;
    }
    if entries.len() != footer.count {
        return Err(ArchiveError::Structure("directory entry count mismatch"));
    }
    let mut used = footer.used;
    for entry in &mut entries {
        local(reader, entry, footer.start, &mut used, limits)?;
    }
    Ok(Directory {
        entries,
        start: footer.start,
        end: footer.end,
        footer: footer.footer,
    })
}

fn footer<R: Read + Seek>(reader: &mut R, limits: ArchiveLimits) -> Result<Footer, ArchiveError> {
    if limits.metadata_bytes.get() < 22 {
        return Err(ArchiveError::MetadataLimit);
    }
    let length = reader.seek(SeekFrom::End(0))?;
    if length > limits.input_bytes.get() {
        return Err(ArchiveError::InputLimit);
    }
    let scan = length.min(65_557).min(limits.metadata_bytes.get());
    let scan_len = usize::try_from(scan).map_err(|_| ArchiveError::Overflow)?;
    reader.seek(SeekFrom::Start(
        length.checked_sub(scan).ok_or(ArchiveError::Overflow)?,
    ))?;
    let bytes = read_bytes(reader, scan_len)?;
    let mut selected = None;
    for at in (0..bytes.len().saturating_sub(21)).rev() {
        if bytes.get(at..at + 4) == Some(b"PK\x05\x06")
            && at
                .checked_add(22)
                .and_then(|n| n.checked_add(usize::from(u16_at(&bytes, at + 20).ok()?)))
                .is_some_and(|end| end <= bytes.len())
        {
            if at + 22 + usize::from(u16_at(&bytes, at + 20)?) != bytes.len() {
                return Err(ArchiveError::Structure(
                    "ambiguous or trailing directory footer",
                ));
            }
            selected = Some(at);
            break;
        }
    }
    let at = selected.ok_or(ArchiveError::Structure(
        "missing or trailing end-of-directory record",
    ))?;
    let absolute = ZipOffset::new(length - scan).add(ByteLength::new(
        u64::try_from(at).map_err(|_| ArchiveError::Overflow)?,
    ))?;
    let header = bytes
        .get(at..at + 22)
        .ok_or(ArchiveError::Structure("short directory footer"))?;
    if u16_at(header, 4)? != 0 || u16_at(header, 6)? != 0 {
        return Err(ArchiveError::Structure("multipart archive"));
    }
    let mut count = u64::from(u16_at(header, 10)?);
    if u16_at(header, 8)? != u16_at(header, 10)? {
        return Err(ArchiveError::Structure("split entry count"));
    }
    let mut size = u64::from(u32_at(header, 12)?);
    let mut start = u64::from(u32_at(header, 16)?);
    let mut footer_start = absolute;
    let locator = absolute.get().checked_sub(20);
    let mut locator_bytes = [0_u8; 20];
    let has_locator = if let Some(offset) = locator {
        reader.seek(SeekFrom::Start(offset))?;
        reader.read_exact(&mut locator_bytes)?;
        locator_bytes.get(..4) == Some(b"PK\x06\x07")
    } else {
        false
    };
    if has_locator {
        if u32_at(&locator_bytes, 4)? != 0 || u32_at(&locator_bytes, 16)? != 1 {
            return Err(ArchiveError::Structure("multipart ZIP64 archive"));
        }
        let offset = u64_at(&locator_bytes, 8)?;
        if offset >= absolute.get() - 20 {
            return Err(ArchiveError::Structure("invalid ZIP64 footer offset"));
        }
        reader.seek(SeekFrom::Start(offset))?;
        let mut record = [0_u8; 56];
        reader.read_exact(&mut record)?;
        if record.get(..4) != Some(b"PK\x06\x06") || u64_at(&record, 4)? < 44 {
            return Err(ArchiveError::Structure("invalid ZIP64 footer"));
        }
        if offset
            .checked_add(12)
            .and_then(|n| n.checked_add(u64_at(&record, 4).ok()?))
            != locator
        {
            return Err(ArchiveError::Structure("ZIP64 footer length mismatch"));
        }
        if u32_at(&record, 16)? != 0
            || u32_at(&record, 20)? != 0
            || u64_at(&record, 24)? != u64_at(&record, 32)?
        {
            return Err(ArchiveError::Structure("split ZIP64 directory"));
        }
        let n = u64_at(&record, 32)?;
        let s = u64_at(&record, 40)?;
        let o = u64_at(&record, 48)?;
        if (count != u64::from(u16::MAX) && count != n)
            || (size != u64::from(u32::MAX) && size != s)
            || (start != u64::from(u32::MAX) && start != o)
        {
            return Err(ArchiveError::Structure("conflicting ZIP32/ZIP64 footer"));
        }
        count = n;
        size = s;
        start = o;
        footer_start = ZipOffset::new(offset);
    } else if count == u64::from(u16::MAX)
        || size == u64::from(u32::MAX)
        || start == u64::from(u32::MAX)
    {
        return Err(ArchiveError::Structure("missing ZIP64 footer"));
    }
    let count = usize::try_from(count).map_err(|_| ArchiveError::EntryLimit)?;
    if count > limits.format.entries.get() {
        return Err(ArchiveError::EntryLimit);
    }
    let end = ZipOffset::new(start).add(ByteLength::new(size))?;
    if end > footer_start {
        return Err(ArchiveError::Structure("directory overlaps footer"));
    }
    let metadata = size
        .checked_add(
            length
                .checked_sub(end.get())
                .ok_or(ArchiveError::Overflow)?,
        )
        .ok_or(ArchiveError::Overflow)?;
    if metadata > limits.metadata_bytes.get() {
        return Err(ArchiveError::MetadataLimit);
    }
    Ok(Footer {
        start: ZipOffset::new(start),
        end,
        footer: footer_start,
        count,
        used: ByteLength::new(metadata),
    })
}

/// Match the pinned V1 ZIP reader's sequential Unicode Path overrides. Legacy
/// dispatch uses the effective central name; native names must also agree with
/// their raw and local representations before publication.
fn effective_name(raw: &[u8], extra: &[u8]) -> Result<(Vec<u8>, bool), ArchiveError> {
    let mut unicode_override = false;
    let mut name = Vec::new();
    name.try_reserve_exact(raw.len())?;
    name.extend_from_slice(raw);
    let mut at = 0;
    while at < extra.len() {
        let kind = u16_at(extra, at)?;
        let length = usize::from(u16_at(extra, at + 2)?);
        let start = at.checked_add(4).ok_or(ArchiveError::Overflow)?;
        let end = start.checked_add(length).ok_or(ArchiveError::Overflow)?;
        let value = extra
            .get(start..end)
            .ok_or(ArchiveError::Structure("truncated ZIP extra field"))?;
        match kind {
            0x000a => {
                let _metadata = zip_v2::extra_fields::Ntfs::try_from_reader(
                    &mut std::io::Cursor::new(value),
                    u16::try_from(length).map_err(|_| ArchiveError::Overflow)?,
                )?;
            }
            0x5455 => {
                let _metadata = zip_v2::extra_fields::ExtendedTimestamp::try_from_reader(
                    &mut std::io::Cursor::new(value),
                    u16::try_from(length).map_err(|_| ArchiveError::Overflow)?,
                    // V1 uses the strict local-header length rule in both headers.
                    true,
                )?;
            }
            // These alter metadata interpretation. Refuse explicitly until the
            // host implements their complete pinned-reader semantics.
            0x6375 | 0x9901 => {
                return Err(ArchiveError::Structure(
                    "unsupported ZIP semantic extra field",
                ));
            }
            _ => {}
        }
        if kind == 0x7075 {
            unicode_override = true;
            let checksum = u32_at(value, 1)?;
            let replacement = value
                .get(5..)
                .ok_or(ArchiveError::Structure("short Unicode Path field"))?;
            if crc32fast::hash(&name) != checksum || std::str::from_utf8(replacement).is_err() {
                return Err(ArchiveError::Structure("invalid Unicode Path override"));
            }
            name.clear();
            name.try_reserve_exact(replacement.len())?;
            name.extend_from_slice(replacement);
        }
        at = end;
    }
    Ok((name, unicode_override))
}

struct Expanded {
    decoded: u64,
    compressed: u64,
    offset: u64,
    disk: u32,
}
fn expanded(
    extra: &[u8],
    decoded: u32,
    compressed: u32,
    offset: u32,
    disk: u16,
) -> Result<Expanded, ArchiveError> {
    let mut at = 0;
    let mut zip64 = None;
    while at < extra.len() {
        let kind = u16_at(extra, at)?;
        let length = usize::from(u16_at(extra, at + 2)?);
        let start = at.checked_add(4).ok_or(ArchiveError::Overflow)?;
        let end = start.checked_add(length).ok_or(ArchiveError::Overflow)?;
        let value = extra
            .get(start..end)
            .ok_or(ArchiveError::Structure("truncated ZIP extra field"))?;
        if kind == 1 && zip64.replace(value).is_some() {
            return Err(ArchiveError::Structure("duplicate ZIP64 field"));
        }
        at = end;
    }
    let full = zip64.is_some_and(|value| value.len() >= 24);
    let mut cursor = 0;
    let mut long = |short: u32| -> Result<u64, ArchiveError> {
        if short != u32::MAX && !full {
            return Ok(u64::from(short));
        }
        let value = u64_at(
            zip64.ok_or(ArchiveError::Structure("missing ZIP64 field"))?,
            cursor,
        )?;
        cursor += 8;
        if short != u32::MAX && u64::from(short) != value {
            return Err(ArchiveError::Structure(
                "conflicting ZIP32/ZIP64 member values",
            ));
        }
        Ok(value)
    };
    let decoded = long(decoded)?;
    let compressed = long(compressed)?;
    let offset = long(offset)?;
    let disk = if disk == u16::MAX {
        u32_at(
            zip64.ok_or(ArchiveError::Structure("missing ZIP64 disk field"))?,
            cursor,
        )?
    } else {
        u32::from(disk)
    };
    Ok(Expanded {
        decoded,
        compressed,
        offset,
        disk,
    })
}

fn local<R: Read + Seek>(
    reader: &mut R,
    entry: &mut Entry,
    directory: ZipOffset,
    used: &mut ByteLength,
    limits: ArchiveLimits,
) -> Result<(), ArchiveError> {
    if entry.local.add(ByteLength::new(30))? > directory {
        return Err(ArchiveError::Structure(
            "local header outside payload region",
        ));
    }
    reader.seek(SeekFrom::Start(entry.local.get()))?;
    let mut header = [0_u8; 30];
    reader.read_exact(&mut header)?;
    if header.get(..4) != Some(b"PK\x03\x04") {
        return Err(ArchiveError::Structure("invalid local header"));
    }
    let name_len = usize::from(u16_at(&header, 26)?);
    let extra_len = usize::from(u16_at(&header, 28)?);
    let length = 30_u64
        .checked_add(u64::try_from(name_len).map_err(|_| ArchiveError::Overflow)?)
        .and_then(|n| n.checked_add(u64::try_from(extra_len).ok()?))
        .ok_or(ArchiveError::Overflow)?;
    *used = ByteLength::new(
        used.get()
            .checked_add(length)
            .ok_or(ArchiveError::Overflow)?,
    );
    if used.get() > limits.metadata_bytes.get() {
        return Err(ArchiveError::MetadataLimit);
    }
    entry.data = entry.local.add(ByteLength::new(length))?;
    if entry.data.add(entry.compressed)? > directory {
        return Err(ArchiveError::Structure(
            "compressed member escapes payload region",
        ));
    }
    let name = read_bytes(reader, name_len)?;
    let extra = read_bytes(reader, extra_len)?;
    entry.local_name = effective_name(&name, &extra)?.0;
    if name != entry.raw_name
        || u16_at(&header, 6)? != entry.flags
        || u16_at(&header, 8)? != entry.method
    {
        return Err(ArchiveError::Structure("central/local member disagreement"));
    }
    let sizes = expanded(&extra, u32_at(&header, 22)?, u32_at(&header, 18)?, 0, 0)?;
    let crc = u32_at(&header, 14)?;
    if entry.flags & 8 == 0 {
        if crc != entry.crc
            || sizes.decoded != entry.decoded.get()
            || sizes.compressed != entry.compressed.get()
        {
            return Err(ArchiveError::Structure(
                "central/local sizes or CRC disagree",
            ));
        }
    } else if (crc != 0 && crc != entry.crc)
        || (sizes.decoded != 0 && sizes.decoded != entry.decoded.get())
        || (sizes.compressed != 0 && sizes.compressed != entry.compressed.get())
    {
        return Err(ArchiveError::Structure("invalid descriptor placeholders"));
    }
    Ok(())
}

impl Directory {
    pub fn document(&self, name: &'static str) -> Result<&Entry, ArchiveError> {
        let mut found = self
            .entries
            .iter()
            .filter(|entry| entry.name == name.as_bytes());
        let entry = found
            .next()
            .ok_or_else(|| ArchiveError::Missing(name.into()))?;
        if found.next().is_some() {
            return Err(ArchiveError::Structure("duplicate document member"));
        }
        Ok(entry)
    }
    pub fn validate_native<R: Read + Seek>(&mut self, reader: &mut R) -> Result<(), ArchiveError> {
        if self.end != self.footer {
            return Err(ArchiveError::Structure("undeclared directory trailer"));
        }
        let mut names = Vec::new();
        names.try_reserve_exact(self.entries.len())?;
        names.extend(self.entries.iter().map(|entry| entry.name.as_slice()));
        names.sort_unstable();
        if names.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(ArchiveError::Structure("duplicate member name"));
        }
        self.entries.sort_unstable_by_key(|entry| entry.local);
        let mut expected = ZipOffset::new(0);
        for (index, entry) in self.entries.iter().enumerate() {
            entry.validate_native()?;
            if entry.local != expected {
                return Err(ArchiveError::Structure(
                    "overlapping or undeclared local member",
                ));
            }
            let end = entry.data.add(entry.compressed)?;
            let next = self
                .entries
                .get(index + 1)
                .map_or(self.start, |next| next.local);
            if end > next {
                return Err(ArchiveError::Structure("overlapping compressed members"));
            }
            if entry.flags & 8 == 0 {
                if end != next {
                    return Err(ArchiveError::Structure("undeclared payload gap"));
                }
            } else {
                descriptor(reader, entry, end, next)?;
            }
            expected = next;
        }
        Ok(())
    }
}
impl Entry {
    pub(super) fn check_source_name_encoding(&self) -> Result<(), ArchiveError> {
        // With bit 11 clear, raw high bytes denote CP437, even if they happen
        // to form valid UTF-8. A Unicode Path override has already passed
        // validation in effective_name.
        if self.flags & 0x0800 == 0 && !self.name.is_ascii() && !self.unicode_override {
            return Err(ArchiveError::Structure(
                "unsupported legacy ZIP name encoding",
            ));
        }
        Ok(())
    }

    fn validate_native(&self) -> Result<(), ArchiveError> {
        let name = String::from_utf8_lossy(&self.name);
        let mode = self.external >> 16;
        let kind = mode & 0o170_000;
        if self.raw_name != self.name
            || self.local_name != self.name
            || self.name.is_empty()
            || self.name.contains(&b'\\')
            || self.name.contains(&0)
            || self.name.starts_with(b"/")
            || self.name.ends_with(b"/")
            || self
                .name
                .split(|byte| *byte == b'/')
                .any(|part| part.is_empty() || part == b"." || part == b"..")
            || self.name.contains(&b':')
        {
            return Err(ArchiveError::Member(name.into_owned()));
        }
        if self.method != 8
            || self.flags & !0x080e != 0
            || self.external & 0x10 != 0
            || (self.system >> 8 == 3 && kind != 0 && kind != 0o100_000)
        {
            return Err(ArchiveError::Member(name.into_owned()));
        }
        Ok(())
    }
}

fn descriptor<R: Read + Seek>(
    reader: &mut R,
    entry: &Entry,
    end: ZipOffset,
    next: ZipOffset,
) -> Result<(), ArchiveError> {
    let length = next
        .get()
        .checked_sub(end.get())
        .ok_or(ArchiveError::Overflow)?;
    if ![12, 16, 20, 24].contains(&length) {
        return Err(ArchiveError::Structure("invalid data descriptor length"));
    }
    reader.seek(SeekFrom::Start(end.get()))?;
    let bytes = read_bytes(
        reader,
        usize::try_from(length).map_err(|_| ArchiveError::Overflow)?,
    )?;
    let offset = if length == 16 || length == 24 {
        if bytes.get(..4) != Some(b"PK\x07\x08") {
            return Err(ArchiveError::Structure("invalid data descriptor signature"));
        }
        4
    } else {
        0
    };
    if u32_at(&bytes, offset)? != entry.crc {
        return Err(ArchiveError::Structure("descriptor CRC mismatch"));
    }
    let (compressed, decoded) = if length >= 20 {
        (u64_at(&bytes, offset + 4)?, u64_at(&bytes, offset + 12)?)
    } else {
        (
            u64::from(u32_at(&bytes, offset + 4)?),
            u64::from(u32_at(&bytes, offset + 8)?),
        )
    };
    if compressed != entry.compressed.get() || decoded != entry.decoded.get() {
        return Err(ArchiveError::Structure("descriptor size mismatch"));
    }
    Ok(())
}

fn read_bytes(reader: &mut impl Read, length: usize) -> Result<Vec<u8>, ArchiveError> {
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(length)?;
    bytes.resize(length, 0);
    reader.read_exact(&mut bytes)?;
    Ok(bytes)
}
pub(super) fn u16_at(bytes: &[u8], at: usize) -> Result<u16, ArchiveError> {
    let value = bytes
        .get(at..at.checked_add(2).ok_or(ArchiveError::Overflow)?)
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or(ArchiveError::Structure("truncated ZIP integer"))?;
    Ok(u16::from_le_bytes(value))
}
pub(super) fn u32_at(bytes: &[u8], at: usize) -> Result<u32, ArchiveError> {
    let value = bytes
        .get(at..at.checked_add(4).ok_or(ArchiveError::Overflow)?)
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or(ArchiveError::Structure("truncated ZIP integer"))?;
    Ok(u32::from_le_bytes(value))
}
fn u64_at(bytes: &[u8], at: usize) -> Result<u64, ArchiveError> {
    let value = bytes
        .get(at..at.checked_add(8).ok_or(ArchiveError::Overflow)?)
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or(ArchiveError::Structure("truncated ZIP integer"))?;
    Ok(u64::from_le_bytes(value))
}
