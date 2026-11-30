use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use sha2::{Digest, Sha256};

#[derive(Clone)]
pub struct Store {
    path: PathBuf,
}

impl Store {
    pub fn new(workspace: &Path, directory: &Path) -> io::Result<Self> {
        fs::create_dir_all(directory)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(directory, fs::Permissions::from_mode(0o700))?;
        }

        let mut hash = Sha256::new();
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            hash.update(workspace.as_os_str().as_bytes());
        }
        #[cfg(not(unix))]
        hash.update(workspace.to_string_lossy().as_bytes());

        let name = format!("{:x}", hash.finalize());
        Ok(Self {
            path: directory.join(name),
        })
    }

    pub fn checkpoint(&self, context: &str) -> Result<(), String> {
        if context.is_empty() {
            return Err("Empty context".into());
        }
        if context.len() > 4096 {
            return Err("Context size exceeded".into());
        }

        self.write_checkpoint(context)
            .map_err(|_| "File write failure".into())
    }

    pub fn resume(&self) -> Result<String, String> {
        match fs::read_to_string(&self.path) {
            Ok(context) => Ok(context),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                Ok("No checkpoint found.".into())
            }
            Err(error) if error.kind() == io::ErrorKind::InvalidData => Err("Invalid UTF-8".into()),
            Err(_) => Err("File read failure".into()),
        }
    }

    fn write_checkpoint(&self, context: &str) -> io::Result<()> {
        let mut file = tempfile::NamedTempFile::new_in(self.path.parent().unwrap())?;
        file.write_all(context.as_bytes())?;
        file.persist(&self.path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_and_overwrites_context_across_instances() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(Path::new("/workspace"), dir.path()).unwrap();
        assert_eq!(store.resume().unwrap(), "No checkpoint found.");
        let context = " 한글\n  JSON: {\"x\": 1}\n\n";
        store.checkpoint(context).unwrap();
        let other = Store::new(Path::new("/workspace"), dir.path()).unwrap();
        assert_eq!(other.resume().unwrap(), context);
        other.checkpoint("replacement").unwrap();
        assert_eq!(store.resume().unwrap(), "replacement");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        assert!(store.path.extension().is_none());
    }

    #[test]
    fn isolates_workspaces_and_validates_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let first = Store::new(Path::new("/one"), dir.path()).unwrap();
        let second = Store::new(Path::new("/two"), dir.path()).unwrap();
        assert!(first.checkpoint("").is_err());
        assert!(first.checkpoint(&"가".repeat(1366)).is_err());
        first.checkpoint(&"a".repeat(4096)).unwrap();
        assert_eq!(second.resume().unwrap(), "No checkpoint found.");
        assert_eq!(first.resume().unwrap().len(), 4096);
        fs::write(&first.path, [0xff]).unwrap();
        assert_eq!(first.resume().unwrap_err(), "Invalid UTF-8");
    }
}
