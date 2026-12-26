//! Files that nobody else on this computer can read. On Windows the folder's own rights see to
//! that: those of a user's folder let nobody else in.

use std::io::Write;
use std::path::Path;

use crate::token::random_id;

/// Makes the folder. One that is there and open to others isn't changed, as it can have other uses.
pub fn folder(path: &Path) -> Result<(), String> {
    let told = |e: std::io::Error| format!("{} can't be used: {e}", path.display());
    let mut maker = std::fs::DirBuilder::new();
    maker.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut maker, 0o700);
    maker.create(path).map_err(told)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(path).map_err(told)?.permissions().mode();
        if mode & 0o077 != 0 {
            let path = path.display();
            return Err(format!(
                "Others on this computer can open {path}, which will have the characters and keys \
                 of the group. Close it with: chmod 700 \"{path}\"\n\
                 Or choose another folder with --data"
            ));
        }
    }
    Ok(())
}

/// A folder of the server's own inside of that.
pub fn own_folder(path: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(path)?;
    only_for_me(path, 0o700)
}

/// Closes a file to others, if it is there.
pub fn close(path: &Path) -> std::io::Result<()> {
    match only_for_me(path, 0o600) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        done => done,
    }
}

#[cfg(unix)]
fn only_for_me(path: &Path, mode: u32) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
}

#[cfg(not(unix))]
fn only_for_me(_: &Path, _: u32) -> std::io::Result<()> {
    Ok(())
}

/// Whether others could have rights in a folder, which the server can't see on Windows.
pub fn is_outside(folder: &Path, home: &Path) -> bool {
    match (folder.canonicalize(), home.canonicalize()) {
        (Ok(folder), Ok(home)) => !folder.starts_with(home),
        _ => true,
    }
}

/// Takes away what is only half written since the server ended in between.
pub fn clean(folder: &Path) -> std::io::Result<()> {
    for file in std::fs::read_dir(folder)? {
        let file = file?;
        if file.file_name().to_string_lossy().starts_with(HALF) {
            std::fs::remove_file(file.path())?;
        }
    }
    Ok(())
}

/// An empty file, if there is none yet, before anything writes to it.
pub fn make(path: &Path) -> std::io::Result<()> {
    match create(path) {
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => close(path),
        made => made.map(|_| ()),
    }
}

/// A new file, which is on the disk when this is done.
pub fn write(path: &Path, text: &str) -> std::io::Result<()> {
    let mut file = create(path)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    sync(path.parent().unwrap_or(Path::new(".")))
}

/// What begins like this is only half done.
pub const HALF: &str = "new-";

/// The file is there as a whole or not at all.
pub fn replace(path: &Path, text: &str) -> std::io::Result<()> {
    let folder = path.parent().unwrap_or(Path::new("."));
    let name = random_id().map_err(std::io::Error::other)?;
    let new = folder.join(format!("{HALF}{name}"));
    write(&new, text)?;
    std::fs::rename(&new, path)?;
    sync(folder)
}

/// Which names a folder has is only on the disk after this.
pub fn sync(folder: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    std::fs::File::open(folder)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = folder;
    Ok(())
}

fn create(path: &Path) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}
