//! Paths of saved documents and folders, relative to a store directory.
//!
//! A path uses `/` between its parts, for example `Leveling/My build`. The path of a document has
//! no file extension.

use std::path::PathBuf;

use crate::BuildError;

/// Longest file name in UTF-8 bytes (`NAME_MAX` of common file systems).
const MAX_FILE_NAME_BYTES: usize = 255;
/// Device names that Windows reserves in every directory, with or without an extension.
const WINDOWS_RESERVED: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];
/// Characters that file systems of the supported platforms reject.
const FORBIDDEN_CHARS: [char; 9] = ['/', '\\', ':', '*', '?', '"', '<', '>', '|'];

/// Returns true if the part before the first '.' is a Windows device name, such as `CON.foo`.
fn is_windows_reserved(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end();
    let upper = stem.to_ascii_uppercase();
    let numbered = |prefix: &str| {
        upper
            .strip_prefix(prefix)
            .is_some_and(|n| matches!(n.as_bytes(), [b'1'..=b'9']))
    };
    WINDOWS_RESERVED.contains(&upper.as_str()) || numbered("COM") || numbered("LPT")
}

/// Returns an error if a file or folder name can leave its directory or is not portable.
///
/// Pass an empty `extension` for folder names, or the store extension (without a leading dot) for
/// document file names.
pub(super) fn validate_name(kind: &str, name: &str, extension: &str) -> Result<(), BuildError> {
    let invalid = |reason: &str| Err(BuildError::InvalidInput(format!("{kind} name {reason}")));
    if name.trim().is_empty() {
        return invalid("is empty");
    }
    let suffix_len = if extension.is_empty() {
        0
    } else {
        1 + extension.len()
    };
    if name.len() + suffix_len > MAX_FILE_NAME_BYTES {
        return invalid("is too long");
    }
    if is_windows_reserved(name) {
        return invalid("is a reserved device name");
    }
    if name.chars().all(|c| c == '.' || c.is_whitespace()) {
        return invalid("has only dots");
    }
    if name
        .chars()
        .any(|c| c.is_control() || FORBIDDEN_CHARS.contains(&c))
    {
        return invalid("contains a forbidden character");
    }
    Ok(())
}

/// A path that cannot leave the store directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct StorePath {
    /// The path with `/` between its parts.
    pub(super) text: String,
    /// The folder of the path. Empty for the store root directory.
    pub(super) folder: String,
    /// The last part of the path.
    pub(super) name: String,
}

impl StorePath {
    fn parse(kind: &str, text: &str, extension: &str, trim_name: bool) -> Result<Self, BuildError> {
        let (folder, name) = text.rsplit_once('/').unwrap_or(("", text));
        let name = if trim_name { name.trim() } else { name };
        if !folder.is_empty() {
            folder
                .split('/')
                .try_for_each(|part| validate_name("folder", part, ""))?;
        } else if text.starts_with('/') {
            return Err(BuildError::InvalidInput("folder name is empty".to_owned()));
        }
        validate_name(kind, name, extension)?;
        let text = if folder.is_empty() {
            name.to_owned()
        } else {
            format!("{folder}/{name}")
        };
        Ok(Self {
            text,
            folder: folder.to_owned(),
            name: name.to_owned(),
        })
    }

    /// The path of a saved document that exists.
    pub(super) fn document(text: &str, extension: &str) -> Result<Self, BuildError> {
        Self::parse("document", text, extension, false)
    }

    /// The path of a new document. Blank space around its name goes away.
    pub(super) fn new_document(text: &str, extension: &str) -> Result<Self, BuildError> {
        Self::parse("document", text, extension, true)
    }

    /// The path of a folder that exists.
    pub(super) fn folder(text: &str) -> Result<Self, BuildError> {
        Self::parse("folder", text, "", false)
    }

    /// The path of a new folder. Blank space around its name goes away.
    pub(super) fn new_folder(text: &str) -> Result<Self, BuildError> {
        Self::parse("folder", text, "", true)
    }

    /// The directories from the store root to the folder of the path.
    pub(super) fn parents(&self) -> impl Iterator<Item = PathBuf> + '_ {
        let parts: Vec<&str> = self.folder.split('/').filter(|p| !p.is_empty()).collect();
        (1..=parts.len()).map(move |count| parts[..count].iter().collect())
    }

    /// The file of a document with this path and `extension`.
    pub(super) fn file(&self, extension: &str) -> PathBuf {
        let mut file = PathBuf::from(&self.folder);
        file.push(format!("{}.{extension}", self.name));
        file
    }

    /// The directory of a folder with this path.
    pub(super) fn folder_dir(&self) -> PathBuf {
        PathBuf::from(&self.text)
    }
}
