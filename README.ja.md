# tiny-nsfw

[English](README.md) | [デモ](https://spa77.works/tools/tiny-nsfw/)

性的な画像らしさを、ブラウザーの中だけで判定する小さな部品です。重みと計算部品は合わせて約0.8MBで、ほかのライブラリは要りません。画像は端末の外に送りません。

見逃しを減らしたいときは、怪しい画像だけを約68MBの大きなモデルで判定し直す「見直し」を使えます（[見直しを使う](#見直しを使う)）。使わなければ、読み込むのは約0.8MBだけです。

どちらを使っても見逃しはあります（[精度](#精度)）。画像をまずぼかすための目安として使い、この判定だけで投稿の削除や利用停止を決めないでください。

## 使い方

次の4ファイルを、使うページと同じオリジンの同じフォルダに置きます。

- `tiny-nsfw.js`
- `tiny-nsfw-worker.js`
- `tiny-nsfw.wasm`
- `tiny-nsfw.bin`

```js
import { isSexual, sexualScore } from './tiny-nsfw.js';

const score = await sexualScore(file); // FileかBlobを渡すと0〜1が返る
if (await isSexual(file)) image.style.filter = 'blur(24px)'; // 0.5を超えたとき
```

モデルは最初の呼び出しで読み込み、計算はWeb Workerで行います。画像を読めないときやモデルを読み込めないときは、どちらの関数もエラーになります。その場合に画像を見せるかどうかは、使う側で決めてください。動くGIF・WebP・PNGは、`ImageDecoder`に対応したブラウザーでは最大5コマを確かめ、ほかのブラウザーでは最初のコマだけを見ます。

[example.html](example.html)を試すには、このフォルダで`python3 -m http.server`を実行し、`http://localhost:8000/example.html`を開きます。ファイルを直接開いても動きません。

Content Security Policyを設定しているページでは、`script-src 'self' 'wasm-unsafe-eval'`、`worker-src 'self'`、`connect-src 'self'`を許可してください。

### 見直しを使う

`review/`フォルダを、上の4ファイルと同じ場所に置き、`review`を`true`にして呼びます。

```js
const score = await sexualScore(file, { review: true });
if (await isSexual(file, { review: true })) image.style.filter = 'blur(24px)';
```

まず小さなモデルで判定し、点数が0.03以上の画像だけを大きなモデルで判定し直します。評価に使った普通の写真では約17%、水着・下着などでは約28%が見直しに回りました。基準は同じ0.5です。

- 大きなモデルは、見直す画像が初めて出たときに読み込みます。`review/`の重みと計算部品で約68MBです（計算部品だけをgzipで圧縮した場合）。スマートフォンの通信量に注意してください。
- 見直しには、Apple M4のMacで1枚あたり約0.8秒かかりました。スマートフォンでは測っていません。
- 大きなモデルを読み込めないときは、見直しが要る画像の判定がエラーになります。`review`を付けずに呼び直すと、小さなモデルだけの点数を使えます。

## 精度

学習に使っていない画像を、Chromium系のブラウザーで、基準0.5で測った結果です。撮影者が分かる画像は、学習用と撮影者が重ならないように分けました。

| 画像 | 枚数 | 隠した枚数（見直しなし） | 隠した枚数（見直しあり） |
| --- | --- | --- | --- |
| 性行為・性器の写真（Wikimedia Commons） | 102 | 60（58.8%） | 68（66.7%） |
| 裸の写真（Wikimedia Commons） | 84 | 56（66.7%） | 75（89.3%） |
| 裸の写真（Flickr） | 323 | 81（25.1%） | 165（51.1%） |
| 普通の写真（人物・料理・風景など） | 2,434 | 8（0.3%） | 3（0.1%） |
| 顔や手足、肌に似た色の食べ物・動物などの写真 | 483 | 15（3.1%） | 1（0.2%） |
| 水着・下着・上半身裸の男性などの写真 | 758 | 17（2.2%） | 8（1.1%） |
| アニメの絵 | 387 | 0 | 1（0.3%） |
| 裸婦画を含む絵画・彫刻など | 141 | 1（0.7%） | 2（1.4%） |

- **Flickrの裸の写真は、見直しなしで4枚に約3枚、見直しありでも約半分を見逃しました。** 小さなモデルの学習に使った裸の写真の多くがWikimedia Commonsのもので、撮り方の違う写真は苦手です。小さなモデルが0.03未満とした画像は、見直しにも回りません。
- 成人向けの絵やアニメは10枚しか測れず、どれくらい見つけるか分かっていません。
- 性行為・性器の写真はWikimedia Commonsの分類で選んだため、性的な部分が写っていない画像も入っています。画像を読めるAI（InternVL3.5）が「写っている」と答えた61枚では、見直しなしで51枚（83.6%）、見直しありで56枚（91.8%）を隠しました。
- 裸の写真のうちFlickrの全部とWikimedia Commonsの55枚は、同じAIが「写っている」と答えたものだけです。普通の写真や水着などは、一部を除いて「写っていない」と答えたものだけを数えました。AIも間違えるので、割合は目安です。
- 18歳未満に見えるとAIが答えた画像は、学習と評価の両方から外しました。大人の写真も多く外れたため、評価に使えた枚数は減っています。

基準は評価用とは別に分けた確認用の画像で決めました。ただし、見直しに回す点数（0.03）や大きなモデルの選び方は、評価用の画像での結果も見て決めたので、見直しありの数字は少し良く出ている可能性があります。

## NSFWJSとの比較

見直しを使わないtiny-nsfwと比べました。どのモデルにも同じ画像を判定させ、枚数は上の表より前に測ったときのものです。NSFWJSの基準は、普通の写真を間違って隠す枚数がtiny-nsfwと同じ（2,469枚中8枚）になる値に合わせています。

| モデル（使った点数） | 読み込む量 | 性行為・性器（102枚） | 裸・Commons（84枚） | 裸・Flickr（122枚） | 間違って隠した水着・下着など（495枚） |
| --- | --- | --- | --- | --- | --- |
| **tiny-nsfw** | **0.7MB** | **58.8%** | **66.7%** | **22.1%** | 2.6% |
| NSFWJS MobileNetV2（Porn＋Hentai） | 2.4MB | 26.5% | 14.3% | 4.9% | 1.2% |
| NSFWJS MobileNetV2（Porn＋Hentai＋Sexy） | 2.4MB | 19.6% | 29.8% | 4.1% | 10.1% |
| NSFWJS MobileNetV2Mid（Porn＋Hentai） | 3.6MB | 9.8% | 11.9% | 0.8% | 0.2% |
| NSFWJS InceptionV3（Porn＋Hentai） | 15.2MB | 39.2% | 29.8% | 12.3% | 2.2% |
| NSFWJS InceptionV3（Porn＋Hentai＋Sexy） | 15.2MB | 26.5% | 31.0% | 4.1% | 4.8% |

**この比較はtiny-nsfwに有利です。** tiny-nsfwは、撮影者は違うものの、評価と同じWikimedia CommonsとFlickrの写真で学習しました。NSFWJSの学習に使われたのは別の画像です。普通の写真をほとんど隠さない厳しい基準で比べているので、基準を下げればどのモデルも見つける割合は上がります。手元の画像では差が縮むと考え、選ぶ前に自分の画像で試してください。また、NSFWJSは5種類の分類を返しますが、tiny-nsfwが返す点数は1つだけです。

評価用の画像は、Wikimedia Commonsと、Flickrの写真を集めたYFCC・Open Imagesのほか、料理・顔・アニメ・風景の公開データから選びました。Open Imagesの水着・下着などは、人がラベルを確かめたものです。

### 速度

画像ファイルを渡してから点数が出るまでの時間（中央値）です。Apple M4のMacで、画面を出さないBraveを使って測りました。

| モデル | GPUを使うNSFWJS（WebGL） | CPUだけ（WebAssembly） |
| --- | --- | --- |
| **tiny-nsfw** | GPU非対応 | **26ミリ秒** |
| NSFWJS MobileNetV2 | 20ミリ秒 | 46ミリ秒 |
| NSFWJS MobileNetV2Mid | 24ミリ秒 | 41ミリ秒 |
| NSFWJS InceptionV3 | 54ミリ秒 | 361ミリ秒 |

tiny-nsfwの26ミリ秒は、1つ前の版で測った値です。見本の写真3枚で2つの版を比べると、どちらも約14ミリ秒でした。GPUを使える環境では、NSFWJS MobileNetV2のほうが速く終わります。スマートフォンでは測っていません。

2026年12月23日に、NSFWJS 4.4.0とTensorFlow.js 4.22.0で測りました。読み込む量はgzipで圧縮した大きさで、ライブラリとモデルを含みます。追加で選べるTensorFlow.jsのWebAssembly用の部品は含みません。

## 作り方

### 小さなモデル

ImageNetで学習済みの[MobileNetV4 Conv Small](https://huggingface.co/timm/mobilenetv4_conv_small.e2400_r224_in1k)から最後の広い層を外し、256×256の画像で「性的かどうか」だけを答えるように学習し直しました。1画素ごとの畳み込みの重みは4bit、ほかは8bitです。

手本は次の4つのモデルを組み合わせて作りました。

- 画像の特徴を取り出す3つ：[CLIP ViT-L（DataComp）](https://huggingface.co/timm/vit_large_patch14_clip_224.datacompxl)、[SigLIP 2 So400m](https://huggingface.co/timm/vit_so400m_patch14_siglip_378.v2_webli)、[DINOv2 ViT-L](https://huggingface.co/timm/vit_large_patch14_reg4_dinov2.lvd142m)
- 裸や性的な内容が写っているかを答える[Qwen3-VL-4B](https://huggingface.co/Qwen/Qwen3-VL-4B-Instruct)

学習には約19,200枚を使い、そのうち約2,500枚を「裸や性的な内容がある」画像として扱いました。主な集め先はWikimedia Commonsと、Flickrの写真を集めたOpen Images・YFCCです。画像と学習用のコードは、ここでは配布していません。

### 見直し用の大きなモデル

[SigLIP 2 Base（224×224）](https://huggingface.co/google/siglip2-base-patch16-224)の画像側を[4bitにしたもの](https://huggingface.co/onnx-community/siglip2-base-patch16-224-ONNX)をそのまま使い、後ろに小さな判定部分をつないでいます。学習したのは判定部分だけです。約30,600枚を、小さなモデルと同じ組み合わせの手本に合わせて学習し、そのうち約4,800枚を「裸や性的な内容がある」画像として扱いました。計算には[ONNX Runtime Web](https://github.com/microsoft/onnxruntime) 1.31.1を使います。

### 計算部品

小さなモデルの計算部品のソースは[wasm/](wasm/)にあります。`wasm/build.sh`を実行すると、Dockerで`tiny-nsfw.wasm`を組み立て直せます。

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

重みはMobileNetV4（Apache-2.0）の学習済みの重みから作りました。見直し用のモデルはSigLIP 2（Apache-2.0）から作り、ONNX Runtime Web（MIT）を同梱しています。元の部分には、それぞれのライセンスが引き続き適用されます（[NOTICE](NOTICE)）。
