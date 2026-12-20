use anyhow::{Context, Result, bail, ensure};
use image::{DynamicImage, ImageDecoder, ImageReader, Limits, RgbaImage, imageops::FilterType};
use std::{
    cmp::Ordering,
    fs::{self, File},
    io::{Cursor, Read},
    path::{Path, PathBuf},
};
use zip::ZipArchive;

const MAX_ENTRY_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_TEXTURE_EDGE: u32 = 4096;

#[derive(Debug)]
enum PageSource {
    File(PathBuf),
    ZipEntry(usize),
    PdfPage(usize),
}

#[derive(Debug)]
struct Page {
    name: String,
    source: PageSource,
}

#[derive(Debug)]
pub struct Book {
    pub path: PathBuf,
    pages: Vec<Page>,
    pdf: Option<crate::pdf::PdfBook>,
}

impl Book {
    pub fn open(path: &Path) -> Result<(Self, usize)> {
        let path = path.canonicalize().context("Cannot open path")?;
        if path.is_file()
            && path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"))
        {
            let (pdf, count) = crate::pdf::PdfBook::open(&path)?;
            let pages = (0..count)
                .map(|index| Page {
                    name: format!("Page {}", index + 1),
                    source: PageSource::PdfPage(index),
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
            fs::read_dir(&book_path)?
                .filter_map(|entry| entry.ok())
                .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
                .filter(|entry| is_image(&entry.path()))
                .map(|entry| Page {
                    name: entry.file_name().to_string_lossy().into_owned(),
                    source: PageSource::File(entry.path()),
                })
                .collect::<Vec<_>>()
        } else if is_zip(&book_path) {
            let mut archive = ZipArchive::new(File::open(&book_path)?)?;
            let mut pages = Vec::new();
            for index in 0..archive.len() {
                let entry = archive.by_index(index)?;
                if entry.is_file() && is_image(Path::new(entry.name())) {
                    pages.push(Page {
                        name: entry.name().to_owned(),
                        source: PageSource::ZipEntry(index),
                    });
                }
            }
            pages
        } else {
            bail!("Choose an image, folder, ZIP, CBZ or PDF file");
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

    pub fn len(&self) -> usize {
        self.pages.len()
    }

    pub fn name(&self, index: usize) -> &str {
        &self.pages[index].name
    }

    pub fn is_pdf(&self) -> bool {
        self.pdf.is_some()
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
            PageSource::ZipEntry(entry_index) => {
                let mut archive = ZipArchive::new(File::open(&self.path)?)?;
                let entry = archive.by_index(*entry_index)?;
                ensure!(
                    entry.size() <= MAX_ENTRY_BYTES,
                    "Archive entry exceeds the PoC limit"
                );
                entry.take(MAX_ENTRY_BYTES + 1).read_to_end(&mut bytes)?;
            }
        }
        ensure!(
            bytes.len() as u64 <= MAX_ENTRY_BYTES,
            "Image exceeds the PoC limit"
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

pub(crate) fn is_image(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "webp"
            )
        })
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
