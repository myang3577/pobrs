//! Binary parser for `Path of Exile 2` passive skill graph (`.psg`) files, matching upstream
//! `Export/Scripts/passivetree.lua`.

/// Parsed `Metadata/PassiveSkillGraph.psg` graph.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct PsgGraph {
    /// Class start passive node IDs (`psg.passives`), in file order.
    pub(super) roots: Vec<u32>,
    /// Node groups (`psg.groups`), in file order (1-indexed upstream).
    pub(super) groups: Vec<PsgGroup>,
}

/// One node group from a `.psg` file.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct PsgGroup {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) passives: Vec<PsgPassive>,
}

/// One passive placement inside a [`PsgGroup`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PsgPassive {
    pub(super) id: u32,
    pub(super) orbit: u32,
    pub(super) orbit_index: u32,
    pub(super) connections: Vec<PsgConnection>,
}

/// One outgoing connection from a [`PsgPassive`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PsgConnection {
    pub(super) id: u32,
    /// Signed orbit radius index (`0` for a straight or shared-orbit connector).
    pub(super) orbit: i32,
}

struct Reader<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> Reader<'a> {
    const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, offset: 0 }
    }

    fn take<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let end = self
            .offset
            .checked_add(N)
            .ok_or_else(|| "PSG offset overflow".to_owned())?;
        let slice = self.bytes.get(self.offset..end).ok_or_else(|| {
            format!(
                "unexpected end of PSG at byte {} (need {N}, total {})",
                self.offset,
                self.bytes.len()
            )
        })?;
        self.offset = end;
        let mut array = [0u8; N];
        array.copy_from_slice(slice);
        Ok(array)
    }

    fn skip(&mut self, count: usize) -> Result<(), String> {
        let end = self
            .offset
            .checked_add(count)
            .ok_or_else(|| "PSG offset overflow".to_owned())?;
        if end > self.bytes.len() {
            return Err(format!(
                "unexpected end of PSG skipping {count} bytes at {}",
                self.offset
            ));
        }
        self.offset = end;
        Ok(())
    }

    fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.take()?))
    }

    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take()?))
    }

    fn i32(&mut self) -> Result<i32, String> {
        Ok(i32::from_le_bytes(self.take()?))
    }

    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take()?))
    }

    fn f32(&mut self) -> Result<f32, String> {
        let value = f32::from_le_bytes(self.take()?);
        if value.is_finite() {
            Ok(value)
        } else {
            Err(format!("non-finite float in PSG at byte {}", self.offset))
        }
    }
}

/// Parses a version-3 `PoE` 2 `.psg` binary buffer.
///
/// # Errors
///
/// Returns an error if the header version is not 3, the buffer is truncated, or a root node ID
/// does not fit in `u32`.
pub(super) fn parse_psg(bytes: &[u8]) -> Result<PsgGraph, String> {
    let mut reader = Reader::new(bytes);
    let version = reader.u16()?;
    if version != 3 {
        return Err(format!("unsupported PSG version {version} (expected 3)"));
    }
    reader.skip(11)?;

    let root_count = usize::try_from(reader.u32()?).map_err(|err| err.to_string())?;
    let mut roots = Vec::with_capacity(root_count);
    for _ in 0..root_count {
        let raw_id = reader.u64()?;
        let id = u32::try_from(raw_id)
            .map_err(|err| format!("PSG root passive id {raw_id} out of u32 range: {err}"))?;
        roots.push(id);
    }

    let group_count = usize::try_from(reader.u32()?).map_err(|err| err.to_string())?;
    let mut groups = Vec::with_capacity(group_count);
    for _ in 0..group_count {
        let x = reader.f32()?;
        let y = reader.f32()?;
        let _flags = reader.u32()?;
        let _unk1 = reader.u32()?;
        reader.skip(1)?;

        let passive_count = usize::try_from(reader.u32()?).map_err(|err| err.to_string())?;
        let mut passives = Vec::with_capacity(passive_count);
        for _ in 0..passive_count {
            let id = reader.u32()?;
            let orbit = reader.u32()?;
            let orbit_index = reader.u32()?;
            let conn_count = usize::try_from(reader.u32()?).map_err(|err| err.to_string())?;
            let mut connections = Vec::with_capacity(conn_count);
            for _ in 0..conn_count {
                connections.push(PsgConnection {
                    id: reader.u32()?,
                    orbit: reader.i32()?,
                });
            }
            passives.push(PsgPassive {
                id,
                orbit,
                orbit_index,
                connections,
            });
        }
        groups.push(PsgGroup { x, y, passives });
    }

    Ok(PsgGraph { roots, groups })
}
