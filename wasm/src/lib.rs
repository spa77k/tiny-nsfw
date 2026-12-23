//! 画像判定の専用実行部品。畳み込み・1 画素ごとの行列積・足し合わせ・平均だけの小さなモデルを動かす。
#![no_std]
use core::arch::wasm32::*;
#[panic_handler]
fn p(_: &core::panic::PanicInfo) -> ! {
    unreachable()
}
const PAGE: usize = 65536;
static mut TOP: usize = 0;
#[inline(always)]
unsafe fn grow(n: usize) -> usize {
    unsafe {
        // バイト数を 16 の倍数で確保
        if TOP == 0 {
            TOP = memory_size(0) * PAGE
        }
        let a = TOP;
        TOP = (a + n + 15) & !15;
        let have = memory_size(0) * PAGE;
        if TOP > have {
            if memory_grow(0, (TOP - have + PAGE - 1) / PAGE) == usize::MAX {
                unreachable()
            }
        }
        a
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn alloc(n: usize) -> usize {
    unsafe { grow(n) }
}
/// k: 0=通常の畳み込み 1=チャンネルごとの畳み込み 2=1 画素ごとの行列積。z: 窓の幅。
struct Lay {
    k: u8,
    z: u8,
    st: u8,
    act: u8,
    fl: u8,
    out: usize,
    inp: usize,
    w: *mut f32,
    b: *const f32,
}
const MAX: usize = 128;
static mut LAY: [Lay; MAX] = [const {
    Lay {
        k: 0,
        z: 0,
        st: 0,
        act: 0,
        fl: 0,
        out: 0,
        inp: 0,
        w: core::ptr::null_mut(),
        b: core::ptr::null(),
    }
}; MAX];
static mut N: usize = 0;
static mut SIZE: usize = 0;
static mut T: *mut f32 = core::ptr::null_mut();
static mut A: *mut f32 = core::ptr::null_mut();
static mut B: *mut f32 = core::ptr::null_mut();
static mut S: *mut f32 = core::ptr::null_mut();
const CHUNK: usize = 48; // キャッシュに収まる画素数
const P: usize = 16; // 点ごとの畳み込みで一度に計算する出力の数
/// 重みを展開し、画像を書き込む場所を返す。
/// 形式: 層数 u8、画像の一辺 u16。層ごとに [種類, 窓, stride, 活性, 印, bit, out u16, in u16]、f32 の尺度[out]、f32 の偏り[out]、詰めた整数（下位ビットから）。
/// 印: 1=残差の始まり 2=直前で平均 4=残差を足す。活性: 1=0〜6 2=0 以上。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn load(mut p: *const u8) -> u32 {
    unsafe {
        N = *p as usize;
        SIZE = *p.add(1) as usize | (*p.add(2) as usize) << 8;
        p = p.add(3);
        let (mut hw, mut big, mut skip, mut col) = (SIZE, 0, 0, 0);
        for li in 0..N {
            let r = |i: usize| *p.add(i) as usize;
            let (k, z, st, act, fl, bits) = (*p, *p.add(1), *p.add(2), *p.add(3), *p.add(4), *p.add(5) as u32);
            let out = r(6) | r(7) << 8;
            let inp = r(8) | r(9) << 8;
            p = p.add(10);
            let sc = p;
            p = p.add(4 * out);
            let b = grow(4 * out) as *mut f32;
            for i in 0..out {
                *b.add(i) = (p.add(4 * i) as *const f32).read_unaligned()
            }
            p = p.add(4 * out);
            let zz = z as usize * z as usize;
            let per = match k {
                0 => zz * inp,
                1 => zz,
                _ => inp,
            };
            let padded = out.div_ceil(P) * P;
            let w = grow(4 * padded * per) as *mut f32;
            let (mut acc, mut nb) = (0u32, 0u32);
            for o in 0..out {
                let s = (sc.add(4 * o) as *const f32).read_unaligned();
                for i in 0..per {
                    while nb < bits {
                        acc |= (*p as u32) << nb;
                        p = p.add(1);
                        nb += 8
                    }
                    let q = ((acc << (32 - bits)) as i32) >> (32 - bits);
                    acc >>= bits;
                    nb -= bits;
                    let at = if k == 1 {
                        i * out + o
                    } else {
                        (o / P) * P * per + i * P + o % P
                    };
                    *w.add(at) = q as f32 * s
                }
            }
            if fl & 2 != 0 {
                hw = 1
            }
            if fl & 1 != 0 {
                skip = skip.max(hw * hw * inp)
            }
            if k == 0 {
                col = col.max(CHUNK * per)
            }
            hw = hw.div_ceil(st as usize);
            big = big.max(hw * hw * out);
            LAY[li] = Lay { k, z, st, act, fl, out, inp, w, b };
        }
        A = grow(4 * big) as *mut f32;
        B = grow(4 * big) as *mut f32;
        S = grow(4 * skip) as *mut f32;
        T = grow(4 * col) as *mut f32;
        grow(4 * SIZE * SIZE * 3) as u32
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn size() -> usize {
    unsafe { SIZE }
}
#[inline(always)]
unsafe fn ld(p: *const f32) -> v128 {
    unsafe { v128_load(p as *const v128) }
}
#[inline(always)]
unsafe fn stv(p: *mut f32, v: v128) {
    unsafe { v128_store(p as *mut v128, v) }
}
#[inline(always)]
unsafe fn activ(v: v128, a: u8) -> v128 {
    match a {
        1 => f32x4_pmin(f32x4_pmax(v, f32x4_splat(0.)), f32x4_splat(6.)),
        2 => f32x4_pmax(v, f32x4_splat(0.)),
        _ => v,
    }
}
#[inline(always)]
unsafe fn put(l: &Lay, d: *mut f32, o: usize, r0: v128, r1: v128, m: usize) {
    unsafe {
        let b = l.b.add(o);
        if m >= 8 {
            stv(d.add(o), activ(f32x4_add(r0, ld(b)), l.act));
            stv(d.add(o + 4), activ(f32x4_add(r1, ld(b.add(4))), l.act));
            return;
        }
        let mut t = [0f32; 8];
        stv(t.as_mut_ptr(), r0);
        stv(t.as_mut_ptr().add(4), r1);
        for j in 0..m {
            let v = t[j] + *b.add(j);
            *d.add(o + j) = match l.act {
                1 => v.max(0.).min(6.),
                2 => v.max(0.),
                _ => v,
            }
        }
    }
}
/// R 画素 × 8 出力ずつの行列積。
#[inline(always)]
unsafe fn kern<const R: usize>(
    l: &Lay,
    w: *const f32,
    s: *const f32,
    d: *mut f32,
    o: usize,
    m: usize,
) {
    unsafe {
        let z = f32x4_splat(0.);
        let mut a = [z; R];
        let mut b = [z; R];
        for i in 0..l.inp {
            let (w0, w1) = (ld(w.add(i * P)), ld(w.add(i * P + 4)));
            let mut q = 0;
            while q < R {
                let u = v128_load32_splat(s.add(q * l.inp + i) as *const u32);
                a[q] = f32x4_add(a[q], f32x4_mul(w0, u));
                b[q] = f32x4_add(b[q], f32x4_mul(w1, u));
                q += 1
            }
        }
        let mut q = 0;
        while q < R {
            put(l, d.add(q * l.out), o, a[q], b[q], m);
            q += 1
        }
    }
}
/// 行列積（src: n 画素 × inp、dst: n 画素 × out）。
unsafe fn matmul(l: &Lay, src: *const f32, dst: *mut f32, n: usize) {
    unsafe {
        let mut x0 = 0;
        while x0 < n {
            let x1 = (x0 + CHUNK).min(n);
            let mut o = 0;
            while o < l.out {
                let w = l.w.add((o / P) * P * l.inp + (o % P)) as *const f32;
                let m = (l.out - o).min(8);
                let mut x = x0;
                while x + 4 <= x1 {
                    kern::<4>(l, w, src.add(x * l.inp), dst.add(x * l.out), o, m);
                    x += 4
                }
                while x < x1 {
                    kern::<1>(l, w, src.add(x * l.inp), dst.add(x * l.out), o, m);
                    x += 1
                }
                o += 8
            }
            x0 = x1
        }
    }
}
/// 通常の畳み込み。窓の中の値を画素ごとに並べ、行列積で計算する。
unsafe fn conv(l: &Lay, x: *const f32, y: *mut f32, hw: usize, nh: usize) {
    unsafe {
        let (z, st, ch) = (l.z as usize, l.st as usize, l.inp);
        let (per, pad) = (z * z * ch, (z / 2) as isize);
        let flat = Lay { inp: per, k: 2, z: 1, st: 1, act: l.act, fl: 0, out: l.out, w: l.w, b: l.b };
        let total = nh * nh;
        let mut a = 0;
        while a < total {
            let n = CHUNK.min(total - a);
            for q in 0..n {
                let (r, c) = ((a + q) / nh, (a + q) % nh);
                let mut t = T.add(q * per);
                for dy in 0..z {
                    let sy = (r * st + dy) as isize - pad;
                    for dx in 0..z {
                        let sx = (c * st + dx) as isize - pad;
                        if sy >= 0 && sx >= 0 && (sy as usize) < hw && (sx as usize) < hw {
                            let s = x.add((sy as usize * hw + sx as usize) * ch);
                            for i in 0..ch {
                                *t.add(i) = *s.add(i)
                            }
                        } else {
                            for i in 0..ch {
                                *t.add(i) = 0.
                            }
                        }
                        t = t.add(ch)
                    }
                }
            }
            matmul(&flat, T, y.add(a * l.out), n);
            a += n
        }
    }
}
/// チャンネルごとの畳み込み。
unsafe fn depthwise(l: &Lay, x: *const f32, y: *mut f32, hw: usize, nh: usize) {
    unsafe {
        let (z, st, ch) = (l.z as usize, l.st as usize, l.out);
        let pad = (z / 2) as isize;
        let mut o = 0;
        for r in 0..nh {
            let sy = (r * st) as isize - pad;
            let (y0, y1) = ((-sy).max(0) as usize, ((hw as isize - sy) as usize).min(z));
            for c in 0..nh {
                let sx = (c * st) as isize - pad;
                let (x0, x1) = ((-sx).max(0) as usize, ((hw as isize - sx) as usize).min(z));
                let d = y.add((r * nh + c) * ch);
                while o < ch {
                    let m = (ch - o).min(4);
                    let mut v = [f32x4_splat(0.); 2];
                    let wide = ch - o >= 8;
                    if m == 4 {
                        v[0] = ld(l.b.add(o));
                        if wide {
                            v[1] = ld(l.b.add(o + 4))
                        }
                        for dy in y0..y1 {
                            let row = x.offset((sy + dy as isize) * (hw * ch) as isize);
                            for dx in x0..x1 {
                                let s = row.offset((sx + dx as isize) * ch as isize + o as isize);
                                let w = l.w.add((dy * z + dx) * ch + o) as *const f32;
                                v[0] = f32x4_add(v[0], f32x4_mul(ld(w), ld(s)));
                                if wide {
                                    v[1] = f32x4_add(v[1], f32x4_mul(ld(w.add(4)), ld(s.add(4))))
                                }
                            }
                        }
                        stv(d.add(o), activ(v[0], l.act));
                        if wide {
                            stv(d.add(o + 4), activ(v[1], l.act));
                            o += 4
                        }
                        o += 4
                    } else {
                        unreachable() // チャンネル数は 4 の倍数に限る
                    }
                }
                o = 0
            }
        }
    }
}
/// input: 一辺 SIZE の画素（正規化済み）。out に最後の層の値を書く。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn run(input: *const f32, out: *mut f32) {
    unsafe {
        let (mut x, mut y) = (input, A);
        let mut hw = SIZE;
        for li in 0..N {
            let l = &*(&raw const LAY[li]);
            if l.fl & 2 != 0 && hw > 1 {
                for c in 0..l.inp {
                    let mut s = 0.;
                    for i in 0..hw * hw {
                        s += *x.add(i * l.inp + c)
                    }
                    *y.add(c) = s / (hw * hw) as f32
                }
                x = y;
                y = if y == A { B } else { A };
                hw = 1
            }
            if l.fl & 1 != 0 {
                core::ptr::copy_nonoverlapping(x, S, hw * hw * l.inp)
            }
            let nh = hw.div_ceil(l.st as usize);
            match l.k {
                0 => conv(l, x, y, hw, nh),
                1 => depthwise(l, x, y, hw, nh),
                _ => matmul(l, x, y, hw * hw),
            }
            hw = nh;
            if l.fl & 4 != 0 {
                let n = hw * hw * l.out;
                let mut i = 0;
                while i < n {
                    *y.add(i) += *S.add(i);
                    i += 1
                }
            }
            x = y;
            y = if y == A { B } else { A };
        }
        for i in 0..(*(&raw const LAY[N - 1])).out * hw * hw {
            *out.add(i) = *x.add(i)
        }
    }
}
