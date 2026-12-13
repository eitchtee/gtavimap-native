//! Asynchronous JPEG tile fetcher with disk cache and bounded in-memory LRU cache.

use crate::http::HttpClient;
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;

const TILE_HOST: &str = "map-tiles.b-cdn.net";
const SCREENSHOT_HOST: &str = "fbritoferreira.github.io";
/// Hard ceiling for decoded 256x256 BGRA tiles in RAM (320 tiles ~80 MB).
/// A maximized 4K view at a fractional zoom (tiles ~181 px on screen) needs
/// roughly 300 visible tiles; a smaller cap thrashes: visible tiles evict
/// each other and flip between sharp tiles and stretched parent fallbacks
/// on every repaint. The live budget is sized from the current view (see
/// `tile_budget_for_visible`), so this ceiling is only reached when a
/// maximized view really holds that many tiles.
const MAX_MEM_TILES: usize = 320;
/// Floor for the live tile budget, so a mostly off-world or tiny view still
/// keeps a small working set warm. At full zoom-out the whole map is one
/// tile; sixteen tiles (about 4 MB) still covers the parent chain a zoom
/// back in would walk through.
const MIN_MEM_TILES: usize = 16;
/// Pending tile requests; must exceed the largest visible tile count too,
/// or queued tiles get dropped and re-requested on every repaint.
const TILE_QUEUE_MAX: usize = 512;
const MAX_MEM_SHOTS: usize = 32;
/// Decoded screenshots share a 4 MB byte budget; sizes vary with each
/// image, so a count-only cap could hold far more than intended. Evicted
/// shots re-decode from the disk WebP cache on the next hover.
const MAX_SHOT_BYTES: usize = 4 * 1024 * 1024;
const WORKER_THREADS: usize = 4;
const SHOT_WORKERS: usize = 4;
/// Tooltip previews render <= 360px wide; downscaling on decode plus the
/// byte budget above keeps screenshot RAM bounded.
const MAX_SHOT_PREVIEW_W: u32 = 360;

/// Tile budget for a view showing `visible` tiles: the visible set, plus
/// room for the parent tiles used as fallbacks while children load
/// (about a quarter of the child count) and a small pan margin (at least
/// eight tiles, so a one-tile view still has somewhere to pan into).
fn tile_budget_for_visible(visible: usize) -> usize {
    (visible + (visible / 4).max(8)).clamp(MIN_MEM_TILES, MAX_MEM_TILES)
}

/// Evict least recently used tiles until the cache fits `budget`.
fn trim_tiles(cache: &mut HashMap<TileKey, (u64, Arc<DecodedTile>)>, budget: usize) {
    while cache.len() > budget {
        let Some((&oldest_key, _)) = cache.iter().min_by_key(|(_, (c, _))| *c) else {
            break;
        };
        cache.remove(&oldest_key);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TileKey {
    pub night: bool,
    pub z: u32,
    pub x: i32,
    pub y: i32,
}

pub struct DecodedTile {
    pub width: u32,
    pub height: u32,
    /// Top-down 32-bit 0x00RRGGBB pixels (matches Win32 BI_RGB BGRA memory layout on little-endian).
    pub pixels: Vec<u32>,
}

struct SharedState {
    cache: HashMap<TileKey, (u64, Arc<DecodedTile>)>,
    lru_clock: u64,
    /// Live cap from the current view, at most `MAX_MEM_TILES`.
    tile_budget: usize,
    in_flight: HashSet<TileKey>,
    failed: HashSet<TileKey>,
    queue: VecDeque<TileKey>,
    shutdown: bool,
}

pub struct TileManager {
    state: Arc<(Mutex<SharedState>, Condvar)>,
}

impl TileManager {
    pub fn new(
        client: Arc<HttpClient>,
        cache_dir: PathBuf,
        hwnd: isize,
        wm_tile_ready: u32,
    ) -> Self {
        let state = Arc::new((
            Mutex::new(SharedState {
                cache: HashMap::new(),
                lru_clock: 0,
                tile_budget: MAX_MEM_TILES,
                in_flight: HashSet::new(),
                failed: HashSet::new(),
                queue: VecDeque::new(),
                shutdown: false,
            }),
            Condvar::new(),
        ));

        for _ in 0..WORKER_THREADS {
            let st = Arc::clone(&state);
            let cli = Arc::clone(&client);
            let dir = cache_dir.clone();
            std::thread::spawn(move || worker_loop(st, cli, dir, hwnd, wm_tile_ready));
        }

        Self { state }
    }

    /// Return a cached decoded tile if available, or enqueue an async fetch if not yet cached/failed.
    pub fn get_or_request(&self, key: TileKey) -> Option<Arc<DecodedTile>> {
        let (lock, cvar) = &*self.state;
        let mut st = lock.lock().unwrap();
        if let Some((stamp, tile)) = st.cache.get(&key).cloned() {
            let _ = stamp;
            st.lru_clock += 1;
            let clock = st.lru_clock;
            if let Some(entry) = st.cache.get_mut(&key) {
                entry.0 = clock;
            }
            return Some(tile);
        }
        if !st.in_flight.contains(&key) && !st.failed.contains(&key) {
            st.in_flight.insert(key);
            // Push to front so most recently visible tiles load first.
            st.queue.push_front(key);
            if st.queue.len() > TILE_QUEUE_MAX {
                if let Some(dropped) = st.queue.pop_back() {
                    st.in_flight.remove(&dropped);
                }
            }
            cvar.notify_one();
        }
        None
    }

    /// Peek cache without enqueueing a network request (used for parent fallback tiles).
    /// Counts as a use, so fallbacks that are on screen every repaint are not
    /// the first tiles evicted.
    pub fn get_cached(&self, key: TileKey) -> Option<Arc<DecodedTile>> {
        let (lock, _) = &*self.state;
        let mut st = lock.lock().unwrap();
        let tile = st.cache.get(&key).map(|(_, t)| Arc::clone(t))?;
        st.lru_clock += 1;
        let clock = st.lru_clock;
        if let Some(entry) = st.cache.get_mut(&key) {
            entry.0 = clock;
        }
        Some(tile)
    }

    /// Size the decoded tile cache to a view showing `visible_tiles` tiles
    /// and trim anything past the new budget right away, so shrinking the
    /// window or zooming out releases memory instead of holding the
    /// largest working set the app has ever needed.
    pub fn set_view_budget(&self, visible_tiles: usize) {
        let budget = tile_budget_for_visible(visible_tiles);
        let (lock, _) = &*self.state;
        let mut st = lock.lock().unwrap();
        st.tile_budget = budget;
        trim_tiles(&mut st.cache, budget);
    }

    pub fn shutdown(&self) {
        let (lock, cvar) = &*self.state;
        let mut st = lock.lock().unwrap();
        st.shutdown = true;
        cvar.notify_all();
    }
}

fn worker_loop(
    state: Arc<(Mutex<SharedState>, Condvar)>,
    client: Arc<HttpClient>,
    cache_dir: PathBuf,
    hwnd: isize,
    wm_tile_ready: u32,
) {
    let (lock, cvar) = &*state;
    loop {
        let key = {
            let mut st = lock.lock().unwrap();
            while st.queue.is_empty() && !st.shutdown {
                st = cvar.wait(st).unwrap();
            }
            if st.shutdown {
                return;
            }
            match st.queue.pop_front() {
                Some(k) => k,
                None => continue,
            }
        };

        let style = if key.night { "night" } else { "day" };
        let disk_path = cache_dir
            .join(style)
            .join(key.z.to_string())
            .join(format!("{}_{}.jpg", key.x, key.y));

        let bytes_res = if let Ok(b) = fs::read(&disk_path) {
            if !b.is_empty() {
                Ok(b)
            } else {
                Err("empty cached tile".into())
            }
        } else {
            let url_path = format!("/assets/gtavi/{style}/{}/{}_{}.jpg", key.z, key.x, key.y);
            let res = client.get_https(TILE_HOST, &url_path);
            if let Ok(ref b) = res {
                if let Some(parent) = disk_path.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let _ = fs::write(&disk_path, b);
            }
            res
        };

        let decoded = bytes_res.ok().and_then(|b| decode_jpeg_bgra(&b));

        {
            let mut st = lock.lock().unwrap();
            st.in_flight.remove(&key);
            if let Some(tile) = decoded {
                st.lru_clock += 1;
                let clock = st.lru_clock;
                st.cache.insert(key, (clock, Arc::new(tile)));
                let budget = st.tile_budget;
                trim_tiles(&mut st.cache, budget);
                drop(st);
                if hwnd != 0 {
                    unsafe {
                        PostMessageW(hwnd as HWND, wm_tile_ready, 0, 0);
                    }
                }
            } else {
                st.failed.insert(key);
            }
        }
    }
}

fn decode_jpeg_bgra(bytes: &[u8]) -> Option<DecodedTile> {
    let opts = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::BGRA);
    let mut decoder = JpegDecoder::new_with_options(bytes, opts);
    let raw = decoder.decode().ok()?;
    let info = decoder.info()?;
    let w = info.width as usize;
    let h = info.height as usize;
    if raw.len() < w * h * 4 {
        return None;
    }
    let mut pixels = Vec::with_capacity(w * h);
    for chunk in raw.chunks_exact(4).take(w * h) {
        let px = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], 0]);
        pixels.push(px);
    }
    Some(DecodedTile {
        width: w as u32,
        height: h as u32,
        pixels,
    })
}

// --- Async WebP marker screenshot cache (pure CPU, 0 MB VRAM) ---

struct ShotState {
    cache: HashMap<String, (u64, Arc<DecodedTile>)>,
    lru_clock: u64,
    /// Sum of decoded pixel bytes currently cached, for the byte budget.
    cache_bytes: usize,
    in_flight: HashSet<String>,
    failed: HashSet<String>,
    queue: VecDeque<String>,
    shutdown: bool,
}

fn shot_bytes(img: &DecodedTile) -> usize {
    img.pixels.len() * size_of::<u32>()
}

/// Evict least recently used screenshots until both the count and byte
/// budgets fit. The newest entry is always kept, even if it alone is over.
fn trim_shots(st: &mut ShotState) {
    while st.cache.len() > 1 && (st.cache_bytes > MAX_SHOT_BYTES || st.cache.len() > MAX_MEM_SHOTS) {
        let Some((oldest_key, _, oldest_bytes)) = st
            .cache
            .iter()
            .min_by_key(|(_, (c, _))| *c)
            .map(|(k, (_, img))| (k.clone(), (), shot_bytes(img)))
        else {
            break;
        };
        if st.cache.remove(&oldest_key).is_some() {
            st.cache_bytes = st.cache_bytes.saturating_sub(oldest_bytes);
        } else {
            break;
        }
    }
}

fn cache_shot(st: &mut ShotState, rel: String, img: Arc<DecodedTile>) {
    if let Some((_, old)) = st.cache.remove(&rel) {
        st.cache_bytes = st.cache_bytes.saturating_sub(shot_bytes(&old));
    }
    st.lru_clock += 1;
    let clk = st.lru_clock;
    st.cache_bytes += shot_bytes(&img);
    st.cache.insert(rel, (clk, img));
    trim_shots(st);
}

pub struct ScreenshotCache {
    state: Arc<(Mutex<ShotState>, Condvar)>,
}

impl ScreenshotCache {
    pub fn new(
        client: Arc<HttpClient>,
        cache_dir: PathBuf,
        hwnd: isize,
        wm_ready: u32,
    ) -> Self {
        let state = Arc::new((
            Mutex::new(ShotState {
                cache: HashMap::new(),
                lru_clock: 0,
                cache_bytes: 0,
                in_flight: HashSet::new(),
                failed: HashSet::new(),
                queue: VecDeque::new(),
                shutdown: false,
            }),
            Condvar::new(),
        ));
        for _ in 0..SHOT_WORKERS {
            let st = Arc::clone(&state);
            let cl = Arc::clone(&client);
            let cd = cache_dir.clone();
            std::thread::spawn(move || shot_worker(st, cl, cd, hwnd, wm_ready));
        }
        Self { state }
    }

    /// Returns cached decoded screenshot if ready, or enqueues high-priority front-of-queue fetch.
    pub fn get_or_request(&self, rel_path: &str) -> Option<Arc<DecodedTile>> {
        if rel_path.is_empty() {
            return None;
        }
        let (lock, cvar) = &*self.state;
        let mut st = lock.lock().unwrap();
        if let Some((_, img)) = st.cache.get(rel_path).cloned() {
            st.lru_clock += 1;
            let clk = st.lru_clock;
            if let Some(entry) = st.cache.get_mut(rel_path) {
                entry.0 = clk;
            }
            return Some(img);
        }
        if st.failed.contains(rel_path) {
            return None;
        }
        if st.in_flight.contains(rel_path) {
            // If already queued as a low-priority prefetch, bump it to the front.
            if let Some(pos) = st.queue.iter().position(|k| k == rel_path) {
                if pos > 0 {
                    if let Some(k) = st.queue.remove(pos) {
                        st.queue.push_front(k);
                    }
                }
            }
            return None;
        }
        let key = rel_path.to_string();
        st.in_flight.insert(key.clone());
        st.queue.push_front(key);
        if st.queue.len() > 16 {
            if let Some(dropped) = st.queue.pop_back() {
                st.in_flight.remove(&dropped);
            }
        }
        cvar.notify_one();
        None
    }

    /// Low-priority background prefetch for pins near the cursor (pushed to back of queue).
    pub fn prefetch(&self, rel_path: &str) {
        if rel_path.is_empty() {
            return;
        }
        let (lock, cvar) = &*self.state;
        let mut st = lock.lock().unwrap();
        if st.cache.contains_key(rel_path)
            || st.in_flight.contains(rel_path)
            || st.failed.contains(rel_path)
            || st.queue.len() >= 12
        {
            return;
        }
        let key = rel_path.to_string();
        st.in_flight.insert(key.clone());
        st.queue.push_back(key);
        cvar.notify_one();
    }

    pub fn is_failed(&self, rel_path: &str) -> bool {
        let (lock, _) = &*self.state;
        lock.lock().unwrap().failed.contains(rel_path)
    }

    pub fn shutdown(&self) {
        let (lock, cvar) = &*self.state;
        let mut st = lock.lock().unwrap();
        st.shutdown = true;
        cvar.notify_all();
    }
}

fn shot_worker(
    state: Arc<(Mutex<ShotState>, Condvar)>,
    client: Arc<HttpClient>,
    cache_dir: PathBuf,
    hwnd: isize,
    wm_ready: u32,
) {
    let (lock, cvar) = &*state;
    loop {
        let rel = {
            let mut st = lock.lock().unwrap();
            while st.queue.is_empty() && !st.shutdown {
                st = cvar.wait(st).unwrap();
            }
            if st.shutdown {
                return;
            }
            match st.queue.pop_front() {
                Some(k) => k,
                None => continue,
            }
        };

        // Sanitize relative path into cache_dir so path traversal cannot escape cache.
        let safe_name = rel
            .rsplit('/')
            .next()
            .unwrap_or(&rel)
            .replace(['\\', ':', '*', '?', '"', '<', '>', '|'], "_");
        let disk_path = cache_dir.join(&safe_name);

        let bytes_res = if let Ok(b) = fs::read(&disk_path) {
            if !b.is_empty() {
                Ok(b)
            } else {
                Err("empty cached screenshot".into())
            }
        } else {
            let url_path = format!("/gta6/{}", rel.trim_start_matches('/'));
            let res = client.get_https(SCREENSHOT_HOST, &url_path);
            if let Ok(ref b) = res {
                let _ = fs::create_dir_all(&cache_dir);
                let _ = fs::write(&disk_path, b);
            }
            res
        };

        let decoded = bytes_res.ok().and_then(|b| decode_webp_bgra(&b));

        {
            let mut st = lock.lock().unwrap();
            st.in_flight.remove(&rel);
            if let Some(img) = decoded {
                cache_shot(&mut st, rel, Arc::new(img));
                drop(st);
                if hwnd != 0 {
                    unsafe {
                        PostMessageW(hwnd as HWND, wm_ready, 0, 0);
                    }
                }
            } else {
                st.failed.insert(rel);
            }
        }
    }
}

fn decode_webp_bgra(bytes: &[u8]) -> Option<DecodedTile> {
    let mut dec = image_webp::WebPDecoder::new(std::io::Cursor::new(bytes)).ok()?;
    let (w, h) = dec.dimensions();
    if w == 0 || h == 0 || w > 4096 || h > 4096 {
        return None;
    }
    let bpp = if dec.has_alpha() { 4usize } else { 3usize };
    let mut raw = vec![0u8; dec.output_buffer_size()?];
    dec.read_image(&mut raw).ok()?;
    let count = (w as usize) * (h as usize);
    if raw.len() < count * bpp {
        return None;
    }
    if w <= MAX_SHOT_PREVIEW_W {
        let mut pixels = Vec::with_capacity(count);
        for chunk in raw.chunks_exact(bpp).take(count) {
            let r = chunk[0] as u32;
            let g = chunk[1] as u32;
            let b = chunk[2] as u32;
            pixels.push((r << 16) | (g << 8) | b);
        }
        return Some(DecodedTile {
            width: w,
            height: h,
            pixels,
        });
    }
    // Downscale wide screenshots to MAX_SHOT_PREVIEW_W using nearest-neighbor sampling so RAM stays tiny.
    let dw = MAX_SHOT_PREVIEW_W;
    let dh = ((h as u64 * dw as u64) / w as u64).max(1) as u32;
    let mut pixels = Vec::with_capacity((dw as usize) * (dh as usize));
    for dy in 0..dh {
        let sy = ((dy as u64 * h as u64) / dh as u64) as usize;
        let row_off = sy * (w as usize);
        for dx in 0..dw {
            let sx = ((dx as u64 * w as u64) / dw as u64) as usize;
            let idx = (row_off + sx) * bpp;
            let r = raw[idx] as u32;
            let g = raw[idx + 1] as u32;
            let b = raw[idx + 2] as u32;
            pixels.push((r << 16) | (g << 8) | b);
        }
    }
    Some(DecodedTile {
        width: dw,
        height: dh,
        pixels,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coords::{Camera, BASE_ZOOM as CZOOM};

    /// Tiles draw_tiles would touch for a viewport: same span math as render.rs.
    fn visible_tiles(w: f64, h: f64, cam: &Camera) -> usize {
        let tz = (cam.zoom.round() as u32).clamp(CZOOM, 17);
        let ts = (1_i32 << (tz - CZOOM)) as f64;
        let (u0, v0) = cam.viewport_to_uv(0.0, 0.0, w, h);
        let (u1, v1) = cam.viewport_to_uv(w, h, w, h);
        let lx0 = ((u0 * ts).floor() as i32).max(0);
        let lx1 = ((u1 * ts).floor() as i32).min(ts as i32 - 1);
        let ly0 = ((v0 * ts).floor() as i32).max(0);
        let ly1 = ((v1 * ts).floor() as i32).min(ts as i32 - 1);
        if lx1 < lx0 || ly1 < ly0 {
            0
        } else {
            ((lx1 - lx0 + 1) * (ly1 - ly0 + 1)) as usize
        }
    }

    #[test]
    fn cache_and_queue_caps_cover_worst_case_visible_tiles() {
        // Regression: at 64 tiles / 64 queued, a maximized 4K view needed
        // 180-300 tiles, so tiles evicted and re-requested every repaint and
        // the map flickered between sharp tiles and parent fallbacks.
        let mut worst = 0usize;
        for zoom_tenths in 80..=170 {
            let zoom = zoom_tenths as f64 / 10.0;
            let cam = Camera { center_u: 0.529_68, center_v: 0.703_80, zoom };
            for &(w, h) in &[(3840.0, 2160.0), (3504.0, 2134.0), (2560.0, 1440.0)] {
                worst = worst.max(visible_tiles(w, h, &cam));
            }
        }
        assert!(
            worst <= MAX_MEM_TILES,
            "worst-case visible tiles {worst} exceeds cache cap {MAX_MEM_TILES}"
        );
        assert!(
            worst <= TILE_QUEUE_MAX,
            "worst-case visible tiles {worst} exceeds queue cap {TILE_QUEUE_MAX}"
        );
    }

    #[test]
    fn tile_budget_covers_visible_set_and_shrinks_for_small_views() {
        for visible in 0..=MAX_MEM_TILES {
            let budget = tile_budget_for_visible(visible);
            assert!(budget >= visible, "budget {budget} below visible {visible}");
            assert!(budget <= MAX_MEM_TILES);
        }
        // A small window showing roughly 30 tiles budgets far under the
        // ceiling instead of retaining the full 320-tile working set.
        assert!(tile_budget_for_visible(30) <= 48);
        // Full zoom-out shows one tile and sits on the floor.
        assert_eq!(tile_budget_for_visible(1), MIN_MEM_TILES);
        assert_eq!(tile_budget_for_visible(300), MAX_MEM_TILES);
    }

    #[test]
    fn trim_tiles_evicts_least_recently_used_first() {
        let key = |i: i32| TileKey { night: false, z: 8, x: i, y: 0 };
        let tile = || Arc::new(DecodedTile { width: 1, height: 1, pixels: vec![0] });
        let mut cache: HashMap<TileKey, (u64, Arc<DecodedTile>)> =
            (0..10).map(|i| (key(i), (i as u64, tile()))).collect();
        trim_tiles(&mut cache, 4);
        assert_eq!(cache.len(), 4);
        for i in 6..10 {
            assert!(cache.contains_key(&key(i)), "newest {i} kept");
        }
        assert!(!cache.contains_key(&key(0)));
    }

    #[test]
    fn shot_cache_trims_by_bytes_and_keeps_newest() {
        let mut st = ShotState {
            cache: HashMap::new(),
            lru_clock: 0,
            cache_bytes: 0,
            in_flight: HashSet::new(),
            failed: HashSet::new(),
            queue: VecDeque::new(),
            shutdown: false,
        };
        // Each fake shot decodes to about 1.2 MB, so only a few fit the budget.
        for i in 0..10 {
            let img = Arc::new(DecodedTile { width: 300, height: 1000, pixels: vec![0; 300_000] });
            cache_shot(&mut st, format!("shot{i}.webp"), img);
        }
        assert!(st.cache_bytes <= MAX_SHOT_BYTES, "bytes {}", st.cache_bytes);
        assert!(st.cache.len() < 10);
        assert!(st.cache.contains_key("shot9.webp"));
        assert!(!st.cache.contains_key("shot0.webp"));
        let summed: usize = st.cache.values().map(|(_, img)| shot_bytes(img)).sum();
        assert_eq!(summed, st.cache_bytes);
    }
}
