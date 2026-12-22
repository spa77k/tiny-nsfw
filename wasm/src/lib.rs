//! 画像判定の専用実行部品。MobileNetV2（224x224、5 分類）だけを動かす。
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
struct Lay {
    k: u8,
    st: u8,
    act: u8,
    add: u8,
    fl: u8,
    out: usize,
    inp: usize,
    w: *mut f32,
    b: *const f32,
}
const MAX: usize = 64;
static mut LAY: [Lay; MAX] = [const {
    Lay {
        k: 0,
        st: 0,
        act: 0,
        add: 0,
        fl: 0,
        out: 0,
        inp: 0,
        w: core::ptr::null_mut(),
        b: core::ptr::null(),
    }
}; MAX];
static mut N: usize = 0;
static mut A: *mut f32 = core::ptr::null_mut();
static mut B: *mut f32 = core::ptr::null_mut();
static mut S: *mut f32 = core::ptr::null_mut();
const P: usize = 16; // 点ごとの畳み込みで一度に計算する出力の数
/// 重みを展開する。形式: 層数 u8、層ごとに [種類,stride,活性,残差,bit,印(1=残差の始まり 2=直前で平均), out u16, in u16]、f32 の尺度[out]、f32 の偏り[out]、詰めた整数（下位ビットから）。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn load(mut p: *const u8) -> u32 {
    unsafe {
        N = *p as usize;
        p = p.add(1);
        for li in 0..N {
            let r = |i: usize| *p.add(i) as usize;
            let (k, bits) = (*p, *p.add(4) as u32);
            let out = r(6) | r(7) << 8;
            let inp = r(8) | r(9) << 8;
            let (st, act, add, fl) = (*p.add(1), *p.add(2), *p.add(3), *p.add(5));
            p = p.add(10);
            let sc = p;
            p = p.add(4 * out);
            let b = grow(4 * out) as *mut f32;
            for i in 0..out {
                *b.add(i) = (p.add(4 * i) as *const f32).read_unaligned()
            }
            p = p.add(4 * out);
            let per = match k {
                0 => 27,
                1 => 9,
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
            LAY[li] = Lay {
                k,
                st,
                act,
                add,
                fl,
                out,
                inp,
                w,
                b,
            };
        }
        let sz = 4 * 112 * 112 * 112;
        A = grow(sz) as *mut f32;
        B = grow(sz) as *mut f32;
        S = grow(sz / 2) as *mut f32;
        grow(4 * 224 * 224 * 3) as u32
    }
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
            let x1 = (x0 + 48).min(n); // キャッシュに収まる画素数ずつ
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
/// src: 224x224x3 の 0〜1。dst に 5 分類の値（softmax 前）を書く。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn run(input: *const f32, out: *mut f32) {
    unsafe {
        let (mut x, mut y) = (input, A);
        let mut hw = 224usize;
        let mut skip = false;
        for li in 0..N {
            let l = &*(&raw const LAY[li]);
            if l.fl & 2 != 0 && hw > 1 {
                // 平均して 1 画素へ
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
            match l.k {
                0 => {
                    let nh = hw / 2;
                    let mut t = [0f32; 27]; // 最初の 3x3、stride 2
                    for r in 0..nh {
                        for c in 0..nh {
                            t.fill(0.);
                            for dy in 0..3 {
                                for dx in 0..3 {
                                    let (sy, sx) = (2 * r + dy, 2 * c + dx);
                                    if sy < hw && sx < hw {
                                        for ch in 0..3 {
                                            t[ch * 9 + dy * 3 + dx] =
                                                *x.add((sy * hw + sx) * 3 + ch)
                                        }
                                    }
                                }
                            }
                            let l2 = Lay {
                                k: 2,
                                st: 1,
                                act: l.act,
                                add: 0,
                                fl: 0,
                                out: l.out,
                                inp: 27,
                                w: l.w,
                                b: l.b,
                            };
                            matmul(&l2, t.as_ptr(), y.add((r * nh + c) * l.out), 1)
                        }
                    }
                    hw = nh
                }
                1 => {
                    let st = l.st as usize;
                    let nh = hw / st;
                    let pad = if st == 2 { 0 } else { 1isize };
                    let ch = l.out;
                    for r in 0..nh {
                        for c in 0..nh {
                            let d = y.add((r * nh + c) * ch);
                            let sy = (r * st) as isize - pad;
                            let sx = (c * st) as isize - pad;
                            if sy >= 0 && sx >= 0 && sy as usize + 3 <= hw && sx as usize + 3 <= hw
                            {
                                let s = x.add((sy as usize * hw + sx as usize) * ch);
                                let rw = hw * ch;
                                let w = l.w as *const f32;
                                let mut o = 0;
                                while o < ch {
                                    let g = |k: usize, at: usize| {
                                        f32x4_mul(ld(w.add(k * ch + o)), ld(s.add(at + o)))
                                    };
                                    let a = f32x4_add(f32x4_add(g(0, 0), g(1, ch)), g(2, 2 * ch));
                                    let b = f32x4_add(
                                        f32x4_add(g(3, rw), g(4, rw + ch)),
                                        g(5, rw + 2 * ch),
                                    );
                                    let e = f32x4_add(
                                        f32x4_add(g(6, 2 * rw), g(7, 2 * rw + ch)),
                                        g(8, 2 * rw + 2 * ch),
                                    );
                                    stv(
                                        d.add(o),
                                        activ(
                                            f32x4_add(
                                                f32x4_add(a, b),
                                                f32x4_add(e, ld(l.b.add(o))),
                                            ),
                                            l.act,
                                        ),
                                    );
                                    o += 4
                                }
                            } else {
                                let mut o = 0;
                                while o < ch {
                                    let mut v = ld(l.b.add(o));
                                    for dy in 0..3isize {
                                        for dx in 0..3isize {
                                            let (y1, x1) = (sy + dy, sx + dx);
                                            if y1 >= 0
                                                && x1 >= 0
                                                && (y1 as usize) < hw
                                                && (x1 as usize) < hw
                                            {
                                                v = f32x4_add(
                                                    v,
                                                    f32x4_mul(
                                                        ld(l.w
                                                            .add((dy * 3 + dx) as usize * ch + o)),
                                                        ld(x.add(
                                                            (y1 as usize * hw + x1 as usize) * ch
                                                                + o,
                                                        )),
                                                    ),
                                                )
                                            }
                                        }
                                    }
                                    stv(d.add(o), activ(v, l.act));
                                    o += 4
                                }
                            }
                        }
                    }
                    hw = nh
                }
                _ => {
                    if l.fl & 1 != 0 {
                        core::ptr::copy_nonoverlapping(x, S, hw * hw * l.inp);
                        skip = true
                    }
                    matmul(l, x, y, hw * hw);
                    if l.add == 1 && skip {
                        let n = hw * hw * l.out;
                        let mut i = 0;
                        while i < n {
                            stv(y.add(i), f32x4_add(ld(y.add(i)), ld(S.add(i))));
                            i += 4
                        }
                    }
                }
            }
            x = y;
            y = if y == A { B } else { A };
        }
        for i in 0..5 {
            *out.add(i) = *x.add(i)
        }
    }
}
