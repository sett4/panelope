use gpui::{RenderImage, Window};
use image::Frame;
use std::{collections::HashMap, sync::Arc};

pub const CACHE_LIMIT_BYTES: usize = 256 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct PageKey {
    pub index: usize,
    pub edge: Option<u32>,
    pub part: crate::frame::Part,
}

#[derive(Clone)]
pub struct LoadedPage {
    pub key: PageKey,
    pub width: u32,
    pub height: u32,
    pub original_height: u32,
    pub image: Arc<RenderImage>,
}

impl LoadedPage {
    pub fn decode(book: &crate::book::Book, key: PageKey) -> anyhow::Result<Self> {
        let mut pixels = book.read_page(key.index, key.edge)?;
        let (width, height) = pixels.dimensions();
        if key.part != crate::frame::Part::Whole && width > 1 {
            let middle = width / 2;
            let (x, crop_width) = match key.part {
                crate::frame::Part::Left => (0, middle),
                crate::frame::Part::Right => (middle, width - middle),
                crate::frame::Part::Whole => unreachable!(),
            };
            pixels = image::imageops::crop_imm(&pixels, x, 0, crop_width, height).to_image();
        }
        let (width, height) = pixels.dimensions();
        // RenderImage takes BGRA rather than the image crate's RGBA.
        for pixel in pixels.pixels_mut() {
            pixel.0.swap(0, 2);
        }
        Ok(Self {
            key,
            width,
            height,
            original_height: book.dimensions(key.index).map_or(height, |(_, h)| h),
            image: Arc::new(RenderImage::new([Frame::new(pixels)])),
        })
    }

    fn bytes(&self) -> usize {
        self.width as usize * self.height as usize * 4
    }
}

struct CacheEntry {
    page: LoadedPage,
    last_used: u64,
}

#[derive(Default)]
pub struct PageCache {
    entries: HashMap<PageKey, CacheEntry>,
    clock: u64,
    bytes: usize,
    evictions: u64,
}

impl PageCache {
    pub fn contains(&self, key: PageKey) -> bool {
        self.entries.contains_key(&key)
    }

    pub fn bytes(&self) -> usize {
        self.bytes
    }

    pub fn evictions(&self) -> u64 {
        self.evictions
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn get(&mut self, key: PageKey) -> Option<LoadedPage> {
        let entry = self.entries.get_mut(&key)?;
        self.clock += 1;
        entry.last_used = self.clock;
        Some(entry.page.clone())
    }

    pub fn insert(&mut self, page: LoadedPage, protected: &[PageKey], window: &mut Window) -> bool {
        if self.contains(page.key) {
            return true;
        }

        let bytes = page.bytes();
        let mut candidates: Vec<_> = self
            .entries
            .iter()
            .filter(|(index, _)| !protected.contains(index))
            .map(|(&index, entry)| (index, entry.last_used, entry.page.bytes()))
            .collect();
        candidates.sort_unstable_by_key(|(index, last_used, _)| (*last_used, *index));
        let reclaimable: usize = candidates.iter().map(|(_, _, size)| *size).sum();
        if self.bytes + bytes > CACHE_LIMIT_BYTES + reclaimable {
            tracing::debug!(
                event = "cache_rejected",
                cache = "page",
                cache_bytes = self.bytes,
                entries = self.entries.len(),
                attempted_bytes = bytes
            );
            return false;
        }
        for (index, _, _) in candidates {
            if self.bytes + bytes <= CACHE_LIMIT_BYTES {
                break;
            }
            let entry = self.entries.remove(&index).expect("cache candidate exists");
            self.bytes -= entry.page.bytes();
            self.evictions += 1;
            tracing::debug!(
                event = "cache_evicted",
                cache = "page",
                cache_bytes = self.bytes,
                entries = self.entries.len(),
                evictions = self.evictions
            );
            if window.drop_image(entry.page.image).is_err() {
                tracing::warn!(event = "texture_release_failed");
            }
        }

        self.clock += 1;
        self.bytes += bytes;
        self.entries.insert(
            page.key,
            CacheEntry {
                page,
                last_used: self.clock,
            },
        );
        tracing::debug!(
            event = "cache_inserted",
            cache = "page",
            cache_bytes = self.bytes,
            entries = self.entries.len(),
            evictions = self.evictions
        );
        true
    }

    pub fn clear(&mut self, window: &mut Window) {
        for (_, entry) in self.entries.drain() {
            if window.drop_image(entry.page.image).is_err() {
                tracing::warn!(event = "texture_release_failed");
            }
        }
        self.bytes = 0;
        self.clock = 0;
        self.evictions = 0;
        tracing::debug!(
            event = "cache_cleared",
            cache = "page",
            cache_bytes = 0_u64,
            entries = 0_u64,
            evictions = 0_u64
        );
    }
}
