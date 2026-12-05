use std::{
    collections::VecDeque,
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};

use sha2::{Digest, Sha256};

const QUEUE_HEADER: &[u8] = b"\xffnentipede-queue-v1\n";
const MAX_CONTEXT_BYTES: usize = 65536;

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
        if context.len() > MAX_CONTEXT_BYTES {
            return Err("Context size exceeded".into());
        }

        let _lock = self.lock_queue().map_err(|_| "File lock failure")?;
        let mut queue = self.read_queue()?;
        queue.push_back(context.into());
        self.write_queue(&queue)
            .map_err(|_| "File write failure".into())
    }

    pub fn resume(&self) -> Result<String, String> {
        let _lock = self.lock_queue().map_err(|_| "File lock failure")?;
        let mut queue = self.read_queue()?;
        let Some(context) = queue.pop_front() else {
            return Ok("No checkpoint found.".into());
        };
        self.write_queue(&queue).map_err(|_| "File write failure")?;
        Ok(context)
    }

    fn lock_queue(&self) -> io::Result<File> {
        let lock = File::options()
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.path.with_extension("lock"))?;
        lock.lock()?;
        Ok(lock)
    }

    fn read_queue(&self) -> Result<VecDeque<String>, &'static str> {
        let bytes = match fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(VecDeque::new()),
            Err(_) => return Err("File read failure"),
        };
        if let Some(queue) = bytes.strip_prefix(QUEUE_HEADER) {
            return serde_json::from_slice(queue).map_err(|_| "File read failure");
        }

        let context = String::from_utf8(bytes).map_err(|_| "Invalid UTF-8")?;
        Ok(VecDeque::from([context]))
    }

    fn write_queue(&self, queue: &VecDeque<String>) -> io::Result<()> {
        let mut file = tempfile::NamedTempFile::new_in(self.path.parent().unwrap())?;
        file.write_all(QUEUE_HEADER)?;
        serde_json::to_writer(file.as_file_mut(), queue)?;
        file.persist(&self.path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn consumes_checkpoints_in_order_across_instances() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(Path::new("/workspace"), dir.path()).unwrap();
        assert_eq!(store.resume().unwrap(), "No checkpoint found.");
        let context = " 한글\n  JSON: {\"x\": 1}\n\n";
        store.checkpoint(context).unwrap();
        let other = Store::new(Path::new("/workspace"), dir.path()).unwrap();
        other.checkpoint("second").unwrap();
        assert_eq!(other.resume().unwrap(), context);
        assert_eq!(store.resume().unwrap(), "second");
        assert_eq!(other.resume().unwrap(), "No checkpoint found.");
    }

    #[test]
    fn preserves_legacy_checkpoint_at_the_front() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(Path::new("/workspace"), dir.path()).unwrap();
        let legacy = r#"["context", "written as JSON"]"#;
        fs::write(&store.path, legacy).unwrap();
        store.checkpoint("new checkpoint").unwrap();

        assert_eq!(store.resume().unwrap(), legacy);
        assert_eq!(store.resume().unwrap(), "new checkpoint");
        assert_eq!(store.resume().unwrap(), "No checkpoint found.");
    }

    #[test]
    fn isolates_workspaces_and_validates_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let first = Store::new(Path::new("/one"), dir.path()).unwrap();
        let second = Store::new(Path::new("/two"), dir.path()).unwrap();
        assert!(first.checkpoint("").is_err());
        assert!(first.checkpoint(&"가".repeat(21846)).is_err());
        first.checkpoint(&"a".repeat(MAX_CONTEXT_BYTES)).unwrap();
        assert_eq!(second.resume().unwrap(), "No checkpoint found.");
        assert_eq!(first.resume().unwrap().len(), MAX_CONTEXT_BYTES);
        fs::write(&first.path, [0xff]).unwrap();
        assert_eq!(first.resume().unwrap_err(), "Invalid UTF-8");
    }
}
