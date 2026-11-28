//! Ordered configuration directives with recursive include expansion.

use crate::resource::ResourceRoot;
use std::collections::HashSet;
use std::io;
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Debug)]
pub struct ConfigDirective {
    pub name: String,
    pub value: String,
    pub source: PathBuf,
    pub line: usize,
}

#[derive(Clone, Debug, Default)]
pub struct ConfigProgram {
    directives: Vec<ConfigDirective>,
}

impl ConfigProgram {
    pub fn load(root: &ResourceRoot, entry: impl AsRef<Path>) -> io::Result<Self> {
        Self::load_files(root, &[entry.as_ref()])
    }

    /// Load configuration files in order, matching the engine's override order.
    pub fn load_files<P: AsRef<Path>>(root: &ResourceRoot, entries: &[P]) -> io::Result<Self> {
        Self::load_from(root, Path::new("config"), entries)
    }

    /// Load files and their includes from a caller-selected resource directory.
    pub fn load_from<P: AsRef<Path>>(
        root: &ResourceRoot,
        directory: &Path,
        entries: &[P],
    ) -> io::Result<Self> {
        let mut program = Self::default();
        for entry in entries {
            let mut include_stack = HashSet::new();
            let entry = normalize_config_path(entry.as_ref())?;
            program.load_file(root, directory, &entry, &mut include_stack, 0)?;
        }
        Ok(program)
    }

    pub fn directives(&self) -> &[ConfigDirective] {
        &self.directives
    }

    /// Append settings after the loaded files, preserving override order.
    pub fn with_overrides(&self, overrides: impl IntoIterator<Item = (String, String)>) -> Self {
        let mut merged = self.clone();
        for (line, (name, value)) in overrides.into_iter().enumerate() {
            merged.directives.push(ConfigDirective {
                name,
                value,
                source: PathBuf::from("<overrides>"),
                line: line + 1,
            });
        }
        merged
    }

    /// Return the most recently loaded directive with this name, case-insensitively.
    pub fn latest(&self, name: &str) -> Option<&ConfigDirective> {
        self.directives
            .iter()
            .rev()
            .find(|directive| directive.name.eq_ignore_ascii_case(name))
    }

    fn load_file(
        &mut self,
        root: &ResourceRoot,
        directory: &Path,
        relative: &Path,
        include_stack: &mut HashSet<String>,
        depth: usize,
    ) -> io::Result<()> {
        if depth > 64 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "configuration include depth exceeded 64 files",
            ));
        }

        let key = relative
            .to_string_lossy()
            .replace('\\', "/")
            .to_ascii_lowercase();
        if !include_stack.insert(key.clone()) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("configuration include cycle at {}", relative.display()),
            ));
        }

        let asset_path = directory.join(relative);
        let bytes = root.read(&asset_path)?;
        let text = String::from_utf8_lossy(&bytes);
        let mut lines = text.lines().enumerate().peekable();

        while let Some((index, physical_line)) = lines.next() {
            let mut line = physical_line.trim_end_matches('\r').to_owned();

            while line.ends_with('\\') {
                line.pop();
                if line.ends_with('\\') {
                    break;
                }
                if let Some((_, continuation)) = lines.next() {
                    line.push_str(continuation.trim_start());
                }
            }

            let content = line.trim_start();
            if content.is_empty() || content.starts_with('#') {
                continue;
            }

            let split = content.find(char::is_whitespace).unwrap_or(content.len());
            let name = content[..split].to_ascii_uppercase();
            let value = content[split..].trim_start().to_owned();

            if name == "INCLUDE" || name == "SINCLUDE" {
                let include_name = unquote_include(&value).ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!(
                            "missing include path at {}:{}",
                            relative.display(),
                            index + 1
                        ),
                    )
                })?;
                let include_path = normalize_config_path(Path::new(include_name))?;
                self.load_file(root, directory, &include_path, include_stack, depth + 1)?;
                continue;
            }

            self.directives.push(ConfigDirective {
                name,
                value,
                source: relative.to_path_buf(),
                line: index + 1,
            });
        }

        include_stack.remove(&key);
        Ok(())
    }
}

fn normalize_config_path(path: &Path) -> io::Result<PathBuf> {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => normalized.push(part),
            Component::CurDir => {}
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "configuration path must stay inside the config directory",
                ));
            }
        }
    }
    if normalized.as_os_str().is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "configuration filename is empty",
        ));
    }
    Ok(normalized)
}

fn unquote_include(value: &str) -> Option<&str> {
    let value = value.trim();
    let path = if value.starts_with('"') && value.ends_with('"') && value.len() >= 2 {
        &value[1..value.len() - 1]
    } else {
        value.split_whitespace().next().unwrap_or_default()
    };
    (!path.is_empty()).then_some(path)
}
