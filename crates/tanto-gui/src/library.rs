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
        // Without a start folder the desktop chooses one.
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
        // The app shows every name with a capital letter, so ignore case here.
        paths.sort_by_cached_key(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            (name.to_lowercase(), path.clone())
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

    /// Write a file for the Windows app. A new one stays out of the list, where it would
    /// look like a second copy of the profile. Opening it adds it.
    pub fn export<T>(
        &mut self,
        path: &Path,
        write: impl FnOnce(&Path) -> Result<T, String>,
    ) -> Result<T, String> {
        let listed = |library: &Self| {
            path.canonicalize()
                .ok()
                .filter(|path| library.entries().contains(path))
        };
        let listed_before = listed(self).is_some();
        let result = write(path)?;
        if !listed_before {
            if let Some(path) = listed(self) {
                // The export worked. At worst, the file is listed.
                let _ = self.hide(&path);
            }
        }
        Ok(result)
    }

    /// Rename a listed profile's file, keeping its folder and file type.
    pub fn rename(&mut self, path: &Path, name: &str) -> Result<PathBuf, String> {
        if !self.entries().iter().any(|entry| entry == path) {
            return Err("This profile is no longer in the list.".into());
        }
        let extension = path
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or("json");
        let mut name = name.trim();
        // Accept a name typed with the file type.
        if let Some((stem, typed)) = name.rsplit_once('.') {
            if typed.eq_ignore_ascii_case(extension) {
                name = stem.trim_end();
            }
        }
        if name.is_empty() || name.starts_with('.') || name.contains(['/', '\0']) {
            return Err("Enter a name without “/” that does not start with a dot.".into());
        }
        let target = path.with_file_name(format!("{name}.{extension}"));
        if target == path {
            return Ok(target);
        }
        move_without_replacing(path, &target).map_err(|error| {
            if error.kind() == io::ErrorKind::AlreadyExists {
                "A profile with this name already exists.".to_owned()
            } else {
                format!("Could not rename the profile: {error}")
            }
        })?;

        self.session_paths.remove(path);
        if let Some(root) = &self.root {
            for (link, linked) in linked_paths(&root.join("bookmarks")) {
                if linked == path {
                    // A link that stays behind points nowhere and is not listed.
                    let _ = fs::remove_file(link);
                }
            }
        }
        // The file is renamed already. If this fails, it is listed for this session.
        let _ = self.remember(&target);
        Ok(target)
    }

    pub fn find_profiles(folder: &Path) -> io::Result<Vec<PathBuf>> {
        Ok(profile_files(folder)?
            .into_iter()
            .filter(|file| Profile::load(file).is_ok())
            .collect())
    }
}

/// `fs::rename` would replace an existing file. Creating a link never does.
fn move_without_replacing(from: &Path, to: &Path) -> io::Result<()> {
    match fs::hard_link(from, to) {
        Ok(()) => fs::remove_file(from),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Err(error),
        // Some file systems, such as FAT, have no links.
        Err(_) if to.symlink_metadata().is_ok() => Err(io::ErrorKind::AlreadyExists.into()),
        Err(_) => fs::rename(from, to),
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

    #[test]
    fn renames_a_profile_without_replacing_files() {
        let scratch =
            std::env::temp_dir().join(format!("tanto-profile-rename-{}", std::process::id()));
        fs::create_dir_all(&scratch).unwrap();
        let data = scratch.join("data");
        let mut library = ProfileLibrary {
            root: Some(data.clone()),
            session_paths: BTreeSet::new(),
        };
        let internal = library.picker_folder().join("Daily.json");
        Profile::main().save(&internal).unwrap();
        let external = scratch.join("Game.PRO");
        fs::write(&external, "external").unwrap();
        library.remember(&external).unwrap();

        // The folder and the file type stay, and the list survives a restart.
        let renamed = library.rename(&external, " Work 1.5 ").unwrap();
        assert_eq!(renamed, scratch.join("Work 1.5.PRO"));
        assert_eq!(fs::read_to_string(&renamed).unwrap(), "external");
        let daily = library.rename(&internal, "Home.json").unwrap();
        assert_eq!(daily, internal.with_file_name("Home.json"));
        let restarted = ProfileLibrary {
            root: Some(data.clone()),
            session_paths: BTreeSet::new(),
        };
        assert_eq!(restarted.entries(), [daily.clone(), renamed.clone()]);
        assert_eq!(linked_paths(&data.join("bookmarks")).count(), 2);

        // Another file is never replaced, also when it is not in the list.
        let other = daily.with_file_name("Other.json");
        fs::write(&other, "other").unwrap();
        library.hide(&other).unwrap();
        assert!(library.rename(&daily, "Other").is_err());
        assert_eq!(fs::read_to_string(&other).unwrap(), "other");
        for name in ["", "  ", ".json", ".hidden", "../Home", "a/b"] {
            assert!(library.rename(&daily, name).is_err(), "{name:?}");
        }
        assert!(library.rename(&internal, "Gone").is_err());
        assert!(library.rename(&other, "Hidden").is_err());
        assert_eq!(library.rename(&daily, "Home").unwrap(), daily);
        assert!(daily.is_file() && renamed.is_file());

        // The order ignores case: "alpha" comes before "Home" and "Work".
        let lower = daily.with_file_name("alpha.json");
        fs::write(&lower, "lower").unwrap();
        assert_eq!(
            library.entries(),
            [lower.clone(), daily.clone(), renamed.clone()]
        );
        fs::remove_file(lower).unwrap();

        // A name that was hidden before is listed again.
        fs::remove_file(&other).unwrap();
        let reused = library.rename(&daily, "Other").unwrap();
        assert_eq!(library.entries(), [reused, renamed]);
        fs::remove_dir_all(scratch).unwrap();
    }

    #[test]
    fn exported_files_are_not_listed_until_they_are_opened() {
        let scratch =
            std::env::temp_dir().join(format!("tanto-profile-export-{}", std::process::id()));
        let _ = fs::remove_dir_all(&scratch);
        fs::create_dir_all(&scratch).unwrap();
        let mut library = ProfileLibrary {
            root: Some(scratch.canonicalize().unwrap()),
            session_paths: BTreeSet::new(),
        };
        let write = |path: &Path| fs::write(path, "x").map_err(|error| error.to_string());
        let profile = library.picker_folder().join("testing.json");
        write(&profile).unwrap();
        library.remember(&profile).unwrap();

        let exported = profile.with_extension("pro");
        for _ in 0..2 {
            library.export(&exported, write).unwrap();
            assert_eq!(library.entries(), std::slice::from_ref(&profile));
        }
        library.session_paths.clear();
        assert_eq!(library.entries(), std::slice::from_ref(&profile));

        // A listed file stays listed when it is replaced.
        library.remember(&exported).unwrap();
        library.export(&exported, write).unwrap();
        assert_eq!(library.entries(), [profile, exported]);

        let failed = library.export(&scratch.join("a.pro"), |_| Err::<(), _>("No.".into()));
        assert_eq!(failed, Err("No.".into()));
        fs::remove_dir_all(scratch).unwrap();
    }
}
