use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    os::unix::ffi::OsStrExt,
    path::Path,
    ptr,
};

type Archive = c_void;
type Entry = c_void;

#[link(name = "libarchive.so.13", kind = "dylib", modifiers = "+verbatim")]
unsafe extern "C" {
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

pub struct ArchiveReader(*mut Archive);
type Result<T> = std::result::Result<T, String>;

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
        let path = CString::new(path.as_os_str().as_bytes()).map_err(|err| err.to_string())?;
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
    pub fn next(&mut self) -> Result<Option<(String, bool)>> {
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
