// 画像の判定の計算（tiny-nsfw.js から使う）。tiny-nsfw.wasm が tiny-nsfw.bin の重みで動く。
// 重みの元にしたモデルと許諾は NOTICE.txt にある。
// 学習時と同じ、色ごとの平均と標準偏差で画素をそろえる。
const MEAN = [0.485, 0.456, 0.406];
const STD = [0.229, 0.224, 0.225];
const MAX_FRAMES = 5;
let engine = null;

// 見直し役。1 段目の得点が REVIEW_FROM 以上の画像だけを、大きなモデルで判定し直す。
// 初めて要るときに読み込む。境目が 0.5 になるように、重みの側で合わせてある。
const REVIEW_FROM = 0.03;
const REVIEW_DRAWN = 320;
const REVIEW_SIDE = 224;
let reviewer = null;

async function download(name) {
  const res = await fetch(new URL(name, self.location.href));
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  return res.arrayBuffer();
}

async function loadReviewer() {
  const [ort, weights] = await Promise.all([import('./review/ort.wasm.bundle.min.mjs'), download('review/review.bin')]);
  ort.env.wasm.numThreads = 1;
  ort.env.wasm.wasmPaths = { wasm: new URL('review/ort-wasm-simd-threaded.wasm', self.location.href).href };
  const session = await ort.InferenceSession.create(weights, { executionProviders: ['wasm'] });
  const canvas = new OffscreenCanvas(REVIEW_DRAWN, REVIEW_DRAWN).getContext('2d', { willReadFrequently: true });
  canvas.imageSmoothingQuality = 'high';
  return { ort, session, canvas, taps: tapsFor(REVIEW_DRAWN, REVIEW_SIDE) };
}

// 学習時と同じ縮め方（ぼけ止め付きの双線形）で、縮めた 1 画素に混ぜる元の画素と割合を求める。
function tapsFor(from, to) {
  const scale = from / to;
  return Array.from({ length: to }, (_, i) => {
    const center = (i + 0.5) * scale;
    const first = Math.max(0, Math.floor(center - scale + 0.5));
    const last = Math.min(from, Math.floor(center + scale + 0.5));
    const shares = [];
    for (let at = first; at < last; at++) shares.push(Math.max(0, 1 - Math.abs(at + 0.5 - center) / scale));
    const total = shares.reduce((sum, share) => sum + share, 0);
    return { first, shares: shares.map((share) => share / total) };
  });
}

// RGBA の正方形を縮め、色ごとに分けた -1〜1 の並びにする。
function planes(data, from, to, taps) {
  const rows = new Float32Array(from * to * 3);
  const out = new Float32Array(to * to * 3).fill(-1);
  for (let y = 0; y < from; y++) {
    for (let x = 0; x < to; x++) {
      const { first, shares } = taps[x];
      for (let i = 0; i < shares.length; i++) {
        const at = (y * from + first + i) * 4;
        for (let c = 0; c < 3; c++) rows[(y * to + x) * 3 + c] += data[at + c] * shares[i];
      }
    }
  }
  for (let y = 0; y < to; y++) {
    const { first, shares } = taps[y];
    for (let i = 0; i < shares.length; i++) {
      for (let x = 0; x < to; x++) {
        for (let c = 0; c < 3; c++) out[(c * to + y) * to + x] += rows[((first + i) * to + x) * 3 + c] * shares[i] / 127.5;
      }
    }
  }
  return out;
}

async function reviewScore(picture) {
  reviewer ||= loadReviewer();
  let ready;
  try { ready = await reviewer; } catch (err) { reviewer = null; throw err; }
  const { ort, session, canvas, taps } = ready;
  canvas.fillStyle = '#fff';
  canvas.fillRect(0, 0, REVIEW_DRAWN, REVIEW_DRAWN);
  canvas.drawImage(picture, 0, 0, REVIEW_DRAWN, REVIEW_DRAWN);
  const pixels = planes(canvas.getImageData(0, 0, REVIEW_DRAWN, REVIEW_DRAWN).data, REVIEW_DRAWN, REVIEW_SIDE, taps);
  const { score: result } = await session.run({ pixel_values: new ort.Tensor('float32', pixels, [1, 3, REVIEW_SIDE, REVIEW_SIDE]) });
  return 1 / (1 + Math.exp(-result.data[0]));
}

async function load() {
  const [wasm, weights] = await Promise.all(['tiny-nsfw.wasm', 'tiny-nsfw.bin'].map(download));
  const { alloc, load: unpack, run, size, memory } = (await WebAssembly.instantiate(wasm)).instance.exports;
  const at = alloc(weights.byteLength);
  new Uint8Array(memory.buffer).set(new Uint8Array(weights), at);
  const input = unpack(at);
  const output = alloc(4);
  const side = size();
  const canvas = new OffscreenCanvas(side, side).getContext('2d', { willReadFrequently: true });
  canvas.imageSmoothingQuality = 'high';
  return { memory, run, input, output, side, canvas };
}

// 透けた部分は白として扱う。
function score({ memory, run, input, output, side, canvas }, picture) {
  canvas.fillStyle = '#fff';
  canvas.fillRect(0, 0, side, side);
  canvas.drawImage(picture, 0, 0, side, side);
  const { data } = canvas.getImageData(0, 0, side, side);
  const pixels = new Float32Array(memory.buffer, input, side * side * 3);
  for (let from = 0, to = 0; to < pixels.length; from += 4) {
    for (let c = 0; c < 3; c++) pixels[to++] = (data[from + c] / 255 - MEAN[c]) / STD[c];
  }
  run(input, output);
  return 1 / (1 + Math.exp(-new Float32Array(memory.buffer, output, 1)[0]));
}

function animatedType(head) {
  const text = String.fromCharCode(...head);
  if (text.startsWith('GIF8')) return 'image/gif';
  if (text.startsWith('RIFF') && text.endsWith('WEBP')) return 'image/webp';
  return text.startsWith('\x89PNG') ? 'image/png' : null;
}

// 動く PNG（APNG）かどうかを先頭のチャンクだけで確かめる。静止画の PNG でデコーダーを起動しないため。
async function hasApng(blob) {
  const buf = new Uint8Array(await blob.slice(0, 65536).arrayBuffer());
  const view = new DataView(buf.buffer);
  for (let at = 8; at + 8 <= buf.length; ) {
    const len = view.getUint32(at);
    const type = String.fromCharCode(buf[at + 4], buf[at + 5], buf[at + 6], buf[at + 7]);
    if (type === 'acTL') return true;
    if (type === 'IDAT' || type === 'IEND') return false;
    at += 12 + len;
  }
  return true;
}

// 動く画像は、途中のコマも確かめる。コマを取り出せないブラウザーでは最初のコマだけを見る。
async function laterFrames(blob, each) {
  const type = animatedType(new Uint8Array(await blob.slice(0, 12).arrayBuffer()));
  if (!type || (type === 'image/png' && !(await hasApng(blob))) || !self.ImageDecoder || !(await ImageDecoder.isTypeSupported(type))) return;
  const decoder = new ImageDecoder({ type, data: await blob.arrayBuffer() });
  try {
    await decoder.completed;
    const count = decoder.tracks.selectedTrack?.frameCount || 1;
    const step = Math.max(1, (count - 1) / (MAX_FRAMES - 1));
    for (let i = 1; i < MAX_FRAMES && Math.round(i * step) < count; i++) {
      const { image } = await decoder.decode({ frameIndex: Math.round(i * step) });
      try { await each(image); } finally { image.close(); }
    }
  } finally { decoder.close(); }
}

async function check(blob, review, deadline) {
  if (deadline && Date.now() >= deadline) throw new Error('timeout');
  engine ||= load();
  let ready;
  try { ready = await engine; } catch (err) { engine = null; throw err; }
  let best = 0;
  const look = async (picture) => {
    const first = score(ready, picture);
    best = Math.max(best, review && first >= REVIEW_FROM ? await reviewScore(picture) : first);
  };
  const bitmap = await createImageBitmap(blob);
  try { await look(bitmap); } finally { bitmap.close(); }
  await laterFrames(blob, look);
  return best;
}

// 計算用のメモリを使い回すので、1 枚ずつ順に進める。
let queue = Promise.resolve();
self.onmessage = ({ data: { id, blob, review, deadline } }) => {
  const next = queue.then(() => check(blob, review, deadline));
  queue = next.catch(() => {});
  next.then(
    (value) => self.postMessage({ id, score: value }),
    (err) => self.postMessage({ id, error: String(err?.message || err) }),
  );
};
