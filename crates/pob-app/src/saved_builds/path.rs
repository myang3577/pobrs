//! Paths of saved builds and folders, relative to the builds directory.
//!
//! A path uses `/` between its parts, for example `Leveling/My build`. The path of a build has no
//! file extension.

use std::path::PathBuf;

use crate::AppError;

/// File extension of a saved build.
pub(super) const EXTENSION: &str = "xml";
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
pub(super) fn validate_name(kind: &str, name: &str) -> Result<(), AppError> {
    let invalid = |reason: &str| Err(AppError::InvalidInput(format!("{kind} name {reason}")));
    if name.trim().is_empty() {
        return invalid("is empty");
    }
    if name.len() + 1 + EXTENSION.len() > MAX_FILE_NAME_BYTES {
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

/// A path that cannot leave the builds directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct StorePath {
    /// The path with `/` between its parts.
    pub(super) text: String,
    /// The folder of the path. Empty for the builds directory.
    pub(super) folder: String,
    /// The last part of the path.
    pub(super) name: String,
}

impl StorePath {
    fn parse(kind: &str, text: &str, trim_name: bool) -> Result<Self, AppError> {
        let (folder, name) = text.rsplit_once('/').unwrap_or(("", text));
        let name = if trim_name { name.trim() } else { name };
        if !folder.is_empty() {
            folder
                .split('/')
                .try_for_each(|part| validate_name("folder", part))?;
        } else if text.starts_with('/') {
            return Err(AppError::InvalidInput("folder name is empty".to_owned()));
        }
        validate_name(kind, name)?;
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

    /// The path of a saved build that exists.
    pub(super) fn build(text: &str) -> Result<Self, AppError> {
        Self::parse("build", text, false)
    }

    /// The path of a new build. Blank space around its name goes away.
    pub(super) fn new_build(text: &str) -> Result<Self, AppError> {
        Self::parse("build", text, true)
    }

    /// The path of a folder that exists.
    pub(super) fn folder(text: &str) -> Result<Self, AppError> {
        Self::parse("folder", text, false)
    }

    /// The path of a new folder. Blank space around its name goes away.
    pub(super) fn new_folder(text: &str) -> Result<Self, AppError> {
        Self::parse("folder", text, true)
    }

    /// The directories from the builds directory to the folder of the path.
    pub(super) fn parents(&self) -> impl Iterator<Item = PathBuf> + '_ {
        let parts: Vec<&str> = self.folder.split('/').filter(|p| !p.is_empty()).collect();
        (1..=parts.len()).map(move |count| parts[..count].iter().collect())
    }

    /// The file of a build with this path.
    pub(super) fn build_file(&self) -> PathBuf {
        let mut file = PathBuf::from(&self.folder);
        file.push(format!("{}.{EXTENSION}", self.name));
        file
    }

    /// The directory of a folder with this path.
    pub(super) fn folder_dir(&self) -> PathBuf {
        PathBuf::from(&self.text)
    }

    /// Returns true if this path is inside the folder `folder`.
    pub(super) fn is_inside(&self, folder: &Self) -> bool {
        self.text
            .strip_prefix(&folder.text)
            .is_some_and(|rest| rest.starts_with('/'))
    }
}
