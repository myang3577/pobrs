//! The bundle (`*.bundle.bin`) format: a header and a list of Oodle-compressed blocks.
//!
//! Every block except the last decompresses to `granularity` bytes, so a byte range of the
//! decompressed bundle needs only the compressed bytes of the blocks that hold it.

use std::ops::Range;

use oozextract::Extractor;

use crate::error::Error;
use crate::reader::{Reader, to_usize};

/// The fixed part of the bundle header, before the block size table.
pub(crate) const FIXED_HEAD_LEN: usize = 60;

/// The bundle header: the decompressed size and the compressed size of each block.
pub(crate) struct BundleHead {
    decompressed_len: usize,
    granularity: usize,
    /// The compressed byte range of each block in the bundle file.
    blocks: Vec<Range<usize>>,
}

/// The blocks that a decompressed byte range needs.
pub(crate) struct BlockSpan {
    first: usize,
    last: usize,
    /// The compressed bytes of blocks `first..=last` in the bundle file.
    pub(crate) compressed: Range<usize>,
}

impl BundleHead {
    /// The number of bytes to read to parse the head, from the fixed part of the head.
    pub(crate) fn len(fixed: &[u8]) -> Result<usize, Error> {
        let mut reader = Reader::new(fixed);
        reader.bytes(36)?;
        Ok(FIXED_HEAD_LEN + reader.len_u32()? * 4)
    }

    /// Parses the head of the bundle `name` (for error messages).
    pub(crate) fn parse(name: &str, head: &[u8]) -> Result<Self, Error> {
        if head.iter().take(FIXED_HEAD_LEN).all(|byte| *byte == 0) {
            return Err(Error::UpdateNotFinished(name.to_owned()));
        }
        let mut reader = Reader::new(head);
        let _decompressed_len = reader.u32()?;
        let _payload_len = reader.u32()?;
        let _head_len = reader.u32()?;
        let _encoder = reader.u32()?;
        let _unknown = reader.u32()?;
        let decompressed_len = to_usize(reader.u64()?)?;
        let _payload_len = reader.u64()?;
        let block_count = reader.len_u32()?;
        let granularity = reader.len_u32()?;
        reader.bytes(16)?;
        if granularity == 0 || block_count != decompressed_len.div_ceil(granularity) {
            return Err(Error::format(format!(
                "bundle has {block_count} blocks of {granularity} bytes for {decompressed_len} bytes"
            )));
        }
        let mut blocks = Vec::with_capacity(block_count);
        let mut at = reader.pos() + block_count * 4;
        for _ in 0..block_count {
            let size = reader.len_u32()?;
            blocks.push(at..at + size);
            at += size;
        }
        Ok(Self {
            decompressed_len,
            granularity,
            blocks,
        })
    }

    /// The blocks that hold `range` of the decompressed bundle.
    pub(crate) fn span(&self, range: &Range<usize>) -> Result<BlockSpan, Error> {
        if range.start >= range.end || range.end > self.decompressed_len {
            return Err(Error::format(format!(
                "range {range:?} is empty or past the end of the bundle ({})",
                self.decompressed_len
            )));
        }
        let first = range.start / self.granularity;
        let last = (range.end - 1) / self.granularity;
        Ok(BlockSpan {
            first,
            last,
            compressed: self.blocks[first].start..self.blocks[last].end,
        })
    }

    /// Decompresses the blocks of `span` from their compressed bytes and returns `range`.
    pub(crate) fn decompress(
        &self,
        span: &BlockSpan,
        compressed: &[u8],
        range: &Range<usize>,
    ) -> Result<Vec<u8>, Error> {
        let start = span.first * self.granularity;
        let end = ((span.last + 1) * self.granularity).min(self.decompressed_len);
        let mut out = vec![0u8; end - start];
        let mut extractor = Extractor::new();
        for (index, chunk) in out.chunks_mut(self.granularity).enumerate() {
            let block = &self.blocks[span.first + index];
            let input = compressed
                .get(block.start - span.compressed.start..block.end - span.compressed.start)
                .ok_or_else(|| Error::format("compressed block is out of range"))?;
            let written = extractor
                .read_from_slice(input, chunk)
                .map_err(|err| Error::Decompress(err.to_string()))?;
            if written != chunk.len() {
                return Err(Error::Decompress(format!(
                    "block {} gave {written} of {} bytes",
                    span.first + index,
                    chunk.len()
                )));
            }
        }
        out.truncate(range.end - start);
        out.drain(..range.start - start);
        Ok(out)
    }
}

/// Decompresses the whole bundle `name` (for error messages) that is already in memory.
pub(crate) fn decompress_all(name: &str, data: &[u8]) -> Result<Vec<u8>, Error> {
    let head = BundleHead::parse(name, data)?;
    if head.decompressed_len == 0 {
        return Ok(Vec::new());
    }
    let range = 0..head.decompressed_len;
    let span = head.span(&range)?;
    let compressed = data
        .get(span.compressed.clone())
        .ok_or_else(|| Error::format("bundle is shorter than its blocks"))?;
    head.decompress(&span, compressed, &range)
}
