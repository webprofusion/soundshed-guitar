//! A picture for a pack or a profile: at most 512 pixels wide when uploaded, as the WebView's
//! `resizeImageToMaxWidth` in toneSharingPanel/images.ts.

use crate::i18n::tr;
use rune::ImageCache;
use std::io::Write;

const MAX_WIDTH: u32 = 512;

/// A picture chosen for upload, already at the size it is uploaded in.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub file_name: String,
    pub mime: String,
    pub bytes: Vec<u8>,
}

impl Picture {
    /// Reads a chosen file. One that is small enough goes up as it is; a larger one as a PNG.
    pub fn read(cache: &ImageCache, file_name: &str, mime: &str, bytes: Vec<u8>) -> Result<Self, String> {
        let failed = || tr("toneSharing.failedToLoadImage").to_string();
        let image = cache.load(bytes.clone());
        let [width, height] = image.wait().map_err(|_| failed())?;
        let keep = width <= MAX_WIDTH && matches!(mime, "image/png" | "image/jpeg" | "image/webp");

        if keep {
            return Ok(Self {
                file_name: file_name.to_string(),
                mime: mime.to_string(),
                bytes,
            });
        }

        let (w, h, rgba) = image.pixels().to_rgba().ok_or_else(failed)?;
        let to_w = w.min(MAX_WIDTH);
        let to_h = ((u64::from(to_w) * u64::from(height) + u64::from(width) / 2) / u64::from(width)).max(1) as u32;
        Ok(Self {
            file_name: file_name.to_string(),
            mime: "image/png".to_string(),
            bytes: encode_png(to_w, to_h, &shrink(&rgba, [w, h], [to_w, to_h])).ok_or_else(failed)?,
        })
    }

    pub fn upload(&self) -> (String, Vec<u8>) {
        (self.mime.clone(), self.bytes.clone())
    }

    /// Names it in the image cache.
    pub fn cache_key(&self) -> String {
        let mut crc = flate2::Crc::new();
        crc.update(&self.bytes);
        format!("picture:{}:{}", self.bytes.len(), crc.sum())
    }

    /// For `Assets::image_data_url`.
    pub fn data_url(&self) -> String {
        format!(
            "data:{};base64,{}",
            self.mime,
            crate::protocol_ext::encode_base64(&self.bytes)
        )
    }
}

/// Each new pixel is the mean of those it covers, weighted by their alpha.
fn shrink(rgba: &[u8], [w, h]: [u32; 2], [to_w, to_h]: [u32; 2]) -> Vec<u8> {
    let span = |at: u32, from: u32, to: u32| {
        let start = (u64::from(at) * u64::from(from) / u64::from(to)) as u32;
        let end = ((u64::from(at) + 1) * u64::from(from) / u64::from(to)) as u32;
        start..end.max(start + 1).min(from)
    };
    let mut out = Vec::with_capacity((to_w * to_h * 4) as usize);

    for y in 0..to_h {
        for x in 0..to_w {
            let (mut sum, mut alpha, mut count) = ([0u64; 3], 0u64, 0u64);

            for sy in span(y, h, to_h) {
                for sx in span(x, w, to_w) {
                    let i = (sy as usize * w as usize + sx as usize) * 4;
                    let a = u64::from(rgba[i + 3]);
                    (0..3).for_each(|c| sum[c] += u64::from(rgba[i + c]) * a);
                    alpha += a;
                    count += 1;
                }
            }

            out.extend(sum.map(|c| (c / alpha.max(1)) as u8));
            out.push((alpha / count.max(1)) as u8);
        }
    }

    out
}

fn encode_png(w: u32, h: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    let row = w as usize * 4;
    let mut packed = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());

    // Each row starts with its filter: 1, the difference from the pixel to the left.
    for line in rgba.chunks_exact(row) {
        let mut filtered = Vec::with_capacity(row + 1);
        filtered.push(1);
        filtered.extend((0..row).map(|i| line[i].wrapping_sub(if i < 4 { 0 } else { line[i - 4] })));
        packed.write_all(&filtered).ok()?;
    }

    let packed = packed.finish().ok()?;
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |name: &[u8; 4], data: &[u8]| {
        let mut crc = flate2::Crc::new();
        crc.update(name);
        crc.update(data);
        out.extend((data.len() as u32).to_be_bytes());
        out.extend(name);
        out.extend(data);
        out.extend(crc.sum().to_be_bytes());
    };
    let mut header = [w.to_be_bytes(), h.to_be_bytes()].concat();
    header.extend([8, 6, 0, 0, 0]); // 8 bits, RGBA
    chunk(b"IHDR", &header);
    chunk(b"IDAT", &packed);
    chunk(b"IEND", &[]);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_pictures_are_uploaded_512_wide() {
        let cache = ImageCache::new(std::sync::Arc::new(|| {}));
        let rgba: Vec<u8> = (0..1024 * 300)
            .flat_map(|i| [(i % 1024 / 4) as u8, 40, 90, 255])
            .collect();
        let wide = encode_png(1024, 300, &rgba).unwrap();
        let small = Picture::read(&cache, "a.png", "image/png", wide).unwrap();
        assert_eq!(small.mime, "image/png");
        let read = cache.load(small.bytes.clone());
        assert_eq!(read.wait().unwrap(), [512, 150]);
        let (_, _, back) = read.pixels().to_rgba().unwrap();
        assert_eq!(&back[..4], &[0, 40, 90, 255]);

        // Small enough already: the same bytes.
        let again = Picture::read(&cache, "a.png", "image/png", small.bytes.clone()).unwrap();
        assert_eq!(again.bytes, small.bytes);
        assert!(Picture::read(&cache, "a.png", "image/png", vec![1, 2, 3]).is_err());
    }
}
