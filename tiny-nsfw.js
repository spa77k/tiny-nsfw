// 性的な画像らしいかを、この端末の中だけで判定する。計算は別スレッド（tiny-nsfw-worker.js）で行う。
let worker = null;
let serial = 0;
const jobs = new Map();
const TIMEOUT_MS = 60000;
const REVIEW_TIMEOUT_MS = 300000;

function start() {
  const made = new Worker(new URL('./tiny-nsfw-worker.js', import.meta.url));
  made.onmessage = ({ data }) => {
    const job = jobs.get(data.id);
    if (!job) return;
    jobs.delete(data.id);
    if (data.error) job.reject(new Error(data.error)); else job.resolve(data.score);
  };
  made.onerror = () => {
    made.terminate();
    if (worker === made) worker = null;
    for (const job of jobs.values()) job.reject(new Error('worker'));
    jobs.clear();
  };
  return made;
}

// 性的な画像らしさ（0〜1）。review を true にすると、怪しい画像だけを大きなモデルで見直す（初めて要るときに review/ の約 27MB を読み込む）。
export function sexualScore(blob, { review = false } = {}) {
  worker ||= start();
  const id = ++serial;
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => { if (jobs.delete(id)) reject(new Error('timeout')); }, review ? REVIEW_TIMEOUT_MS : TIMEOUT_MS);
    const end = (fn) => (value) => { clearTimeout(timer); fn(value); };
    jobs.set(id, { resolve: end(resolve), reject: end(reject) });
    worker.postMessage({ id, blob, review });
  });
}

// 学習用と撮影者を分けた確認用の画像で、水着・下着などを間違って隠す割合が約 1% になる値。
export const THRESHOLD = 0.5;
export async function isSexual(blob, options) {
  return (await sexualScore(blob, options)) > THRESHOLD;
}
