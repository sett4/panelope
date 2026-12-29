use anyhow::{Context, Result, anyhow, ensure};
use image::RgbaImage;
use pdfium_render::prelude::*;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{OnceLock, mpsc},
};

type Reply<T> = mpsc::Sender<Result<T>>;

enum Command {
    Open {
        path: PathBuf,
        reply: Reply<(u64, Vec<(u32, u32)>)>,
    },
    Render {
        id: u64,
        index: usize,
        edge: u32,
        reply: Reply<RgbaImage>,
    },
    Close(u64),
}

static WORKER: OnceLock<Result<mpsc::Sender<Command>, String>> = OnceLock::new();

#[derive(Debug)]
pub struct PdfBook {
    id: u64,
    worker: mpsc::Sender<Command>,
}

impl PdfBook {
    pub fn open(path: &Path) -> Result<(Self, Vec<(u32, u32)>)> {
        let worker = WORKER
            .get_or_init(start_worker)
            .as_ref()
            .map_err(|error| anyhow!("{error}"))?
            .clone();
        let (reply, response) = mpsc::channel();
        worker
            .send(Command::Open {
                path: path.to_owned(),
                reply,
            })
            .map_err(|_| anyhow!("PDF worker stopped"))?;
        let (id, dimensions) = response.recv().context("PDF worker stopped")??;
        Ok((Self { id, worker }, dimensions))
    }

    pub fn render(&self, index: usize, edge: u32) -> Result<RgbaImage> {
        let (reply, response) = mpsc::channel();
        self.worker
            .send(Command::Render {
                id: self.id,
                index,
                edge,
                reply,
            })
            .map_err(|_| anyhow!("PDF worker stopped"))?;
        response.recv().context("PDF worker stopped")?
    }
}

impl Drop for PdfBook {
    fn drop(&mut self) {
        let _ = self.worker.send(Command::Close(self.id));
    }
}

fn start_worker() -> Result<mpsc::Sender<Command>, String> {
    let (sender, receiver) = mpsc::channel();
    let (initialized, status) = mpsc::channel();
    std::thread::Builder::new()
        .name("pdfium".into())
        .spawn(move || {
            let pdfium = match bind_pdfium() {
                Ok(pdfium) => {
                    let _ = initialized.send(Ok(()));
                    pdfium
                }
                Err(error) => {
                    let _ = initialized.send(Err(format!("{error:#}")));
                    return;
                }
            };

            // All PDFium objects and calls remain on this thread, including
            // initialization. The crate feature is required by v0.9.8 for initialization.
            let mut documents = HashMap::new();
            let mut next_id = 0;
            while let Ok(command) = receiver.recv() {
                match command {
                    Command::Open { path, reply } => {
                        let result = pdfium
                            .load_pdf_from_file(&path, None)
                            .map_err(|error| match error {
                                PdfiumError::PdfiumLibraryInternalError(
                                    PdfiumInternalError::PasswordError,
                                ) => {
                                    anyhow!("Password-protected PDFs are not supported ")
                                }
                                _ => anyhow!(error)
                                    .context(format!("Cannot open PDF {}", path.display())),
                            })
                            .and_then(|document| {
                                let count = document.pages().len() as usize;
                                ensure!(count > 0, "PDF contains no pages");
                                next_id += 1;
                                let dimensions = document
                                    .pages()
                                    .iter()
                                    .map(|page| {
                                        (
                                            page.width().value.max(1.0) as u32,
                                            page.height().value.max(1.0) as u32,
                                        )
                                    })
                                    .collect();
                                documents.insert(next_id, document);
                                Ok((next_id, dimensions))
                            });
                        if let Err(mpsc::SendError(Ok((id, _)))) = reply.send(result) {
                            documents.remove(&id);
                        }
                    }
                    Command::Render {
                        id,
                        index,
                        edge,
                        reply,
                    } => {
                        let result = documents
                            .get(&id)
                            .context("PDF is already closed")
                            .and_then(|document| render_page(document, index, edge));
                        let _ = reply.send(result);
                    }
                    Command::Close(id) => {
                        documents.remove(&id);
                    }
                }
            }
        })
        .map_err(|error| error.to_string())?;
    status.recv().map_err(|error| error.to_string())??;
    Ok(sender)
}

fn bind_pdfium() -> Result<Pdfium> {
    if let Some(path) = std::env::var_os("PDFIUM_LIB_PATH") {
        return Ok(Pdfium::new(
            Pdfium::bind_to_library(PathBuf::from(path)).context("Cannot load PDFIUM_LIB_PATH")?,
        ));
    }
    if let Ok(executable) = std::env::current_exe() {
        if let Some(directory) = executable.parent() {
            let library = directory.join(Pdfium::pdfium_platform_library_name());
            if library.is_file() {
                return Ok(Pdfium::new(
                    Pdfium::bind_to_library(&library)
                        .with_context(|| format!("Cannot load {}", library.display()))?,
                ));
            }
        }
    }
    #[cfg(windows)]
    anyhow::bail!(
        "PDFium 8179 is missing. Place pdfium.dll next to panelope.exe or set PDFIUM_LIB_PATH."
    );
    #[cfg(not(windows))]
    bind_system_pdfium()
}

#[cfg(not(windows))]
fn bind_system_pdfium() -> Result<Pdfium> {
    let bundled = Path::new(env!("CARGO_MANIFEST_DIR")).join("vendor/pdfium/lib/libpdfium.so");
    if bundled.is_file() {
        return Ok(Pdfium::new(
            Pdfium::bind_to_library(&bundled)
                .with_context(|| format!("Cannot load {}", bundled.display()))?,
        ));
    }
    Ok(Pdfium::new(Pdfium::bind_to_system_library().context(
        "PDFium 8179 is missing. Run scripts/setup-pdfium.sh or set PDFIUM_LIB_PATH.",
    )?))
}

fn render_page(document: &PdfDocument<'_>, index: usize, edge: u32) -> Result<RgbaImage> {
    ensure!(
        (1..=crate::book::MAX_TEXTURE_EDGE).contains(&edge),
        "Invalid PDF render size"
    );
    let page = document.pages().get(index.try_into()?)?;
    let (width, height) = (page.width().value, page.height().value);
    ensure!(
        width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0,
        "Invalid PDF page dimensions"
    );
    let edge = edge as i32;
    let config = PdfRenderConfig::new()
        .set_clear_color(PdfColor::WHITE)
        .render_annotations(true)
        .set_maximum_width(edge)
        .set_maximum_height(edge);
    let config = if width >= height {
        config.set_target_width(edge)
    } else {
        config.set_target_height(edge)
    };
    Ok(page.render_with_config(&config)?.as_image()?.into_rgba8())
}

#[test]
#[ignore = "requires PDFium 8179"]
fn render_pdf_from_unicode_path() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("赤いページ.pdf");
    std::fs::write(&path, include_bytes!("../tests/fixtures/red.pdf"))?;
    let (book, dimensions) = PdfBook::open(&path)?;
    assert_eq!(dimensions, [(100, 200)]);
    let page = book.render(0, 64)?;
    assert_eq!(page.dimensions(), (32, 64));
    assert_eq!(page.get_pixel(16, 32).0, [255, 0, 0, 255]);
    Ok(())
}
