use std::{
    ffi::{CStr, c_char, c_int, c_void},
    path::Path,
    ptr,
};

type Archive = c_void;
type Entry = c_void;

// libarchive 3.x returns unsigned short on Windows and mode_t on Linux.
#[cfg(windows)]
type FileType = u16;
#[cfg(unix)]
type FileType = u32;

#[cfg_attr(windows, link(name = "archive", kind = "raw-dylib"))]
#[cfg_attr(
    unix,
    link(name = "libarchive.so.13", kind = "dylib", modifiers = "+verbatim")
)]
unsafe extern "C" {
    fn archive_read_new() -> *mut Archive;
    fn archive_read_support_filter_all(a: *mut Archive) -> c_int;
    fn archive_read_support_format_7zip(a: *mut Archive) -> c_int;
    fn archive_read_support_format_rar(a: *mut Archive) -> c_int;
    fn archive_read_support_format_rar5(a: *mut Archive) -> c_int;
    #[cfg(windows)]
    fn archive_read_open_filename_w(a: *mut Archive, path: *const u16, block: usize) -> c_int;
    #[cfg(unix)]
    fn archive_read_open_filename(a: *mut Archive, path: *const c_char, block: usize) -> c_int;
    fn archive_read_next_header(a: *mut Archive, entry: *mut *mut Entry) -> c_int;
    #[cfg_attr(windows, link_name = "archive_entry_pathname_utf8")]
    fn archive_entry_pathname(entry: *mut Entry) -> *const c_char;
    fn archive_entry_filetype(entry: *mut Entry) -> FileType;
    fn archive_read_data(a: *mut Archive, buffer: *mut c_void, size: usize) -> isize;
    fn archive_error_string(a: *mut Archive) -> *const c_char;
    fn archive_read_free(a: *mut Archive) -> c_int;
}

pub struct ArchiveReader(*mut Archive);
type Result<T> = std::result::Result<T, String>;

// libarchive converts 7z names from UTF-16LE to the calling thread's codeset.
// Keep the override scoped to header decoding, including all error paths.
#[cfg(target_os = "linux")]
struct ThreadLocale {
    previous: libc::locale_t,
    current: libc::locale_t,
}

#[cfg(target_os = "linux")]
impl ThreadLocale {
    fn enter(name: &CStr) -> Result<Self> {
        unsafe {
            let current = libc::newlocale(libc::LC_CTYPE_MASK, name.as_ptr(), ptr::null_mut());
            if current.is_null() {
                return Err(format!(
                    "Cannot create locale {name:?}: {}",
                    std::io::Error::last_os_error()
                ));
            }
            let previous = libc::uselocale(current);
            if previous.is_null() {
                let error = std::io::Error::last_os_error();
                libc::freelocale(current);
                return Err(error.to_string());
            }
            Ok(Self { previous, current })
        }
    }
}

#[cfg(target_os = "linux")]
impl Drop for ThreadLocale {
    fn drop(&mut self) {
        // Restore the borrowed locale before freeing the one we own.
        unsafe {
            libc::uselocale(self.previous);
            libc::freelocale(self.current);
        }
    }
}

impl Drop for ArchiveReader {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { archive_read_free(self.0) };
        }
    }
}

impl ArchiveReader {
    pub fn open(path: &Path) -> Result<Self> {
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
        #[cfg(unix)]
        {
            use std::{ffi::CString, os::unix::ffi::OsStrExt};
            let path = CString::new(path.as_os_str().as_bytes()).map_err(|err| err.to_string())?;
            reader.check(unsafe { archive_read_open_filename(reader.0, path.as_ptr(), 16_384) })?;
        }
        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStrExt;
            let mut path: Vec<u16> = path.as_os_str().encode_wide().collect();
            if path.contains(&0) {
                return Err("archive path contains NUL".into());
            }
            path.push(0);
            reader
                .check(unsafe { archive_read_open_filename_w(reader.0, path.as_ptr(), 16_384) })?;
        }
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
    pub fn next(&mut self) -> Result<Option<(String, bool)>> {
        #[cfg(target_os = "linux")]
        let _locale = ThreadLocale::enter(c"C.UTF-8")?;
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

    pub fn data(&mut self) -> Result<Vec<u8>> {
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

#[cfg(test)]
mod tests {
    use crate::book::Book;
    use std::{fs, sync::atomic::AtomicBool};

    fn check_page(filename: &str, data: &[u8], entry: &str) -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let parent = dir.path().join("日本語 フォルダー");
        fs::create_dir(&parent)?;
        let path = parent.join(filename);
        fs::write(&path, data)?;
        let (book, _) = Book::open(&path, &AtomicBool::new(false))?;
        assert_eq!(book.len(), 1);
        assert_eq!(book.name(0), entry);
        let page = book.read_page(0, None)?;
        assert_eq!(page.dimensions(), (10, 16));
        assert_eq!(page.get_pixel(3, 8).0, [24, 64, 127, 255]);
        Ok(())
    }

    #[test]
    fn read_rar_and_rar5_from_unicode_paths() -> anyhow::Result<()> {
        check_page(
            "漫画.cbr",
            include_bytes!("../tests/fixtures/stored.rar"),
            "page.png",
        )?;
        check_page(
            "漫画.rar",
            include_bytes!("../tests/fixtures/stored5.rar"),
            "page.png",
        )
    }

    #[test]
    fn read_unicode_archive_and_entry() -> anyhow::Result<()> {
        check_page(
            "漫画.cb7",
            include_bytes!("../tests/fixtures/unicode.7z"),
            "一頁.png",
        )
    }

    #[test]
    fn read_cjk_entries_in_page_order() -> anyhow::Result<()> {
        #[cfg(target_os = "linux")]
        let original = super::ThreadLocale::enter(c"C").map_err(anyhow::Error::msg)?;
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("漫画 漫畫 まんが 만화.cb7");
        fs::write(&path, include_bytes!("../tests/fixtures/cjk.7z"))?;
        let (book, _) = Book::open(&path, &AtomicBool::new(false))?;
        let names = [
            "01-简体中文漫画.png",
            "02-繁體中文漫畫.png",
            "03-日本語のページ.png",
            "04-한국어 만화.png",
        ];
        assert_eq!(book.len(), names.len());
        for (index, name) in names.iter().enumerate() {
            assert_eq!(book.name(index), *name);
            let page = book.read_page(index, None)?;
            assert_eq!(page.dimensions(), (10, 16));
            assert_eq!(page.get_pixel(3, 8).0, [24, 64, 127, 255]);
        }
        #[cfg(target_os = "linux")]
        assert_eq!(
            unsafe { libc::uselocale(std::ptr::null_mut()) },
            original.current
        );
        Ok(())
    }
}
