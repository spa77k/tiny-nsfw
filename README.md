# tiny-nsfw

[日本語](README.ja.md) | [Demo](https://spa77.works/tools/tiny-nsfw/) (in Japanese)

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

Measured in a Chromium-based browser at the default threshold of 0.3, on images not used for training:

| Images | Flagged |
| --- | --- |
| Photos of sexual acts or genitals | 184 / 251 (73%) |
| Nude photos | 93 / 150 (62%) |
| Adult drawings and anime | 8 / 17 |
| Ordinary photos (people, food, scenery, and so on) | 6 / 472 (1.3%) |
| Swimwear and sunbathing photos | 3 / 70 |
| Anime faces | 4 / 55 |
| Paintings of nudes and similar | 5 / 30 |

The threshold was chosen on these same images, so real results may be somewhat worse. Adult images were labeled by their Wikimedia Commons categories and were not checked one by one.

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
