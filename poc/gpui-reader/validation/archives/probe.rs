// Standalone proof of concept for the Ubuntu libarchive runtime ABI.
use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    fs,
    path::Path,
    ptr,
    time::Instant,
};

type Archive = c_void;
type Entry = c_void;

unsafe extern "C" {
    fn archive_version_string() -> *const c_char;
    fn archive_read_new() -> *mut Archive;
    fn archive_read_support_filter_all(a: *mut Archive) -> c_int;
    fn archive_read_support_format_7zip(a: *mut Archive) -> c_int;
    fn archive_read_support_format_rar(a: *mut Archive) -> c_int;
    fn archive_read_support_format_rar5(a: *mut Archive) -> c_int;
    fn archive_read_open_filename(a: *mut Archive, path: *const c_char, block: usize) -> c_int;
    fn archive_read_next_header(a: *mut Archive, entry: *mut *mut Entry) -> c_int;
    fn archive_entry_pathname(entry: *mut Entry) -> *const c_char;
    fn archive_entry_filetype(entry: *mut Entry) -> u32;
    fn archive_read_data(a: *mut Archive, buffer: *mut c_void, size: usize) -> isize;
    fn archive_error_string(a: *mut Archive) -> *const c_char;
    fn archive_read_free(a: *mut Archive) -> c_int;
}

struct Reader(*mut Archive);
type Result<T> = std::result::Result<T, String>;

impl Drop for Reader {
    fn drop(&mut self) {
        unsafe { archive_read_free(self.0) };
    }
}

impl Reader {
    fn open(path: &str) -> Result<Self> {
        let reader = Self(unsafe { archive_read_new() });
        if reader.0.is_null() {
            return Err("archive_read_new failed".into());
        }
        for configure in [
            archive_read_support_filter_all,
            archive_read_support_format_7zip,
            archive_read_support_format_rar,
            archive_read_support_format_rar5,
        ] {
            reader.check(unsafe { configure(reader.0) })?;
        }
        let path = CString::new(path).map_err(|err| err.to_string())?;
        reader.check(unsafe { archive_read_open_filename(reader.0, path.as_ptr(), 16_384) })?;
        Ok(reader)
    }

    fn error(&self) -> String {
        let msg = unsafe { archive_error_string(self.0) };
        if msg.is_null() {
            "archive error".into()
        } else {
            unsafe { CStr::from_ptr(msg) }
                .to_string_lossy()
                .into_owned()
        }
    }

    fn check(&self, status: c_int) -> Result<()> {
        if status == 0 {
            Ok(())
        } else {
            Err(self.error())
        }
    }

    // Return sequential metadata. Never extract archive paths to the filesystem.
    fn next(&mut self) -> Result<Option<(String, bool)>> {
        let mut entry = ptr::null_mut();
        let code = unsafe { archive_read_next_header(self.0, &mut entry) };
        if code == 1 {
            return Ok(None);
        }
        self.check(code)?;
        let path = unsafe { archive_entry_pathname(entry) };
        if path.is_null() {
            return Err("archive entry has no path".into());
        }
        let name = unsafe { CStr::from_ptr(path) }
            .to_str()
            .map_err(|err| err.to_string())?
            .to_owned();
        let regular = unsafe { archive_entry_filetype(entry) } == 0o100000;
        Ok(Some((name, regular)))
    }

    fn data(&mut self) -> Result<Vec<u8>> {
        const MAX_PAGE_BYTES: usize = 64 * 1024 * 1024;
        let mut data = Vec::new();
        let mut buf = [0u8; 65536];
        loop {
            let len = unsafe { archive_read_data(self.0, buf.as_mut_ptr().cast(), buf.len()) };
            if len < 0 {
                return Err(self.error());
            }
            if len == 0 {
                return Ok(data);
            }
            if data.len() + len as usize > MAX_PAGE_BYTES {
                return Err("entry exceeds page size limit".into());
            }
            data.extend_from_slice(&buf[..len as usize]);
        }
    }
}

fn images(path: &str) -> Result<Vec<String>> {
    let mut reader = Reader::open(path)?;
    let mut names = Vec::new();
    while let Some((name, regular)) = reader.next()? {
        if regular
            && Path::new(&name)
                .extension()
                .is_some_and(|e| matches!(e.to_str(), Some("png" | "jpg" | "jpeg" | "webp")))
        {
            names.push(name);
        }
    }
    if names.is_empty() {
        return Err("archive contains no readable images".into());
    }
    // Synthetic fixture pN.png; production uses the existing natural_cmp.
    names.sort_by_key(|name| {
        name.trim_start_matches('p')
            .trim_end_matches(".png")
            .parse::<u32>()
            .unwrap_or(0)
    });
    Ok(names)
}

fn page(path: &str, name: &str) -> Result<Vec<u8>> {
    let mut reader = Reader::open(path)?;
    while let Some((candidate, regular)) = reader.next()? {
        if regular && candidate == name {
            return reader.data();
        }
    }
    Err(format!("missing page: {name}"))
}

fn run() -> Result<()> {
    let args: Vec<_> = std::env::args().collect();
    let version = unsafe { CStr::from_ptr(archive_version_string()) }.to_string_lossy();
    println!("{version}");
    let root = &args[1];
    for name in ["stored.cbr", "solid.cb7", "nonsolid.cb7"] {
        let path = format!("{root}/{name}");
        let start = Instant::now();
        let names = images(&path)?;
        assert_eq!(
            names,
            (1..=200).map(|i| format!("p{i}.png")).collect::<Vec<_>>()
        );
        println!(
            "{name} list={} ms={:.1}",
            names.len(),
            start.elapsed().as_secs_f64() * 1000.
        );
        for index in [1, 200, 2, 100, 99, 200] {
            let filename = &names[index - 1];
            let start = Instant::now();
            let data = page(&path, filename)?;
            let elapsed = start.elapsed().as_secs_f64() * 1000.;
            let expected =
                fs::read(format!("{root}/pages/{filename}")).map_err(|e| e.to_string())?;
            assert_eq!(data, expected);
            println!(
                "  page={index} bytes={} ms={elapsed:.1} identical=true",
                data.len()
            );
        }
        assert!(page(&path, "missing.png").is_err());
    }
    assert!(images(&format!("{root}/broken.cbr")).is_err());
    println!("broken RAR and missing entry correctly rejected");
    for path in args.iter().skip(2) {
        let mut reader = Reader::open(path)?;
        let mut count = 0;
        let mut bytes = 0;
        while let Some((name, regular)) = reader.next()? {
            if regular {
                let data = reader.data()?;
                println!("upstream {path} entry={name} bytes={}", data.len());
                count += 1;
                bytes += data.len();
            }
        }
        assert!(count > 0);
        println!("upstream {path} read {count} entries, total {bytes} bytes");
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
