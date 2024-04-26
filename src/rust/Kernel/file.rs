use std::fs::{self, File};
use std::io::{self, Read, Write, BufReader, BufWriter};
use std::path::Path;
use log::{info, warn, error};

pub struct FileManager;

impl FileManager {
    /// Reads the entire contents of a file into a string.
    pub fn read_file(path: &str) -> io::Result<String> {
        let path = Path::new(path);
        if !path.exists() {
            error!("File does not exist: {}", path.display());
            return Err(io::Error::new(io::ErrorKind::NotFound, "File not found"));
        }

        let file = File::open(path)?;
        let mut buf_reader = BufReader::new(file);
        let mut contents = String::new();
        buf_reader.read_to_string(&mut contents)?;
        info!("Successfully read from file: {}", path.display());
        Ok(contents)
    }

    /// Writes data to a file, creating it if it does not exist.
    pub fn write_file(path: &str, data: &str) -> io::Result<()> {
        let path = Path::new(path);
        let file = File::create(path)?;
        let mut buf_writer = BufWriter::new(file);
        buf_writer.write_all(data.as_bytes())?;
        info!("Successfully wrote to file: {}", path.display());
        Ok(())
    }

    /// Deletes a file.
    pub fn delete_file(path: &str) -> io::Result<()> {
        let path = Path::new(path);
        if !path.exists() {
            warn!("Attempt to delete non-existing file: {}", path.display());
            return Err(io::Error::new(io::ErrorKind::NotFound, "File not found"));
        }

        fs::remove_file(path)?;
        info!("Successfully deleted file: {}", path.display());
        Ok(())
    }

    /// Checks if a file exists.
    pub fn file_exists(path: &str) -> bool {
        Path::new(path).exists()
    }
}
