// 画像の判定の計算（tiny-nsfw.js から使う）。tiny-nsfw.wasm が tiny-nsfw.bin の重みで動く。
// 重みの元にしたモデルと許諾は NOTICE.txt にある。
const SIZE = 224;
const MAX_FRAMES = 5;
let engine = null;

async function load() {
  const [wasm, weights] = await Promise.all(['tiny-nsfw.wasm', 'tiny-nsfw.bin'].map(async (name) => {
    const res = await fetch(new URL(name, self.location.href));
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    return res.arrayBuffer();
  }));
  const { alloc, load: unpack, run, memory } = (await WebAssembly.instantiate(wasm)).instance.exports;
  const at = alloc(weights.byteLength);
  new Uint8Array(memory.buffer).set(new Uint8Array(weights), at);
  const input = unpack(at);
  const output = alloc(32);
  const canvas = new OffscreenCanvas(SIZE, SIZE).getContext('2d', { willReadFrequently: true });
  canvas.imageSmoothingQuality = 'high';
  return { memory, run, input, output, canvas };
}

// 透けた部分は白として扱う。
function score({ memory, run, input, output, canvas }, picture) {
  canvas.fillStyle = '#fff';
  canvas.fillRect(0, 0, SIZE, SIZE);
  canvas.drawImage(picture, 0, 0, SIZE, SIZE);
  const { data } = canvas.getImageData(0, 0, SIZE, SIZE);
  const pixels = new Float32Array(memory.buffer, input, SIZE * SIZE * 3);
  for (let from = 0, to = 0; to < pixels.length; from += 4) {
    pixels[to++] = data[from] / 255;
    pixels[to++] = data[from + 1] / 255;
    pixels[to++] = data[from + 2] / 255;
  }
  run(input, output);
  // 順に 絵・アニメのエロ・普通・実写のエロ・水着など。
  const parts = [...new Float32Array(memory.buffer, output, 5)].map(Math.exp);
  return (parts[1] + parts[3]) / parts.reduce((a, b) => a + b);
}

function animatedType(head) {
  const text = String.fromCharCode(...head);
  if (text.startsWith('GIF8')) return 'image/gif';
  if (text.startsWith('RIFF') && text.endsWith('WEBP')) return 'image/webp';
  return text.startsWith('\x89PNG') ? 'image/png' : null;
}

// 動く画像は、途中のコマも確かめる。コマを取り出せないブラウザーでは最初のコマだけを見る。
async function laterFrames(blob, each) {
  const type = animatedType(new Uint8Array(await blob.slice(0, 12).arrayBuffer()));
  if (!type || !self.ImageDecoder || !(await ImageDecoder.isTypeSupported(type))) return;
  const decoder = new ImageDecoder({ type, data: await blob.arrayBuffer() });
  try {
    await decoder.completed;
    const count = decoder.tracks.selectedTrack?.frameCount || 1;
    const step = Math.max(1, (count - 1) / (MAX_FRAMES - 1));
    for (let i = 1; i < MAX_FRAMES && Math.round(i * step) < count; i++) {
      const { image } = await decoder.decode({ frameIndex: Math.round(i * step) });
      each(image);
      image.close();
    }
  } finally { decoder.close(); }
}

async function check(blob) {
  engine ||= load();
  let ready;
  try { ready = await engine; } catch (err) { engine = null; throw err; }
  const bitmap = await createImageBitmap(blob);
  let best = score(ready, bitmap);
  bitmap.close();
  await laterFrames(blob, (frame) => { best = Math.max(best, score(ready, frame)); });
  return best;
}

// 計算用のメモリを使い回すので、1 枚ずつ順に進める。
let queue = Promise.resolve();
self.onmessage = ({ data: { id, blob } }) => {
  queue = queue.then(() => check(blob)).then(
    (value) => self.postMessage({ id, score: value }),
    (err) => self.postMessage({ id, error: String(err?.message || err) }),
  );
};
