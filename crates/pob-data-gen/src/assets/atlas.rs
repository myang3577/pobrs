//! Grid-based sprite atlas packer for decoded `DDS` texture array slices.

use super::dds::RgbaImage;
use super::manifest::SpriteRect;

/// Default maximum width and height (in pixels) for packed `PNG` sprite sheets.
pub const DEFAULT_MAX_SHEET_DIM: u32 = 2048;

/// Position of one texture array slice inside a packed multi-page atlas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PackedSlice {
    /// Zero-based index of the output `PNG` sheet.
    pub sheet_index: usize,
    /// Left pixel offset inside that sheet.
    pub x: u32,
    /// Top pixel offset inside that sheet.
    pub y: u32,
    /// Packed slice width in pixels.
    pub w: u32,
    /// Packed slice height in pixels.
    pub h: u32,
}

/// Output of packing a uniform sequence of decoded slices into one or more `PNG` sheets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackedAtlas {
    /// Rendered `RGBA8` sprite sheets.
    pub sheets: Vec<RgbaImage>,
    /// Placement for each input slice (indexed 0..`slices.len()`).
    pub placements: Vec<PackedSlice>,
}

/// Packs uniform-sized slices into one or more grid sprite sheets up to `max_sheet_dim` pixels.
///
/// If a single slice exceeds `max_sheet_dim`, each slice gets its own sheet at its full size.
///
/// # Errors
///
/// Returns an error if `slices` is empty or slices do not share identical dimensions.
pub fn pack_slices_grid(slices: &[RgbaImage], max_sheet_dim: u32) -> Result<PackedAtlas, String> {
    let first = slices
        .first()
        .ok_or_else(|| "cannot pack an empty slice list".to_owned())?;
    let cell_w = first.width;
    let cell_h = first.height;
    if cell_w == 0 || cell_h == 0 {
        return Err(format!("invalid zero slice dimensions {cell_w}x{cell_h}"));
    }
    for (idx, slice) in slices.iter().enumerate() {
        if slice.width != cell_w || slice.height != cell_h {
            return Err(format!(
                "slice {idx} dimensions {}x{} do not match first slice {cell_w}x{cell_h}",
                slice.width, slice.height
            ));
        }
    }

    let max_cols = (max_sheet_dim / cell_w).max(1) as usize;
    let max_rows = (max_sheet_dim / cell_h).max(1) as usize;
    let per_sheet = max_cols * max_rows;
    let mut sheets = Vec::new();
    let mut placements = Vec::with_capacity(slices.len());

    for (sheet_index, chunk) in slices.chunks(per_sheet).enumerate() {
        let cols = chunk.len().min(max_cols);
        let rows = chunk.len().div_ceil(cols);
        let sheet_w = u32::try_from(cols)
            .map_err(|_| "sheet column count overflow")?
            .checked_mul(cell_w)
            .ok_or("sheet width overflow")?;
        let sheet_h = u32::try_from(rows)
            .map_err(|_| "sheet row count overflow")?
            .checked_mul(cell_h)
            .ok_or("sheet height overflow")?;
        let mut sheet = RgbaImage {
            width: sheet_w,
            height: sheet_h,
            pixels: vec![0u8; (sheet_w as usize) * (sheet_h as usize) * 4],
        };
        for (local_idx, slice) in chunk.iter().enumerate() {
            let col = u32::try_from(local_idx % cols).map_err(|_| "column index overflow")?;
            let row = u32::try_from(local_idx / cols).map_err(|_| "row index overflow")?;
            let dst_x = col * cell_w;
            let dst_y = row * cell_h;
            blit_rgba(&mut sheet, slice, dst_x, dst_y);
            placements.push(PackedSlice {
                sheet_index,
                x: dst_x,
                y: dst_y,
                w: cell_w,
                h: cell_h,
            });
        }
        sheets.push(sheet);
    }

    Ok(PackedAtlas { sheets, placements })
}

fn blit_rgba(dst: &mut RgbaImage, src: &RgbaImage, dst_x: u32, dst_y: u32) {
    let dst_stride = (dst.width as usize) * 4;
    let src_stride = (src.width as usize) * 4;
    let x_off = (dst_x as usize) * 4;
    for row in 0..(src.height as usize) {
        let src_start = row * src_stride;
        let dst_start = ((dst_y as usize) + row) * dst_stride + x_off;
        dst.pixels[dst_start..dst_start + src_stride]
            .copy_from_slice(&src.pixels[src_start..src_start + src_stride]);
    }
}

/// Maps an upstream `ddsCoords` sub-rectangle (or full slice) into a packed [`SpriteRect`].
#[must_use]
pub fn remap_dds_rect(
    placement: PackedSlice,
    orig_slice_dims: (u32, u32),
    sub_rect: Option<[u32; 4]>,
    downscale: u32,
    sheet: String,
) -> SpriteRect {
    let factor = downscale.max(1);
    match sub_rect {
        Some([rx, ry, rw, rh]) => {
            let dx = (rx / factor).min(placement.w.saturating_sub(1));
            let dy = (ry / factor).min(placement.h.saturating_sub(1));
            let max_w = placement.w.saturating_sub(dx).max(1);
            let max_h = placement.h.saturating_sub(dy).max(1);
            let dw = (rw / factor).max(1).min(max_w);
            let dh = (rh / factor).max(1).min(max_h);
            SpriteRect {
                sheet,
                x: placement.x + dx,
                y: placement.y + dy,
                w: dw,
                h: dh,
                orig_w: (factor > 1).then_some(rw),
                orig_h: (factor > 1).then_some(rh),
            }
        }
        None => SpriteRect {
            sheet,
            x: placement.x,
            y: placement.y,
            w: placement.w,
            h: placement.h,
            orig_w: (factor > 1).then_some(orig_slice_dims.0),
            orig_h: (factor > 1).then_some(orig_slice_dims.1),
        },
    }
}
