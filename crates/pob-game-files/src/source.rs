//! A game install: the `Bundles2` folder in a `Content.ggpk` pack or on disk (Steam).

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::ops::Range;
use std::path::{Path, PathBuf};

use crate::bundle::{BundleHead, FIXED_HEAD_LEN};
use crate::error::Error;
use crate::ggpk::Ggpk;
use crate::index::{BundleIndex, FileLocation};
use crate::reader::to_usize;

pub(crate) const INDEX_PATH: &str = "Bundles2/_.index.bin";
/// The folder of the bundle index and the bundles of the game tables. Its subfolders hold the art.
const TABLE_BUNDLES: &str = "Bundles2";

/// Where the `Bundles2` folder is.
enum Source {
    /// A `Content.ggpk` pack (the standalone client on Windows and macOS).
    Ggpk(Ggpk),
    /// The install folder that holds `Bundles2` (the Steam client).
    Folder(PathBuf),
}

impl Source {
    fn open(path: &Path) -> Result<Self, Error> {
        if path.is_dir() {
            Ok(Self::Folder(path.to_path_buf()))
        } else {
            Ok(Self::Ggpk(Ggpk::open(path)?))
        }
    }

    fn read(&self, path: &str) -> Result<Vec<u8>, Error> {
        match self {
            Self::Ggpk(ggpk) => ggpk.read(path),
            Self::Folder(root) => {
                let full = root.join(path);
                std::fs::read(&full).map_err(|err| Error::io(full.display().to_string(), err))
            }
        }
    }

    fn read_range(&self, path: &str, range: Range<usize>) -> Result<Vec<u8>, Error> {
        match self {
            Self::Ggpk(ggpk) => ggpk.read_range(path, range.start, range.len()),
            Self::Folder(root) => {
                let full = root.join(path);
                let context = || full.display().to_string();
                let mut file = File::open(&full).map_err(|err| Error::io(context(), err))?;
                let file_len = file
                    .metadata()
                    .map_err(|err| Error::io(context(), err))?
                    .len();
                if range.end as u64 > file_len {
                    return Err(Error::format(format!(
                        "range {range:?} is past the end of {} ({file_len})",
                        context()
                    )));
                }
                file.seek(SeekFrom::Start(range.start as u64))
                    .map_err(|err| Error::io(context(), err))?;
                let mut out = vec![0; range.len()];
                file.read_exact(&mut out)
                    .map_err(|err| Error::io(context(), err))?;
                Ok(out)
            }
        }
    }
}

/// The files of a game install, by their path in the bundle index. It only reads the install.
pub struct GameFiles {
    source: Source,
    index: BundleIndex,
}

impl GameFiles {
    /// Opens a game install and reads its bundle index. `path` is a `Content.ggpk` pack, or a
    /// folder that holds `Bundles2` (the Steam client).
    ///
    /// For a pack, it checks the bundle index and the bundles of the game tables with their
    /// `SHA-256`. A Steam folder has no hashes.
    ///
    /// # Errors
    ///
    /// Returns [`Error::UpdateNotFinished`] if the client has not finished its update, and
    /// another error if the install or its bundle index does not read.
    pub fn open(path: &Path) -> Result<Self, Error> {
        let source = Source::open(path)?;
        if let Source::Ggpk(ggpk) = &source {
            ggpk.verify_folder(TABLE_BUNDLES)?;
        }
        let index = BundleIndex::parse(&source.read(INDEX_PATH)?)?;
        Ok(Self { source, index })
    }

    /// The number of files in the bundle index.
    #[must_use]
    pub const fn file_count(&self) -> usize {
        self.index.file_count()
    }

    /// Every path of the path list of the bundle index. It builds the list on each call, which
    /// takes seconds; reads by path do not need it. The list also holds paths that are not in
    /// the file table.
    ///
    /// # Errors
    ///
    /// Returns an error if the path list does not decompress or parse.
    pub fn paths(&self) -> Result<Vec<String>, Error> {
        self.index.paths()
    }

    /// Whether the bundle index has a file. Paths are case-insensitive.
    #[must_use]
    pub fn contains(&self, path: &str) -> bool {
        self.index.find(path).is_some()
    }

    /// Reads a file by its path (for example `Data/BaseItemTypes.datc64`). Paths are
    /// case-insensitive. It reads and decompresses only the bundle blocks that hold the file.
    ///
    /// # Errors
    ///
    /// Returns an error if the path is not in the index or its bundle does not read.
    pub fn read(&self, path: &str) -> Result<Vec<u8>, Error> {
        let location = self
            .index
            .find(path)
            .ok_or_else(|| Error::NotFound(path.to_owned()))?;
        self.read_location(location)
    }

    fn read_location(&self, location: FileLocation) -> Result<Vec<u8>, Error> {
        if location.len == 0 {
            return Ok(Vec::new());
        }
        let name = self
            .index
            .bundle_name(location.bundle)
            .ok_or_else(|| Error::format(format!("no bundle {}", location.bundle)))?;
        let bundle_path = format!("Bundles2/{name}.bundle.bin");
        let fixed = self.source.read_range(&bundle_path, 0..FIXED_HEAD_LEN)?;
        let head_bytes = self
            .source
            .read_range(&bundle_path, 0..BundleHead::len(&fixed)?)?;
        let head = BundleHead::parse(&bundle_path, &head_bytes)?;
        let offset = to_usize(location.offset)?;
        let range = offset..offset + to_usize(location.len)?;
        let span = head.span(&range)?;
        let compressed = self
            .source
            .read_range(&bundle_path, span.compressed.clone())?;
        head.decompress(&bundle_path, &span, &compressed, &range)
    }
}
