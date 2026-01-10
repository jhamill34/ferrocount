use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::error::LoadError;
use crate::parser;
use crate::types::Directive;

pub struct FileLoader {
    base_path: PathBuf,
    loaded_files: HashSet<PathBuf>,
}

impl FileLoader {
    pub fn new(base_path: impl AsRef<Path>) -> Self {
        FileLoader {
            base_path: base_path.as_ref().to_path_buf(),
            loaded_files: HashSet::new(),
        }
    }

    pub fn load_file(&mut self, path: impl AsRef<Path>) -> Result<Vec<Directive>, LoadError> {
        let resolved_path = self.resolve_path(path.as_ref());

        // Check for circular includes
        if self.loaded_files.contains(&resolved_path) {
            return Err(LoadError::CircularInclude(resolved_path));
        }

        // Mark file as loaded
        self.loaded_files.insert(resolved_path.clone());

        // Read file content
        let content = fs::read_to_string(&resolved_path).map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                LoadError::FileNotFound(resolved_path.clone())
            } else {
                LoadError::Io(e)
            }
        })?;

        // Parse the file
        let directives = parser::parse_file(&content)?;

        // Process includes
        self.process_includes(directives, resolved_path.parent())
    }

    fn resolve_path(&self, path: &Path) -> PathBuf {
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            self.base_path.join(path)
        }
    }

    fn process_includes(
        &mut self,
        directives: Vec<Directive>,
        current_dir: Option<&Path>,
    ) -> Result<Vec<Directive>, LoadError> {
        let mut result = Vec::new();

        for directive in directives {
            match directive {
                Directive::Include { filename } => {
                    // Save current base path
                    let old_base = self.base_path.clone();

                    // Update base path to the current file's directory
                    // so the include is resolved relative to the current file
                    if let Some(dir) = current_dir {
                        self.base_path = dir.to_path_buf();
                    }

                    // Recursively load the included file (will be resolved relative to updated base_path)
                    let included_directives = self.load_file(&filename)?;

                    // Restore base path
                    self.base_path = old_base;

                    // Add all directives from the included file
                    result.extend(included_directives);
                }
                _ => {
                    // Add non-include directives directly
                    result.push(directive);
                }
            }
        }

        Ok(result)
    }
}
