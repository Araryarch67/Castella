//! Turning decoder output into what the pipeline takes: YUV pictures into letterboxed RGBA
//! frames, and 16-bit PCM at the stream's rate into float samples at the device's.

/// One YUV plane: its bytes, row stride and pixel stride.
pub(crate) type Plane<'a> = (&'a [u8], usize, usize);

/// Scale the `w`x`h` picture at (`x0`, `y0`) in 4:2:0 `planes` (Y, U, V) into `out`, an
/// `ow`x`oh` RGBA frame, keeping the aspect ratio with black bars (nearest neighbour).
// shortcut: BT.709 limited range for every stream, the norm for HD anime; SD sources may
// look slightly off in colour. Read the colour matrix from the format if that shows.
#[allow(clippy::too_many_arguments)]
pub(crate) fn yuv_to_rgba(planes: [Plane; 3], x0: usize, y0: usize, w: usize, h: usize, out: &mut [u8], ow: usize, oh: usize) {
    out.as_chunks_mut::<4>().0.fill([0, 0, 0, 255]);
    if w == 0 || h == 0 {
        return;
    }
    let scale = (ow as f32 / w as f32).min(oh as f32 / h as f32);
    let (dw, dh) = (((w as f32 * scale) as usize).clamp(1, ow), ((h as f32 * scale) as usize).clamp(1, oh));
    let (ox, oy) = ((ow - dw) / 2, (oh - dh) / 2);
    let sx: Vec<usize> = (0..dw).map(|x| x0 + x * w / dw).collect();
    let [(yp, ys, yx), (up, us, ux), (vp, vs, vx)] = planes;
    for y in 0..dh {
        let sy = y0 + y * h / dh;
        let row = &mut out[((oy + y) * ow + ox) * 4..][..dw * 4];
        for (px, &sx) in row.as_chunks_mut::<4>().0.iter_mut().zip(&sx) {
            let at = |p: &[u8], stride: usize, step: usize, x: usize, y: usize| p.get(y * stride + x * step).copied().unwrap_or(128) as i32;
            let c = 298 * (at(yp, ys, yx, sx, sy) - 16);
            let u = at(up, us, ux, sx / 2, sy / 2) - 128;
            let v = at(vp, vs, vx, sx / 2, sy / 2) - 128;
            let clamp = |n: i32| ((n + 128) >> 8).clamp(0, 255) as u8;
            px[..3].copy_from_slice(&[clamp(c + 459 * v), clamp(c - 55 * u - 136 * v), clamp(c + 541 * u)]);
        }
    }
}

/// Linear resampler from interleaved i16 at one rate and channel count to f32 at another, kept
/// continuous across buffers.
pub(crate) struct Resampler {
    from: u32,
    to: u32,
    ch_in: usize,
    ch_out: usize,
    /// Position of the next output frame, in input frames from the held one.
    pos: f64,
    /// Last input frame of the previous buffer (already in output channels).
    held: Option<Vec<f32>>,
}

impl Resampler {
    pub(crate) fn new(from: u32, ch_in: usize, to: u32, ch_out: usize) -> Self {
        Self { from, to, ch_in: ch_in.max(1), ch_out: ch_out.max(1), pos: 0.0, held: None }
    }

    #[cfg_attr(test, allow(dead_code))]
    pub(crate) fn matches(&self, from: u32, ch_in: usize) -> bool {
        (self.from, self.ch_in) == (from, ch_in)
    }

    pub(crate) fn process(&mut self, pcm: &[i16]) -> Vec<f32> {
        // Mono plays on every output channel; extra input channels (surround) are dropped.
        let frames = pcm.chunks_exact(self.ch_in).map(|f| (0..self.ch_out).map(|c| f[c.min(self.ch_in - 1)] as f32 / 32768.0).collect::<Vec<_>>());
        let all: Vec<Vec<f32>> = self.held.take().into_iter().chain(frames).collect();
        let step = self.from as f64 / self.to as f64;
        let mut out = Vec::with_capacity(((all.len() as f64 / step) as usize + 1) * self.ch_out);
        while self.pos + 1.0 < all.len() as f64 {
            let (i, t) = (self.pos as usize, (self.pos.fract()) as f32);
            out.extend(all[i].iter().zip(&all[i + 1]).map(|(a, b)| a + (b - a) * t));
            self.pos += step;
        }
        if let Some(last) = all.last() {
            self.pos -= (all.len() - 1) as f64;
            self.held = Some(last.clone());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letterboxes_and_converts_colours() {
        // 4x2 picture: white left half, black right half (limited range), neutral chroma.
        let y = [235, 235, 16, 16, 235, 235, 16, 16];
        let uv = [128, 128];
        let mut out = vec![9u8; 4 * 4 * 4];
        yuv_to_rgba([(&y, 4, 1), (&uv, 2, 1), (&uv, 2, 1)], 0, 0, 4, 2, &mut out, 4, 4);
        let px = |x: usize, y: usize| &out[(y * 4 + x) * 4..][..4];
        assert_eq!(px(0, 0), [0, 0, 0, 255], "bar above");
        assert_eq!(px(0, 1), [255, 255, 255, 255]);
        assert_eq!(px(3, 2), [0, 0, 0, 255]);
        assert_eq!(px(0, 3), [0, 0, 0, 255], "bar below");
    }

    #[test]
    fn resamples_across_buffers() {
        // Same rate: samples pass through, the last frame held for the next buffer.
        let mut r = Resampler::new(48000, 2, 48000, 2);
        assert_eq!(r.process(&[0, 16384, 32767, -32768]), vec![0.0, 0.5]);
        assert_eq!(r.process(&[0, 0]).len(), 2);
        // Mono at half the rate onto stereo: twice the frames, each on both channels, interpolated.
        let mut r = Resampler::new(24000, 1, 48000, 2);
        assert_eq!(r.process(&[0, 16384, 16384]), vec![0.0, 0.0, 0.25, 0.25, 0.5, 0.5, 0.5, 0.5]);
    }
}
