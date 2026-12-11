use std::collections::BTreeSet;
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::path::{Path, PathBuf};
use tanto_driver::profile::Profile;

pub struct ProfileLibrary {
    root: Option<PathBuf>,
    session_paths: BTreeSet<PathBuf>,
}

impl ProfileLibrary {
    pub fn new() -> Self {
        let data = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .filter(|path| path.is_absolute())
                    .map(|path| path.join(".local/share"))
            });
        Self {
            root: data.map(|path| path.join("tanto-t4")),
            session_paths: BTreeSet::new(),
        }
    }

    pub fn picker_folder(&self) -> PathBuf {
        if let Some(root) = &self.root {
            let folder = root.join("profiles");
            if fs::create_dir_all(&folder).is_ok() {
                return folder;
            }
        }
        // KDialog uses the user's last location when given an empty start path.
        PathBuf::new()
    }

    pub fn entries(&self) -> Vec<PathBuf> {
        let mut paths = self.session_paths.clone();
        if let Some(root) = &self.root {
            paths.extend(profile_files(&root.join("profiles")).unwrap_or_default());
            paths.extend(linked_paths(&root.join("bookmarks")).map(|(_, target)| target));
            for (_, hidden) in linked_paths(&root.join("hidden")) {
                paths.remove(&hidden);
            }
        }
        let mut paths: Vec<_> = paths.into_iter().filter(|path| path.is_file()).collect();
        paths.sort_by(|left, right| {
            left.file_name()
                .cmp(&right.file_name())
                .then_with(|| left.cmp(right))
        });
        paths
    }

    /// Keep a link to the original file, not a second copy of the profile.
    pub fn remember(&mut self, path: &Path) -> io::Result<()> {
        let path = path.canonicalize()?;
        self.session_paths.insert(path.clone());

        let root = self
            .root
            .as_ref()
            .ok_or_else(|| io::Error::other("No application data directory is available."))?;
        record_link(&root.join("bookmarks"), &path)?;
        for (marker, target) in linked_paths(&root.join("hidden")) {
            if target == path {
                fs::remove_file(marker)?;
            }
        }
        Ok(())
    }

    /// Hide a profile across restarts without changing its file.
    pub fn hide(&mut self, path: &Path) -> io::Result<()> {
        let root = self
            .root
            .as_ref()
            .ok_or_else(|| io::Error::other("No application data directory is available."))?;
        record_link(&root.join("hidden"), path)?;
        self.session_paths.remove(path);
        Ok(())
    }

    pub fn find_profiles(folder: &Path) -> io::Result<Vec<PathBuf>> {
        Ok(profile_files(folder)?
            .into_iter()
            .filter(|file| Profile::load(file).is_ok())
            .collect())
    }
}

fn linked_paths(folder: &Path) -> impl Iterator<Item = (PathBuf, PathBuf)> {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let path = entry.path();
            fs::read_link(&path).ok().map(|target| (path, target))
        })
}

fn record_link(folder: &Path, path: &Path) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let mut key = DefaultHasher::new();
    path.hash(&mut key);
    for disambiguator in 0.. {
        let link = folder.join(format!("{:016x}-{disambiguator}", key.finish()));
        match std::os::unix::fs::symlink(path, &link) {
            Ok(()) => return Ok(()),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                if fs::read_link(link).is_ok_and(|target| target == path) {
                    return Ok(());
                }
            }
            Err(error) => return Err(error),
        }
    }
    unreachable!("unbounded profile link disambiguators")
}

fn profile_files(folder: &Path) -> io::Result<Vec<PathBuf>> {
    Ok(fs::read_dir(folder)?
        .flatten()
        .map(|entry| entry.path())
        .filter(|file| {
            file.extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| {
                    extension.eq_ignore_ascii_case("json") || extension.eq_ignore_ascii_case("pro")
                })
        })
        .filter_map(|file| file.canonicalize().ok())
        .filter(|file| file.is_file())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_multiple_profiles_across_restarts_without_copying_them() {
        let scratch =
            std::env::temp_dir().join(format!("tanto-profile-library-{}", std::process::id()));
        fs::create_dir_all(&scratch).unwrap();
        let data = scratch.join("data");
        let external = scratch.join("external");
        fs::create_dir_all(&external).unwrap();

        let mut library = ProfileLibrary {
            root: Some(data.clone()),
            session_paths: BTreeSet::new(),
        };
        let internal_profile = library.picker_folder().join("Daily.json");
        Profile::main().save(&internal_profile).unwrap();
        let external_profile = external.join("Game profile.json");
        Profile::main().save(&external_profile).unwrap();
        fs::write(external.join("other.json"), "{}").unwrap();
        assert_eq!(
            ProfileLibrary::find_profiles(&external).unwrap(),
            std::slice::from_ref(&external_profile)
        );
        library.remember(&external_profile).unwrap();
        library.remember(&external_profile).unwrap();

        let restarted = ProfileLibrary {
            root: Some(data.clone()),
            session_paths: BTreeSet::new(),
        };
        assert_eq!(
            restarted.entries(),
            [internal_profile.clone(), external_profile.clone()]
        );
        library.hide(&internal_profile).unwrap();
        library.hide(&external_profile).unwrap();
        assert!(internal_profile.is_file() && external_profile.is_file());
        assert!(restarted.entries().is_empty());
        library.remember(&internal_profile).unwrap();
        library.remember(&external_profile).unwrap();
        assert_eq!(
            restarted.entries(),
            [internal_profile.clone(), external_profile.clone()]
        );
        fs::remove_file(external_profile).unwrap();
        assert_eq!(restarted.entries(), [internal_profile]);
        fs::remove_dir_all(scratch).unwrap();
    }
}
