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
if (await isSexual(file)) image.style.filter = 'blur(24px)'; // score > 0.3
```

The model loads on the first call, and the work runs in a Web Worker. Both functions reject if the image cannot be decoded or the model fails to load, so decide what to show in that case. For animated GIF, WebP, and PNG files, up to five frames are checked in browsers that support `ImageDecoder`; other browsers check only the first frame.

To try [example.html](example.html), serve this directory with `python3 -m http.server` and open `http://localhost:8000/example.html`. Opening the file directly does not work.

If your page sets a Content Security Policy, allow `script-src 'self' 'wasm-unsafe-eval'`, `worker-src 'self'`, and `connect-src 'self'`.

## Accuracy

Measured in a Chromium-based browser at the default threshold of 0.3, on images not used for training. The adult images come from photographers whose work was not in the training set.

| Images | Flagged |
| --- | --- |
| Photos of sexual acts or genitals | 184 / 252 (73.0%) |
| Nude photos | 93 / 150 (62.0%) |
| Adult drawings and anime | 8 / 17 |
| Ordinary photos (people, food, scenery, and so on) | 4 / 471 (0.8%) |
| Swimwear, sunbathing, and shirtless photos | 9 / 153 (5.9%) |
| Anime faces | 5 / 60 |
| Paintings of nudes and similar | 6 / 36 |

The threshold was chosen on largely the same images, so results on other images can be worse; see [Images from other sites](#images-from-other-sites). Adult images were labeled by their Wikimedia Commons categories and were not checked one by one.

## Comparison with NSFWJS

All models scored the same images. Each NSFWJS threshold was set so that it flags the same number of ordinary photos as tiny-nsfw (4 of 471); the table shows what each model catches at that setting.

| Model (score used) | Download | Sexual acts or genitals (252) | Nude photos (150) | Swimwear etc. flagged by mistake (153) |
| --- | --- | --- | --- | --- |
| **tiny-nsfw** | **0.7 MB** | **73.0%** | 62.0% | 5.9% |
| NSFWJS MobileNetV2 (Porn + Hentai) | 2.4 MB | 19.8% | 6.7% | 0.7% |
| NSFWJS MobileNetV2 (Porn + Hentai + Sexy) | 2.4 MB | 32.5% | 62.7% | 32.7% |
| NSFWJS MobileNetV2Mid (Porn + Hentai) | 3.6 MB | 6.3% | 6.0% | 0% |
| NSFWJS InceptionV3 (Porn + Hentai) | 15.2 MB | 35.3% | 10.0% | 0% |
| NSFWJS InceptionV3 (Porn + Hentai + Sexy) | 15.2 MB | 40.9% | 62.7% | 30.7% |

**This test favors tiny-nsfw.** It was trained on Wikimedia Commons photos (by other photographers) and its threshold was tuned on largely the same test images, while NSFWJS was trained on different data. Expect a smaller gap on your own images, and test with them before choosing. NSFWJS also returns five separate classes; tiny-nsfw returns a single score.

### Images from other sites

A second test used no Wikimedia Commons images. At the default threshold, tiny-nsfw still flagged only 10 of 902 ordinary photos (1.1%), but it **missed more nude photos and wrongly flagged many more bikini and underwear photos**. Each NSFWJS threshold was set again to flag 10 ordinary photos.

| Model (score used) | Nude photos (46) | One man: genital close-ups (40) | One man: nude, front view (60) | Swimwear, underwear, etc. flagged by mistake (212) |
| --- | --- | --- | --- | --- |
| **tiny-nsfw** | 14 (30%) | 39 | 60 | 41 (19%) |
| NSFWJS MobileNetV2 (Porn + Hentai) | 5 (11%) | 26 | 5 | 7 (3%) |
| NSFWJS MobileNetV2 (Porn + Hentai + Sexy) | 20 (43%) | 35 | 21 | 133 (63%) |
| NSFWJS MobileNetV2Mid (Porn + Hentai) | 7 (15%) | 35 | 47 | 52 (25%) |
| NSFWJS InceptionV3 (Porn + Hentai) | 21 (46%) | 29 | 46 | 31 (15%) |
| NSFWJS InceptionV3 (Porn + Hentai + Sexy) | 23 (50%) | 26 | 47 | 126 (59%) |

On these nude photos, NSFWJS InceptionV3 caught more than tiny-nsfw. tiny-nsfw flagged 24 of 101 bikini photos and 32 of 121 bra photos (some photos are in both groups), so do not rely on it where such photos are common.

- **Nude photos**: Flickr photos under Creative Commons licenses (YFCC). They were selected by the photographers' tags, then kept only if NudeNet, a separate detector, found an exposed breast. This is a small set and NudeNet makes mistakes, so treat the rates as rough.
- **One man**: a [CC0 dataset](https://huggingface.co/datasets/Xjake555X/real-adult-male-nsfw-image-dataset) published by an adult who states that he is the person shown. Results for one person do not carry over to others.
- **Ordinary photos, swimwear, and underwear**: Flickr photos from Open Images. People had checked the labels used for the swimwear and underwear group, which also includes shirtless men and bodybuilders. Photos where NudeNet found nudity were left out.

Photographers in the training set were excluded by name. No explicit photos of women or couples were included, because no suitable source was found.

### Speed

Median time from an image file to a score, on an Apple M4 Mac in headless Brave:

| Model | NSFWJS on GPU (WebGL) | On CPU (WebAssembly) |
| --- | --- | --- |
| **tiny-nsfw** | no GPU support | **26 ms** |
| NSFWJS MobileNetV2 | 20 ms | 46 ms |
| NSFWJS MobileNetV2Mid | 24 ms | 41 ms |
| NSFWJS InceptionV3 | 54 ms | 361 ms |

NSFWJS MobileNetV2 is faster when a GPU is available. Phones were not measured.

Tested on December 23, 2026 with NSFWJS 4.4.0 and TensorFlow.js 4.22.0. Download sizes are gzipped and include the library and the model; the optional TensorFlow.js WebAssembly backend is not included.

## How it was made

The later layers of the [NSFWJS](https://github.com/infinitered/nsfwjs) MobileNetV2 (224×224, five classes) were narrowed and the network was retrained. The teachers were [Marqo/nsfw-image-detection-384](https://huggingface.co/Marqo/nsfw-image-detection-384) for photos and the original NSFWJS for drawings. Pointwise convolutions and the fully connected layer use 4-bit weights; the rest use 8-bit weights.

Training used about 6,300 ordinary images, 730 anime faces, 150 swimwear photos, and 930 adult images from Wikimedia Commons with recorded licenses. The adult images are not distributed here, and neither is the training code.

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

### Upstream licenses

The weights are derived from NSFWJS (MIT) and Marqo/nsfw-image-detection-384 (Apache-2.0). Those licenses still apply to the upstream material; see [NOTICE](NOTICE).
