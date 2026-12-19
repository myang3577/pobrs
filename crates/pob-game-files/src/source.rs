//! A game install: the `Bundles2` folder in a `Content.ggpk` pack or on disk (Steam).

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::ops::Range;
use std::path::{Path, PathBuf};

use crate::bundle::{BundleHead, FIXED_HEAD_LEN};
use crate::error::Error;
use crate::ggpk::Ggpk;
use crate::index::{BundleIndex, FileLocation};

const INDEX_PATH: &str = "Bundles2/_.index.bin";

/// Where the `Bundles2` folder is.
pub enum Source {
    /// A `Content.ggpk` pack (the standalone client on Windows and macOS).
    Ggpk(Ggpk),
    /// The install folder that holds `Bundles2` (the Steam client).
    Folder(PathBuf),
}

impl Source {
    /// Opens `path`: a `Content.ggpk` file, or a folder that holds `Bundles2`.
    ///
    /// # Errors
    ///
    /// Returns an error if the pack does not open.
    pub fn open(path: &Path) -> Result<Self, Error> {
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

/// The files of a game install, by their path in the bundle index.
pub struct GameFiles {
    source: Source,
    index: BundleIndex,
}

impl GameFiles {
    /// Opens a game install and reads its bundle index.
    ///
    /// # Errors
    ///
    /// Returns an error if the install or its bundle index does not read.
    pub fn open(path: &Path) -> Result<Self, Error> {
        let source = Source::open(path)?;
        let index = BundleIndex::parse(&source.read(INDEX_PATH)?)?;
        Ok(Self { source, index })
    }

    /// The bundle index.
    #[must_use]
    pub const fn index(&self) -> &BundleIndex {
        &self.index
    }

    /// The source of the bundles.
    #[must_use]
    pub const fn source(&self) -> &Source {
        &self.source
    }

    /// Reads a file by its path (for example `Data/BaseItemTypes.datc64`). It reads and
    /// decompresses only the bundle blocks that hold the file.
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
        let head = BundleHead::parse(&head_bytes)?;
        let range = location.offset..location.offset + location.len;
        let span = head.span(&range)?;
        let compressed = self
            .source
            .read_range(&bundle_path, span.compressed.clone())?;
        head.decompress(&span, &compressed, &range)
    }
}
