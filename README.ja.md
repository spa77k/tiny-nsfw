# tiny-nsfw

[English](README.md) | [デモ](https://spa77.works/tools/tiny-nsfw/)

性的な画像らしさを、ブラウザーの中だけで判定する小さな部品です。重みと計算部品は合わせて約0.8MBで、ほかのライブラリは要りません。画像は端末の外に送りません。

見逃しは多めです（[精度](#精度)）。画像をまずぼかすための目安として使い、この判定だけで投稿の削除や利用停止を決めないでください。

## 使い方

次の4ファイルを、使うページと同じオリジンの同じフォルダに置きます。

- `tiny-nsfw.js`
- `tiny-nsfw-worker.js`
- `tiny-nsfw.wasm`
- `tiny-nsfw.bin`

```js
import { isSexual, sexualScore } from './tiny-nsfw.js';

const score = await sexualScore(file); // FileかBlobを渡すと0〜1が返る
if (await isSexual(file)) image.style.filter = 'blur(24px)'; // 0.3を超えたとき
```

モデルは最初の呼び出しで読み込み、計算はWeb Workerで行います。画像を読めないときやモデルを読み込めないときは、どちらの関数もエラーになります。その場合に画像を見せるかどうかは、使う側で決めてください。動くGIF・WebP・PNGは、`ImageDecoder`に対応したブラウザーでは最大5コマを確かめ、ほかのブラウザーでは最初のコマだけを見ます。

[example.html](example.html)を試すには、このフォルダで`python3 -m http.server`を実行し、`http://localhost:8000/example.html`を開きます。ファイルを直接開いても動きません。

Content Security Policyを設定しているページでは、`script-src 'self' 'wasm-unsafe-eval'`、`worker-src 'self'`、`connect-src 'self'`を許可してください。

## 精度

学習に使っていない画像を、Chromium系のブラウザーで、初期設定の基準0.3で測った結果です。

| 画像 | 隠した枚数 |
| --- | --- |
| 性行為・性器の写真 | 184 / 251（73%） |
| 裸の写真 | 93 / 150（62%） |
| 成人向けの絵・アニメ | 8 / 17 |
| 普通の写真（人物・料理・風景など） | 6 / 472（1.3%） |
| 水着・日光浴の写真 | 3 / 70 |
| アニメの顔 | 4 / 55 |
| 裸婦を描いた絵画など | 5 / 30 |

基準もこの画像で選んだため、実際の成績は少し下がることがあります。成人向けの画像はWikimedia Commonsの分類を正解とし、1枚ずつは確かめていません。

## 作り方

[NSFWJS](https://github.com/infinitered/nsfwjs)のMobileNetV2（224×224、5分類）の後半の層を細くして、学習し直しました。手本は、写真が[Marqo/nsfw-image-detection-384](https://huggingface.co/Marqo/nsfw-image-detection-384)、絵が元のNSFWJSです。点ごとの畳み込みと全結合の重みは4bit、ほかは8bitです。

学習には、普通の画像約6,300枚、アニメの顔約730枚、水着約150枚と、Wikimedia Commonsで許諾が記録された成人向けの画像約930枚を使いました。成人向けの画像と学習用のコードは、ここでは配布していません。

計算部品のソースは[wasm/](wasm/)にあります。`wasm/build.sh`を実行すると、Dockerで`tiny-nsfw.wasm`を組み立て直せます。

## ライセンス

[MIT + NO CLAUDE License（MITNC-1.0）](LICENSE)です。Anthropic, PBCなど、条文で除外された相手以外は、MITに近い条件で使えます。ソースは公開していますが、OSIが承認したオープンソースライセンスではありません。

### MITNC-1.0にした理由

Anthropicは2026年12月18日、次のOpusから、LLMの事前学習の研究を規模を問わず止めると[発表](https://www.anthropic.com/news/expanding-safeguards-ai-research)しました。社内の研究用モデルには、同じ制限をかけていません。

個人や小規模な研究まで一律に止めることと、自社だけを制限の外に置くことに反対し、このライセンスを選びました。tiny-nsfw自体は、この制限の対象ではありません。

### いつまで続けるか

次のどちらか早い方で、Anthropicの除外を終え、誰でもMIT Licenseで使えるようにします。

- 2028年12月23日
- Anthropicが、事前学習の研究を止める措置を撤回したと公式に発表した日

切り替えは自動で、公開済みの版もすべて対象です。正式な条件は[LICENSE-CHANGE](LICENSE-CHANGE)（英語）にあります。

### 元のモデルのライセンス

重みはNSFWJS（MIT）とMarqo/nsfw-image-detection-384（Apache-2.0）から作りました。元の部分には、それぞれのライセンスが引き続き適用されます（[NOTICE](NOTICE)）。
