use anyhow::{Context, Result, bail, ensure};
use image::{DynamicImage, ImageDecoder, ImageReader, Limits, RgbaImage, imageops::FilterType};
use std::{
    cmp::Ordering,
    fs::{self, File},
    io::{Cursor, Read},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering as AtomicOrdering},
};
use zip::ZipArchive;

const MAX_ENTRY_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_TEXTURE_EDGE: u32 = 4096;

#[derive(Debug)]
enum PageSource {
    File(PathBuf),
    ZipEntry(usize),
    ArchiveEntry(usize),
    PdfPage(usize),
}

#[derive(Debug)]
struct Page {
    name: String,
    source: PageSource,
    dimensions: Option<(u32, u32)>,
}

#[derive(Debug)]
pub struct Book {
    pub path: PathBuf,
    pages: Vec<Page>,
    pdf: Option<crate::pdf::PdfBook>,
}

impl Book {
    pub fn open(path: &Path, canceled: &AtomicBool) -> Result<(Self, usize)> {
        let check = || -> Result<()> {
            ensure!(
                !canceled.load(AtomicOrdering::Relaxed),
                "Book opening canceled"
            );
            Ok(())
        };
        check()?;
        let path = path.canonicalize().context("Cannot open path")?;
        if path.is_file()
            && path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"))
        {
            let (pdf, dimensions) = crate::pdf::PdfBook::open(&path)?;
            let pages = dimensions
                .into_iter()
                .enumerate()
                .map(|(index, dimensions)| Page {
                    name: format!("Page {}", index + 1),
                    source: PageSource::PdfPage(index),
                    dimensions: Some(dimensions),
                })
                .collect();
            return Ok((
                Self {
                    path,
                    pages,
                    pdf: Some(pdf),
                },
                0,
            ));
        }

        let (book_path, selected) = if path.is_file() && is_image(&path) {
            (
                path.parent().context("No parent folder")?.to_path_buf(),
                Some(path.clone()),
            )
        } else {
            (path.clone(), None)
        };

        let mut pages = if book_path.is_dir() {
            let mut pages = Vec::new();
            for entry in fs::read_dir(&book_path)? {
                check()?;
                let Ok(entry) = entry else { continue };
                if !entry.file_type().is_ok_and(|kind| kind.is_file()) || !is_image(&entry.path()) {
                    continue;
                }
                pages.push(Page {
                    name: entry.file_name().to_string_lossy().into_owned(),
                    dimensions: File::open(entry.path())
                        .ok()
                        .and_then(|file| image_dimensions(std::io::BufReader::new(file)).ok()),
                    source: PageSource::File(entry.path()),
                });
            }
            pages
        } else if is_zip(&book_path) {
            let mut archive = ZipArchive::new(File::open(&book_path)?)?;
            let mut pages = Vec::new();
            for index in 0..archive.len() {
                check()?;
                let mut entry = archive.by_index(index)?;
                if entry.is_file() && is_image(Path::new(entry.name())) {
                    let name = entry.name().to_owned();
                    let dimensions = read_dimensions(&mut entry).ok();
                    pages.push(Page {
                        name,
                        source: PageSource::ZipEntry(index),
                        dimensions,
                    });
                }
            }
            pages
        } else if is_archive(&book_path) {
            let mut archive =
                crate::archive::ArchiveReader::open(&book_path).map_err(anyhow::Error::msg)?;
            let mut pages = Vec::new();
            let mut index = 0;
            while let Some((name, regular)) = archive.next().map_err(anyhow::Error::msg)? {
                check()?;
                if regular && is_image(Path::new(&name)) {
                    let dimensions = archive
                        .data()
                        .ok()
                        .and_then(|bytes| image_dimensions(Cursor::new(bytes)).ok());
                    pages.push(Page {
                        name,
                        source: PageSource::ArchiveEntry(index),
                        dimensions,
                    });
                }
                index += 1;
            }
            pages
        } else {
            bail!("Choose an image, folder, ZIP, CBZ, RAR, CBR, 7z, CB7 or PDF file");
        };

        pages.sort_by(|a, b| natural_cmp(&a.name, &b.name));
        ensure!(!pages.is_empty(), "No supported images found");
        let start = pages.iter().position(|page| {
            matches!(&page.source, PageSource::File(file) if Some(file) == selected.as_ref())
        }).unwrap_or(0);

        Ok((
            Self {
                path: book_path,
                pages,
                pdf: None,
            },
            start,
        ))
    }

    pub fn input_format(&self) -> &'static str {
        match self.pages.first().map(|page| &page.source) {
            Some(PageSource::File(_)) => "folder",
            Some(PageSource::ZipEntry(_)) => "zip",
            Some(PageSource::ArchiveEntry(_)) => crate::diagnostics::input_format(&self.path),
            Some(PageSource::PdfPage(_)) => "pdf",
            None => "unknown",
        }
    }

    pub fn len(&self) -> usize {
        self.pages.len()
    }

    pub fn name(&self, index: usize) -> &str {
        &self.pages[index].name
    }

    pub fn landscape(&self, index: usize) -> bool {
        self.pages[index].dimensions.is_some_and(|(w, h)| w > h)
    }

    pub fn occurrence(&self, index: usize) -> usize {
        let name = self.name(index);
        self.pages[..index]
            .iter()
            .filter(|page| page.name == name)
            .count()
    }

    pub fn locate(&self, name: &str, occurrence: usize, fallback: usize) -> usize {
        self.pages
            .iter()
            .enumerate()
            .filter(|(_, page)| page.name == name)
            .nth(occurrence)
            .map(|(index, _)| index)
            .unwrap_or(fallback.min(self.len() - 1))
    }

    pub fn dimensions(&self, index: usize) -> Option<(u32, u32)> {
        self.pages[index].dimensions
    }

    pub fn read_page(&self, index: usize, edge: Option<u32>) -> Result<RgbaImage> {
        let page = self.pages.get(index).context("Invalid page")?;
        let mut bytes = Vec::new();
        match &page.source {
            PageSource::PdfPage(index) => {
                return self
                    .pdf
                    .as_ref()
                    .context("Missing PDF book")?
                    .render(*index, edge.context("Missing PDF render size")?);
            }
            PageSource::File(path) => {
                File::open(path)?
                    .take(MAX_ENTRY_BYTES + 1)
                    .read_to_end(&mut bytes)?;
            }
            PageSource::ArchiveEntry(entry_index) => {
                let mut archive =
                    crate::archive::ArchiveReader::open(&self.path).map_err(anyhow::Error::msg)?;
                for _ in 0..=*entry_index {
                    ensure!(
                        archive.next().map_err(anyhow::Error::msg)?.is_some(),
                        "Archive entry missing"
                    );
                }
                bytes = archive.data().map_err(anyhow::Error::msg)?;
            }
            PageSource::ZipEntry(entry_index) => {
                let mut archive = ZipArchive::new(File::open(&self.path)?)?;
                let entry = archive.by_index(*entry_index)?;
                ensure!(
                    entry.size() <= MAX_ENTRY_BYTES,
                    "Archive entry exceeds the size limit"
                );
                entry.take(MAX_ENTRY_BYTES + 1).read_to_end(&mut bytes)?;
            }
        }
        ensure!(
            bytes.len() as u64 <= MAX_ENTRY_BYTES,
            "Image exceeds the size limit"
        );

        let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
        let mut limits = Limits::default();
        limits.max_image_width = Some(20000);
        limits.max_image_height = Some(20000);
        limits.max_alloc = Some(256 * 1024 * 1024);
        reader.limits(limits);
        let mut decoder = reader.into_decoder()?;
        let orientation = decoder.orientation()?;
        let mut image = DynamicImage::from_decoder(decoder)?;
        image.apply_orientation(orientation);

        let edge = edge.unwrap_or(MAX_TEXTURE_EDGE).min(MAX_TEXTURE_EDGE);
        if image.width() > edge || image.height() > edge {
            image = image.resize(edge, edge, FilterType::Triangle);
        }
        Ok(image.into_rgba8())
    }
}

fn read_dimensions(mut entry: impl Read) -> Result<(u32, u32)> {
    const HEADER_BYTES: u64 = 256 * 1024;
    let mut bytes = Vec::new();
    entry.by_ref().take(HEADER_BYTES).read_to_end(&mut bytes)?;
    if let Ok(dimensions) = image_dimensions(Cursor::new(&bytes)) {
        return Ok(dimensions);
    }
    entry
        .take(MAX_ENTRY_BYTES + 1 - bytes.len() as u64)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= MAX_ENTRY_BYTES,
        "Image exceeds the size limit"
    );
    image_dimensions(Cursor::new(bytes))
}

fn image_dimensions(reader: impl std::io::BufRead + std::io::Seek) -> Result<(u32, u32)> {
    let mut decoder = ImageReader::new(reader)
        .with_guessed_format()?
        .into_decoder()?;
    let (width, height) = decoder.dimensions();
    use image::metadata::Orientation::*;
    Ok(match decoder.orientation()? {
        Rotate90 | Rotate270 | Rotate90FlipH | Rotate270FlipH => (height, width),
        _ => (width, height),
    })
}

pub(crate) fn is_image(path: &Path) -> bool {
    if path
        .file_name()
        .is_some_and(|name| name.as_encoded_bytes().starts_with(b"._"))
        || path
            .components()
            .any(|component| component.as_os_str() == "__MACOSX")
    {
        return false;
    }
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "webp"
            )
        })
}

pub fn is_archive(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        matches!(
            e.to_ascii_lowercase().as_str(),
            "rar" | "cbr" | "7z" | "cb7"
        )
    })
}

pub fn is_book_file(path: &Path) -> bool {
    is_zip(path)
        || is_archive(path)
        || path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
}

fn is_zip(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| matches!(ext.to_ascii_lowercase().as_str(), "zip" | "cbz"))
}

pub(crate) fn natural_cmp(a: &str, b: &str) -> Ordering {
    let lower_a = a.to_lowercase();
    let lower_b = b.to_lowercase();
    let mut left = lower_a.as_bytes();
    let mut right = lower_b.as_bytes();

    while let (Some(&l), Some(&r)) = (left.first(), right.first()) {
        if l.is_ascii_digit() && r.is_ascii_digit() {
            let l_end = left
                .iter()
                .position(|c| !c.is_ascii_digit())
                .unwrap_or(left.len());
            let r_end = right
                .iter()
                .position(|c| !c.is_ascii_digit())
                .unwrap_or(right.len());
            let l_num = &left[..l_end];
            let r_num = &right[..r_end];
            let l_trimmed = &l_num[l_num.iter().position(|&c| c != b'0').unwrap_or(l_num.len())..];
            let r_trimmed = &r_num[r_num.iter().position(|&c| c != b'0').unwrap_or(r_num.len())..];
            let ordering = l_trimmed
                .len()
                .cmp(&r_trimmed.len())
                .then_with(|| l_trimmed.cmp(r_trimmed))
                .then_with(|| l_num.len().cmp(&r_num.len()));
            if ordering != Ordering::Equal {
                return ordering;
            }
            left = &left[l_end..];
            right = &right[r_end..];
        } else {
            let ordering = l.cmp(&r);
            if ordering != Ordering::Equal {
                return ordering;
            }
            left = &left[1..];
            right = &right[1..];
        }
    }
    left.len().cmp(&right.len()).then_with(|| a.cmp(b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn folder_zip_and_selected_image_have_same_page_order_and_pixels() -> Result<()> {
        let temp = std::env::temp_dir().join(format!("panelope-book-test-{}", std::process::id()));
        let folder = temp.join("pages");
        fs::create_dir_all(&folder)?;
        let result = (|| -> Result<()> {
            let archive_path = temp.join("book.cbz");
            let mut archive = zip::ZipWriter::new(File::create(&archive_path)?);
            for (name, dimensions) in [
                ("p10.png", (20, 10)),
                ("p2.png", (10, 20)),
                ("p1.png", (10, 20)),
            ] {
                let pixels = RgbaImage::from_pixel(
                    dimensions.0,
                    dimensions.1,
                    image::Rgba([20, 40, 60, 255]),
                );
                let mut bytes = Cursor::new(Vec::new());
                DynamicImage::ImageRgba8(pixels).write_to(&mut bytes, image::ImageFormat::Png)?;
                fs::write(folder.join(name), bytes.get_ref())?;
                archive.start_file(name, zip::write::SimpleFileOptions::default())?;
                archive.write_all(bytes.get_ref())?;
            }
            fs::write(folder.join("._p1.png"), b"AppleDouble metadata")?;
            archive.start_file(
                "__MACOSX/._p1.png",
                zip::write::SimpleFileOptions::default(),
            )?;
            archive.write_all(b"AppleDouble metadata")?;
            archive.finish()?;
            let (directory, start) = Book::open(&folder.join("p2.png"), &AtomicBool::new(false))?;
            let (zip, _) = Book::open(&archive_path, &AtomicBool::new(false))?;
            assert_eq!(start, 1);
            assert_eq!(directory.len(), 3);
            assert_eq!(zip.len(), 3);
            for (index, name) in ["p1.png", "p2.png", "p10.png"].iter().enumerate() {
                assert_eq!(directory.name(index), *name);
                assert_eq!(zip.name(index), *name);
                assert_eq!(
                    directory.read_page(index, Some(32))?,
                    zip.read_page(index, Some(32))?
                );
            }
            assert!(zip.landscape(2));
            assert!(!zip.landscape(0));
            assert_eq!(zip.locate("p10.png", 0, 0), 2);
            Ok(())
        })();
        fs::remove_dir_all(temp)?;
        result
    }
}
