use std::path::{Path, PathBuf};

pub fn adjacent(path: &Path, forward: bool) -> anyhow::Result<Option<PathBuf>> {
    let Some(parent) = path.parent() else {
        return Ok(None);
    };
    let mut books = Vec::new();
    for entry in std::fs::read_dir(parent)? {
        let entry = entry?;
        let candidate = entry.path();
        let kind = entry.file_type()?;
        let is_book = (kind.is_file() && crate::book::is_book_file(&candidate))
            || (kind.is_dir()
                && std::fs::read_dir(&candidate).is_ok_and(|mut entries| {
                    entries.any(|entry| {
                        entry.is_ok_and(|entry| {
                            entry.file_type().is_ok_and(|kind| kind.is_file())
                                && crate::book::is_image(&entry.path())
                        })
                    })
                }));
        if is_book {
            books.push(candidate);
        }
    }
    books.sort_by(|a, b| {
        crate::book::natural_cmp(&a.to_string_lossy(), &b.to_string_lossy()).then_with(|| a.cmp(b))
    });
    let Some(index) = books.iter().position(|candidate| candidate == path) else {
        return Ok(None);
    };
    let index = if forward {
        index.checked_add(1)
    } else {
        index.checked_sub(1)
    };
    Ok(index.and_then(|i| books.get(i)).cloned())
}
