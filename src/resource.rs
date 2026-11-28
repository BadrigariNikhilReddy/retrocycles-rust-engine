//! Read-only access to a configured filesystem resource tree.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Debug)]
pub struct ResourceRoot {
    path: PathBuf,
    canonical: PathBuf,
}

impl ResourceRoot {
    pub fn from_path(path: impl Into<PathBuf>) -> io::Result<Self> {
        let path = path.into();
        let canonical = fs::canonicalize(&path)?;
        if !canonical.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::NotADirectory,
                format!("not a resource directory: {}", path.display()),
            ));
        }
        Ok(Self { path, canonical })
    }

    pub fn root(&self) -> &Path {
        &self.path
    }

    /// Read a resource by its path relative to this root.
    pub fn read(&self, relative: impl AsRef<Path>) -> io::Result<Vec<u8>> {
        fs::read(self.checked_path(relative.as_ref())?)
    }

    pub fn contains(&self, relative: impl AsRef<Path>) -> bool {
        self.checked_path(relative.as_ref())
            .is_ok_and(|path| path.is_file())
    }

    /// Search relative directories in priority order for a file. An empty
    /// search directory refers to the root itself.
    pub fn locate<P: AsRef<Path>>(
        &self,
        relative: impl AsRef<Path>,
        search_directories: &[P],
    ) -> Option<PathBuf> {
        let relative = relative_path(relative.as_ref()).ok()?;
        search_directories.iter().find_map(|directory| {
            let candidate = directory.as_ref().join(&relative);
            self.contains(&candidate).then(|| self.path.join(candidate))
        })
    }

    fn checked_path(&self, relative: &Path) -> io::Result<PathBuf> {
        let relative = relative_path(relative)?;
        let resolved = fs::canonicalize(self.canonical.join(relative))?;
        if !resolved.starts_with(&self.canonical) {
            return Err(outside_root());
        }
        Ok(resolved)
    }
}

fn relative_path(path: &Path) -> io::Result<PathBuf> {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => normalized.push(part),
            Component::CurDir => {}
            _ => return Err(outside_root()),
        }
    }
    if normalized.as_os_str().is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "resource path is empty",
        ));
    }
    Ok(normalized)
}

fn outside_root() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        "resource path must stay inside the resource directory",
    )
}
