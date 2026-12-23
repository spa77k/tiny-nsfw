# tiny-nsfw

[日本語](README.ja.md) | [Demo](https://spa77.works/tools/tiny-nsfw/en/)

A small sexual-image detector that runs entirely in the browser. The weights and the WebAssembly runtime total about 0.8 MB, there are no dependencies, and images never leave the device.

It misses a lot (see [Accuracy](#accuracy)). Use it as a first pass that blurs images, not as the only basis for deleting posts or banning people.

## Usage

Put these four files in the same directory, on the same origin as your page:

- `tiny-nsfw.js`
- `tiny-nsfw-worker.js`
- `tiny-nsfw.wasm`
- `tiny-nsfw.bin`

```js
import { isSexual, sexualScore } from './tiny-nsfw.js';

const score = await sexualScore(file); // File or Blob; returns 0 to 1
if (await isSexual(file)) image.style.filter = 'blur(24px)'; // score > 0.5
```

The model loads on the first call, and the work runs in a Web Worker. Both functions reject if the image cannot be decoded or the model fails to load, so decide what to show in that case. For animated GIF, WebP, and PNG files, up to five frames are checked in browsers that support `ImageDecoder`; other browsers check only the first frame.

To try [example.html](example.html), serve this directory with `python3 -m http.server` and open `http://localhost:8000/example.html`. Opening the file directly does not work.

If your page sets a Content Security Policy, allow `script-src 'self' 'wasm-unsafe-eval'`, `worker-src 'self'`, and `connect-src 'self'`.

## Accuracy

Measured in a Chromium-based browser at the default threshold of 0.5, on images not used for training. Where the photographer is known, no photographer appears in both the training and test sets.

| Images | Flagged |
| --- | --- |
| Photos of sexual acts or genitals (Wikimedia Commons) | 60 / 102 (58.8%) |
| Nude photos (Wikimedia Commons) | 56 / 84 (66.7%) |
| Nude photos (Flickr) | 27 / 122 (22.1%) |
| Ordinary photos (people, food, scenery, and so on) | 8 / 2,469 (0.3%) |
| Faces, hands, feet, and skin-colored food, animals, and so on | 15 / 483 (3.1%) |
| Swimwear, underwear, shirtless men, and similar | 13 / 495 (2.6%) |
| Anime art | 0 / 387 |
| Paintings and sculptures, including nudes | 1 / 141 (0.7%) |

- **It missed more than three in four nude photos from Flickr.** Most of the nude photos used for training came from Wikimedia Commons, and it does poorly on photos taken in other styles.
- There were too few adult drawings and anime images to measure, so how many it catches is unknown.
- Photos of sexual acts or genitals were chosen by Wikimedia Commons category, and some show nothing explicit. Of the 61 that a vision-language model (InternVL3.5) said were explicit, 51 (83.6%) were flagged.
- All of the Flickr nudes and 55 of the Commons nudes were counted only if the same model said nudity was visible. Most ordinary, swimwear, and similar photos were counted only if it said none was. That model also makes mistakes, so treat the rates as rough.
- Images in which a model judged anyone to look under 18 were removed from both training and testing. This also removed many photos of adults, so the test sets are small.

The threshold was chosen on a separate validation set, not on these test images.

## Comparison with NSFWJS

All models scored the same images. Each NSFWJS threshold was set so that it flags the same number of ordinary photos as tiny-nsfw (8 of 2,469).

| Model (score used) | Download | Sexual acts or genitals (102) | Nudes, Commons (84) | Nudes, Flickr (122) | Swimwear, underwear, etc. flagged by mistake (495) |
| --- | --- | --- | --- | --- | --- |
| **tiny-nsfw** | **0.7 MB** | **58.8%** | **66.7%** | **22.1%** | 2.6% |
| NSFWJS MobileNetV2 (Porn + Hentai) | 2.4 MB | 26.5% | 14.3% | 4.9% | 1.2% |
| NSFWJS MobileNetV2 (Porn + Hentai + Sexy) | 2.4 MB | 19.6% | 29.8% | 4.1% | 10.1% |
| NSFWJS MobileNetV2Mid (Porn + Hentai) | 3.6 MB | 9.8% | 11.9% | 0.8% | 0.2% |
| NSFWJS InceptionV3 (Porn + Hentai) | 15.2 MB | 39.2% | 29.8% | 12.3% | 2.2% |
| NSFWJS InceptionV3 (Porn + Hentai + Sexy) | 15.2 MB | 26.5% | 31.0% | 4.1% | 4.8% |

**This test favors tiny-nsfw.** It was trained on photos from the same sources as the test (Wikimedia Commons and Flickr, by other photographers), while NSFWJS was trained on different data. The thresholds are also strict, so that almost no ordinary photos are flagged; every model catches more at a lower threshold. Expect a smaller gap on your own images, and test with them before choosing. NSFWJS also returns five separate classes; tiny-nsfw returns a single score.

The test images come from Wikimedia Commons, two collections of Flickr photos (YFCC and Open Images), and public sets of food, face, anime, and scenery images. People had checked the Open Images labels used for swimwear and underwear.

### Speed

Median time from an image file to a score, on an Apple M4 Mac in headless Brave:

| Model | NSFWJS on GPU (WebGL) | On CPU (WebAssembly) |
| --- | --- | --- |
| **tiny-nsfw** | no GPU support | **26 ms** |
| NSFWJS MobileNetV2 | 20 ms | 46 ms |
| NSFWJS MobileNetV2Mid | 24 ms | 41 ms |
| NSFWJS InceptionV3 | 54 ms | 361 ms |

The 26 ms for tiny-nsfw was measured on the previous version. On three sample photos, both versions took about 14 ms. NSFWJS MobileNetV2 is faster when a GPU is available. Phones were not measured.

Tested on December 23, 2026 with NSFWJS 4.4.0 and TensorFlow.js 4.22.0. Download sizes are gzipped and include the library and the model; the optional TensorFlow.js WebAssembly backend is not included.

## How it was made

The starting point was [MobileNetV4 Conv Small](https://huggingface.co/timm/mobilenetv4_conv_small.e2400_r224_in1k), pretrained on ImageNet. Its last wide layer was removed, and the network was retrained on 256×256 images to answer one question: is this sexual? Pointwise convolutions use 4-bit weights; the rest use 8-bit weights.

The teacher combined four models:

- three that extract image features: [CLIP ViT-L (DataComp)](https://huggingface.co/timm/vit_large_patch14_clip_224.datacompxl), [SigLIP 2 So400m](https://huggingface.co/timm/vit_so400m_patch14_siglip_378.v2_webli), and [DINOv2 ViT-L](https://huggingface.co/timm/vit_large_patch14_reg4_dinov2.lvd142m)
- [Qwen3-VL-4B](https://huggingface.co/Qwen/Qwen3-VL-4B-Instruct), which was asked whether nudity or sexual content is visible

Training used about 19,200 images, of which about 2,500 were treated as nude or sexual. Most came from Wikimedia Commons, Open Images, and YFCC; the last two are collections of Flickr photos. The images are not distributed here, and neither is the training code.

The runtime source is in [wasm/](wasm/). `wasm/build.sh` rebuilds `tiny-nsfw.wasm` using Docker.

## License

[MIT + NO CLAUDE License (MITNC-1.0)](LICENSE): MIT-style terms for everyone except Anthropic, PBC and the other Excluded Parties it defines. This is a source-available license, not an OSI-approved open source license.

### Why MITNC-1.0

On December 18, 2026, Anthropic [announced](https://www.anthropic.com/news/expanding-safeguards-ai-research) that, starting with its next Opus model, it will block LLM pretraining research at all model sizes. Its internal research models do not have the same limits.

I chose this license because I object to blocking research across the board, including work by individuals and small teams, and to Anthropic exempting itself from the limits. tiny-nsfw itself is not the kind of work those blocks target.

### Until when

The exclusion ends, and everyone can use tiny-nsfw under the MIT License, on the earlier of:

- December 23, 2028
- the date Anthropic officially announces that it has withdrawn the blocks on pretraining research

The change is automatic and covers every version already published. The binding terms are in [LICENSE-CHANGE](LICENSE-CHANGE).

### Upstream license

The weights are derived from pretrained MobileNetV4 weights (Apache-2.0). That license still applies to the upstream material; see [NOTICE](NOTICE).
