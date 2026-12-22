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

学習に使っていない画像を、Chromium系のブラウザーで、初期設定の基準0.3で測った結果です。成人向けの画像は、撮影者が学習用と重ならないように分けました。

| 画像 | 隠した枚数 |
| --- | --- |
| 性行為・性器の写真 | 184 / 252（73.0%） |
| 裸の写真 | 93 / 150（62.0%） |
| 成人向けの絵・アニメ | 8 / 17 |
| 普通の写真（人物・料理・風景など） | 4 / 471（0.8%） |
| 水着・日光浴・上半身裸の男性の写真 | 9 / 153（5.9%） |
| アニメの顔 | 5 / 60 |
| 裸婦を描いた絵画など | 6 / 36 |

基準もほぼ同じ画像で選んだため、ほかの画像では成績が下がることがあります（[ほかのサイトの画像で試した結果](#ほかのサイトの画像で試した結果)）。成人向けの画像はWikimedia Commonsの分類を正解とし、1枚ずつは確かめていません。

## NSFWJSとの比較

どのモデルにも同じ画像を判定させました。NSFWJSの基準は、普通の写真を間違って隠す枚数がtiny-nsfwと同じ（471枚中4枚）になる値に合わせています。表は、その設定で見つけた割合です。

| モデル（使った点数） | 読み込む量 | 性行為・性器（252枚） | 裸の写真（150枚） | 間違って隠した水着など（153枚） |
| --- | --- | --- | --- | --- |
| **tiny-nsfw** | **0.7MB** | **73.0%** | 62.0% | 5.9% |
| NSFWJS MobileNetV2（Porn＋Hentai） | 2.4MB | 19.8% | 6.7% | 0.7% |
| NSFWJS MobileNetV2（Porn＋Hentai＋Sexy） | 2.4MB | 32.5% | 62.7% | 32.7% |
| NSFWJS MobileNetV2Mid（Porn＋Hentai） | 3.6MB | 6.3% | 6.0% | 0% |
| NSFWJS InceptionV3（Porn＋Hentai） | 15.2MB | 35.3% | 10.0% | 0% |
| NSFWJS InceptionV3（Porn＋Hentai＋Sexy） | 15.2MB | 40.9% | 62.7% | 30.7% |

**この比較はtiny-nsfwに有利です。** tiny-nsfwは、撮影者は違うものの同じWikimedia Commonsの写真で学習し、基準もほぼ同じ評価画像で選びました。NSFWJSの学習に使われたのは別の画像です。手元の画像では差が縮むと考え、選ぶ前に自分の画像で試してください。また、NSFWJSは5種類の分類を返しますが、tiny-nsfwが返す点数は1つだけです。

### ほかのサイトの画像で試した結果

Wikimedia Commons以外の画像でも試しました。初期設定の基準で普通の写真を間違って隠したのは902枚中10枚（1.1%）で、ほぼ変わりません。一方で、**裸の写真の見逃しが増え、ビキニや下着の写真を間違って隠すことも大きく増えました。** NSFWJSの基準は、普通の写真を10枚隠す値に合わせ直しています。

| モデル（使った点数） | 裸の写真（46枚） | 男性1人の性器の写真（40枚） | 男性1人の正面の裸（60枚） | 間違って隠した水着・下着など（212枚） |
| --- | --- | --- | --- | --- |
| **tiny-nsfw** | 14（30%） | 39 | 60 | 41（19%） |
| NSFWJS MobileNetV2（Porn＋Hentai） | 5（11%） | 26 | 5 | 7（3%） |
| NSFWJS MobileNetV2（Porn＋Hentai＋Sexy） | 20（43%） | 35 | 21 | 133（63%） |
| NSFWJS MobileNetV2Mid（Porn＋Hentai） | 7（15%） | 35 | 47 | 52（25%） |
| NSFWJS InceptionV3（Porn＋Hentai） | 21（46%） | 29 | 46 | 31（15%） |
| NSFWJS InceptionV3（Porn＋Hentai＋Sexy） | 23（50%） | 26 | 47 | 126（59%） |

この裸の写真では、NSFWJS InceptionV3のほうが多く見つけました。tiny-nsfwは、ビキニの写真101枚中24枚、ブラジャーの写真121枚中32枚を間違って隠しました（両方に入る写真もあります）。こうした写真が多い場所には向きません。

- **裸の写真**：Creative Commonsで公開されたFlickrの写真（YFCC）です。撮影者のタグで選び、別の検出器のNudeNetが胸の露出を見つけたものだけを使いました。枚数が少なく、NudeNetも間違えるため、割合は目安です。
- **男性1人の写真**：成人の本人が、自分の写真だと明記して公開している[CC0のデータ](https://huggingface.co/datasets/Xjake555X/real-adult-male-nsfw-image-dataset)です。1人だけの結果なので、ほかの人にも当てはまるとは限りません。
- **普通の写真と水着・下着など**：Open Imagesに入っているFlickrの写真です。水着・下着などは人がラベルを確かめたもので、上半身裸の男性とボディビルも含みます。NudeNetが裸を見つけた写真は外しました。

学習に使った撮影者の写真は、名前で照合して外しました。女性の性器や性行為の写真は、条件に合う配布元が見つからず、試せていません。

### 速度

画像ファイルを渡してから点数が出るまでの時間（中央値）です。Apple M4のMacで、画面を出さないBraveを使って測りました。

| モデル | GPUを使うNSFWJS（WebGL） | CPUだけ（WebAssembly） |
| --- | --- | --- |
| **tiny-nsfw** | GPU非対応 | **26ミリ秒** |
| NSFWJS MobileNetV2 | 20ミリ秒 | 46ミリ秒 |
| NSFWJS MobileNetV2Mid | 24ミリ秒 | 41ミリ秒 |
| NSFWJS InceptionV3 | 54ミリ秒 | 361ミリ秒 |

GPUを使える環境では、NSFWJS MobileNetV2のほうが速く終わります。スマートフォンでは測っていません。

2026年12月23日に、NSFWJS 4.4.0とTensorFlow.js 4.22.0で測りました。読み込む量はgzipで圧縮した大きさで、ライブラリとモデルを含みます。追加で選べるTensorFlow.jsのWebAssembly用の部品は含みません。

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
