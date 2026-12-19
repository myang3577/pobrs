//! Little-endian reads with bounds checks.

use crate::error::Error;

pub(crate) struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub(crate) const fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    pub(crate) const fn pos(&self) -> usize {
        self.pos
    }

    pub(crate) const fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    pub(crate) fn bytes(&mut self, len: usize) -> Result<&'a [u8], Error> {
        let end = self
            .pos
            .checked_add(len)
            .filter(|end| *end <= self.data.len())
            .ok_or_else(|| {
                Error::format(format!(
                    "read of {len} bytes at {} is past the end ({})",
                    self.pos,
                    self.data.len()
                ))
            })?;
        let out = &self.data[self.pos..end];
        self.pos = end;
        Ok(out)
    }

    pub(crate) fn array<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        let bytes = self.bytes(N)?;
        let mut out = [0; N];
        out.copy_from_slice(bytes);
        Ok(out)
    }

    pub(crate) fn u32(&mut self) -> Result<u32, Error> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    pub(crate) fn u64(&mut self) -> Result<u64, Error> {
        Ok(u64::from_le_bytes(self.array()?))
    }

    pub(crate) fn len_u32(&mut self) -> Result<usize, Error> {
        to_usize(self.u32()?)
    }

    /// Reads a null-terminated `UTF-8` string.
    pub(crate) fn c_str(&mut self) -> Result<&'a str, Error> {
        let rest = &self.data[self.pos..];
        let len = rest
            .iter()
            .position(|byte| *byte == 0)
            .ok_or_else(|| Error::format("string has no terminator"))?;
        let text = std::str::from_utf8(&rest[..len])
            .map_err(|err| Error::format(format!("string is not UTF-8: {err}")))?;
        self.pos += len + 1;
        Ok(text)
    }
}

pub(crate) fn to_usize(value: impl TryInto<usize>) -> Result<usize, Error> {
    value
        .try_into()
        .map_err(|_| Error::format("value does not fit in usize"))
}
