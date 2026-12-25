//! One program with everything a benchmark needs, for PCs that have nothing else of it.
//! Windows ignores what comes after the end of a program, so data files can be attached
//! there, with the option to start with. After them comes a list, how long that is, and
//! [`MARK`].

use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom, Write},
    path::Path,
    sync::LazyLock,
};

const MARK: &[u8; 8] = b"UNDPACK1";

/// What is attached to a program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    /// The option that the program starts with, such as `--benchmark`.
    pub option: String,
    /// The name of every file, where it begins, and how long it is.
    files: Vec<(String, u64, u64)>,
}

/// What this program carries, if anything.
pub fn own() -> Option<&'static Package> {
    static OWN: LazyLock<Option<Package>> = LazyLock::new(|| {
        let program = std::env::current_exe().ok()?;
        Package::open(&mut File::open(program).ok()?).ok()?
    });
    OWN.as_ref()
}

/// A file that this program carries.
pub fn read(name: &str) -> Option<io::Result<Vec<u8>>> {
    let (_, start, long) = own()?.find(name)?;
    let read = || part(&mut File::open(std::env::current_exe()?)?, *start, *long);
    Some(read())
}

pub fn has(name: &str) -> bool {
    own().is_some_and(|package| package.find(name).is_some())
}

/// Writes a copy of `program` to `to` that starts with `option`, and carries files:
/// their names, and where they are now.
pub fn write(
    program: &Path,
    to: &Path,
    option: &str,
    files: &[(String, String)],
) -> io::Result<()> {
    let mut source = File::open(program)?;
    if Package::open(&mut source)?.is_some() {
        return Err(io::Error::other("this program is a package already"));
    }
    source.rewind()?;
    let mut out = File::create(to)?;
    let mut end = io::copy(&mut source, &mut out)?;
    let mut list = format!("{option}\n");
    for (name, path) in files {
        let long = io::copy(&mut File::open(path)?, &mut out)?;
        list += &format!("{name}\t{end}\t{long}\n");
        end += long;
    }
    out.write_all(list.as_bytes())?;
    out.write_all(&(list.len() as u64).to_le_bytes())?;
    out.write_all(MARK)
}

impl Package {
    /// `None` for a program without anything attached.
    fn open(program: &mut File) -> io::Result<Option<Self>> {
        const TAIL: u64 = 16;
        let size = program.seek(SeekFrom::End(0))?;
        if size < TAIL {
            return Ok(None);
        }
        let tail = part(program, size - TAIL, TAIL)?;
        let (long, mark) = tail.split_at(8);
        if mark != MARK {
            return Ok(None);
        }
        let damaged = || io::Error::other("the program is damaged: copy or download it again");
        let long = long.try_into().map(u64::from_le_bytes);
        let long = long.ok().filter(|long| *long <= size - TAIL);
        let long = long.ok_or_else(damaged)?;
        let list = String::from_utf8(part(program, size - TAIL - long, long)?);
        let list = list.map_err(|_| damaged())?;
        let mut lines = list.lines();
        let option = lines.next().ok_or_else(damaged)?.to_owned();
        let file = |line: &str| {
            let mut parts = line.split('\t');
            let name = parts.next()?.to_owned();
            let [start, long] = [parts.next()?, parts.next()?].map(|part| part.parse().ok());
            Some((name, start?, long?))
        };
        let files: Option<_> = lines.map(file).collect();
        let files = files.ok_or_else(damaged)?;
        Ok(Some(Self { option, files }))
    }

    fn find(&self, name: &str) -> Option<&(String, u64, u64)> {
        self.files.iter().find(|(own, _, _)| own == name)
    }
}

fn part(file: &mut File, start: u64, long: u64) -> io::Result<Vec<u8>> {
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::with_capacity(long as usize);
    if file.take(long).read_to_end(&mut bytes)? as u64 != long {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_package_gives_back_what_was_put_in() {
        let folder =
            std::env::temp_dir().join(format!("understory-package-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = |name: &str| folder.join(name);
        std::fs::write(path("program"), b"a program of some length").unwrap();
        std::fs::write(path("one"), [1; 100]).unwrap();
        std::fs::write(path("two"), [2; 50]).unwrap();
        let files = ["one", "two"].map(|name| (name.to_owned(), path(name).display().to_string()));
        write(&path("program"), &path("packed"), "--benchmark", &files).unwrap();

        // The program itself is still first, and the same.
        let all = std::fs::read(path("packed")).unwrap();
        assert!(all.starts_with(b"a program of some length"));
        let mut packed = File::open(path("packed")).unwrap();
        let package = Package::open(&mut packed).unwrap().unwrap();
        assert_eq!(package.option, "--benchmark");
        let (_, start, long) = package.find("two").unwrap();
        assert_eq!(part(&mut packed, *start, *long).unwrap(), [2; 50]);
        assert!(package.find("three").is_none());

        let mut plain = File::open(path("program")).unwrap();
        assert_eq!(Package::open(&mut plain).unwrap(), None);
        // Nothing gets packed twice.
        assert!(write(&path("packed"), &path("again"), "--benchmark", &[]).is_err());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
