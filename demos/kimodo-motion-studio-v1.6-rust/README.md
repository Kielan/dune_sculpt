# Kimodo Motion Studio v1.6 — Rust-first integration preview

The main HTTP backend is now **Rust source** (Axum/Tokio); the original Node.js server remains available as a backup. This preview is not compiled or validated in the build environment. See [Rust conversion and verification guide](docs/RUST_BACKEND_CONVERSION.md) for complete setup, API mapping, optional Node ONNX bridge and roadmap.

Quick start from the extracted directory (install Rust and Node/npm first):

```sh
npm install
cargo check --manifest-path backend-rust/Cargo.toml
cargo test --manifest-path backend-rust/Cargo.toml
cargo build --manifest-path backend-rust/Cargo.toml
TEST_RUST=1 npm run test:contract
npm start
```

Open http://127.0.0.1:5173. Stop Rust with Ctrl-C; `npm run start:node` starts the unchanged backup on the same port. `npm test` still tests the JS modules and Node backup. The following v1.5 historical documentation is retained for animation/training details; where it says `npm start` for Node, substitute `npm run start:node` if specifically using the legacy Node runtime. Native Rust Qwen/Kimodo inference is not implemented.

---

# Kimodo Motion Studio v1.5 — Vision & Motion batch preview

This cumulative upgrade retains the v1.0 source and adds the v1.1–v1.5 vision branch, with the ChatGPT-inspired workspace and in-scene rig inspector requested in the supplied references. **Integration preview, not verified native Kimodo inference.**

## Quick start (macOS)

```sh
cd ~/Downloads/kimodo-motion-studio-v1.5
npm install
npm test
npm start
```
Open http://127.0.0.1:5173 in current Chrome. Node 22 recommended. Use the original v1.0 environment variables for Qwen chat, embedding and Kimodo. To configure an OpenAI-compatible vision provider, restart with:

```sh
QWEN_VISION_BASE_URL=http://127.0.0.1:11434/v1 \
QWEN_VISION_MODEL=YOUR_INSTALLED_VISION_MODEL \
npm start
```

For a hosted provider set `QWEN_VISION_API_KEY` in your terminal environment; never paste the key into the browser. The server listens on localhost. The project does not ship model weights.

## Workspace controls

- Title-bar workspace dropdown: Scene only, Scene + Qwen, Qwen focus, Toggle rig tools.
- Vertical collapse icon (the supplied SVG) at the bottom of the viewport or in the console toolbar: collapse/restore console. The viewport expands, rather than putting the hidden console on top of it.
- Sidebar toggle: hide/show the left asset and motion library. Rig tools toggle: hide/show right-hand inspector within the viewport. Rig controller sections are individually expandable. The dock divider can be dragged vertically, and layout preferences persist locally.
- Qwen composer uses a plus attachment button, multiline prompt, Enter to send, Shift+Enter for newline. A new reference session clears media/logs but preserves the animation library.

## Vision workflow

Attach PNG/JPEG/WebP, GIF, MP4/WebM or browser-supported MOV. Up to four source files, 40 MB total, sampled into at most 12 frames. Animated GIF uses browser ImageDecoder; GIFs over 600 frames and videos over 120 seconds are rejected. Frames are sampled across the sequence, with original relative timestamps; contact sheets are JPEGs with ordered frame labels, not raw GIF/video requests. Qwen vision needs a configured model that accepts image_url content. The user explicitly triggers model requests; media is not automatically sent on upload.

1. Attach media with `+`. Choose frame count and resample if necessary. Click a thumbnail to inspect a frame.
2. Analyze media, structured analysis, or motion correction advice. Review/edit the output before `Use edited description as motion prompt`. Structured JSON is requested from Qwen, not guaranteed by all providers. Correction advice is textual; no automatic edits are applied.
3. Click Detect 3D landmarks. After confirmation, the browser downloads pinned MediaPipe JS/WASM and a pose model from public CDNs. The images are processed locally. Two detected poses per frame at most; actor order is screen-X, not identity tracking. Landmark JSON can be imported/exported without a model.
4. Reference overlay puts a translucent image and skeleton into the scene. Adjust opacity, scale, X/Y offsets, X mirror and depth sign. Mirror/depth affect the reconstruction, not the original picture.
5. Apply estimated pose, capture start/end keys, or build a reference clip. Direction-only fitting maps a small subset of landmarks to the mapped SOMA slots on your rig. The method retains bone lengths and does not reconstruct exact twist, fingers, root translation, contacts or camera calibration. Missing detections are interpolated when creating a clip. Review with existing IK, foot planting and Pose Lab controls.
6. Preview two actors builds two separate procedural rigs on one timeline; export two-actor GLB. This is a choreography preview, not collision-aware synthesis or robust identity tracking. Clear media to return to the imported character.
7. Request constrained Kimodo motion sends the estimated world landmark track to a new opt-in runtime endpoint. It does not silently use ordinary text-only motion when unsupported. You must implement the server-side constraint conversion and Kimodo sampling for this endpoint; see guide.

## Verification

`npm test`: 19 passed, 0 failed, 2 skipped (Three.js dependency absent in this build environment). JavaScript syntax checks passed. npm install failed with registry DNS EAI_AGAIN; Chromium navigation failed with ERR_BLOCKED_BY_ADMINISTRATOR, so rendered workspace, real GIF decoding, pose model, Three.js retargeting and export require local validation. Model weights not provided; live Qwen and native Kimodo inference are not verified. The original v1.0 documentation below remains for baseline runtime/training operations.

See `docs/V15_UPGRADE_GUIDE.md` and `docs/TEST_RESULTS_V15.txt`.

---

# Previous v1.0 baseline documentation
## Batch upgrade — read first

This is the cumulative v1.0-target preview, **not** a verified standalone Kimodo neural model release. All six original Python entry-point responsibilities have JS counterparts, but the exact diffusion model, full LoRA training, teacher and TMR model runtime still need model assets and validation.

- [Part I — Animation Studio upgrade](docs/PART_1_ANIMATION_STUDIO.md)
- [Part II — AI runtime, Qwen vision, training upgrade](docs/PART_2_AI_RUNTIME.md)
- [Test report](docs/TEST_RESULTS.txt)

New: image upload + Qwen VL proxy, motion description review, optional local base Qwen ONNX loader, embedding plots/parity, LoRA merge/safetensors export tools, generic diffusion/FK reference, transform gizmos, T-pose calibration, CCD IK, heuristic foot planting/in-place clip baking, Corsair correction import, keyframe ripple edits, batch GLB ZIP.

Node 22 recommended: `npm install`, `npm test`, `npm start`. See Part II for optional model package installation and provider settings. The original v0.1 usage and runtime contract below are retained for reference; Part I/II supersede the earlier limitations where explicitly described. No model weights included.

JavaScript/Three.js migration starter based on the uploaded `ubaada/kimodo-qwen-adapter` snapshot (commit 9d78389a1478e1e622adf80adf9448e449cb5973). The original README states Apache-2.0; attribution is retained here. This is a migration scaffold with native JS retargeting, data processing and projector math, not a complete reimplementation of the upstream neural networks. No model weights are included.

## Start on macOS

Requires Node.js 20+ (22 recommended). If you have Homebrew: `brew install node`. Unzip, open Terminal, navigate into the extracted folder, then:

```sh
npm install
npm start
```

Open http://127.0.0.1:5173. Do not open index.html directly with file://. `npm test` runs the dependency-free numerical and data tests. The server binds to loopback only. To change port, run `PORT=5174 npm start`.

### Offline walkthrough

1. Select Sample · walk or wave; Play and scrub. These are procedural demonstrations, not Kimodo outputs. The default mannequin is a rigid articulated preview, not a production skinned mesh.
2. Import a rigged GLB. Existing clips are listed. The first skin's bones are auto-mapped; adjust the SOMA dropdowns and export a bone map JSON. Unrigged assets may be previewed but cannot be retargeted.
3. Import a real upstream `.npz` master clip or JSON (see below). Select the newly retargeted animation, preview it, export animated GLB.
4. Pose Lab: stop playback, select a joint, edit XYZ Euler rotations, capture at 0 s, edit and capture at 1 s, Build pose clip. Export a pose JSON or animated GLB. Basic undo is per editing gesture/focus, not full history. Existing Pose Lab project source was not supplied in this ZIP; this is a new lightweight bridge with a joint/pose/keyframe interchange format.

## Connect Qwen

The console supports OpenAI-compatible `/chat/completions` and `/embeddings` endpoints. Configure an actual running provider before starting Node; example assumes an already configured local compatible service:

```sh
QWEN_BASE_URL=http://127.0.0.1:11434/v1 \
QWEN_CHAT_MODEL=qwen3:0.6b \
QWEN_EMBED_MODEL=Qwen/Qwen3-Embedding-0.6B \
npm start
```

The model names above are examples; use the exact IDs installed/served by your provider. A chat endpoint does not automatically provide embeddings, and a standard unadapted embedding model is not equivalent to the Kimodo adapter. For a remote provider, set `QWEN_API_KEY` in your environment (avoid committing it). Requests originate from the Node proxy; no API key is sent to the browser. Status labels report **configured**, not proof of connectivity. Send a console request to test.

### Actual adapter inference

The local projector reader handles `adapter.safetensors` keys `projector.net.*` and supports BF16/F16/F32. It implements last-token pooling (separate helper), L2 normalization, Linear → LayerNorm → GELU → Linear → LayerNorm → GELU → Linear (dropout disabled at inference). The JS projector can also load JSON exported by local projector-only training. Select Use local JS projector and explicitly confirm your Qwen embedding provider is serving the matching LoRA-adapted 1024-dimensional backbone. This option calls `/embeddings` then projects locally to 4096; it does NOT apply the LoRA matrices itself. Verify parity against the original Python encoder on fixed prompts before relying on the results.

## Kimodo model runtime contract

Start a separate model runtime implementing the following endpoints, then set `KIMODO_BASE_URL=http://127.0.0.1:8000` (example address; this application does not provide that service). Optional `KIMODO_API_KEY`. This abstraction permits a future JS/ONNX/WebGPU runtime or a temporary bridge to the original model. The server forwards only allowlisted routes and uses a five-minute request timeout. Running a model job requires a real backend; there are no fake generated embeddings or motion responses.

| Method + upstream route | Request | Response |
|---|---|---|
| GET /status | — | JSON runtime/model/device info |
| POST /encode | `{texts:["walk"],quant:"bf16"}` | `{embeddings:[[...4096 floats...]]}` |
| POST /motion | `{prompts:["walk"],num_frames:150,num_denoising_steps:50,seed:42,quant:"bf16",adapter:"ubaada/kimodo-qwen3-0.6b-adapter",model:"nvidia/Kimodo-SOMA-RP-v1.2",post_processing:false}` | clip object below or `{clip:...}` |
| POST /tokenize | `{prompts:[...],model:"llm2vec-teacher",max_length:512}` | `{lengths:[...]}` using exact teacher formatting/tokenizer |
| POST /teacher | `{prompts:[...],exact_padding:true}` | `{embeddings:[[...4096 floats...],...]}` |
| POST /train | `{stage:"lora_and_projector",epochs:3,batch_size:48,data_dir:"data"}` | JSON result/job ID |
| POST /evaluate | `{num_prompts:64,num_frames:120,num_steps:50,seed:42}` | JSON benchmark metrics |

Motion clip JSON schema (arrays can be flattened or nested row-major):

```text
soma_global_rots: [T, 77, 3, 3] rotation matrices, row-major
soma_root_pos:    [T, 3] root positions
soma_hip_y:       positive number
fps:              positive number (typically 30)
```

Original `.npz` format supports those same four numeric arrays (FP16/FP32/FP64 little-endian NPY); the optional Python pickled prompt is not read. The JS retargeter uses named and topology heuristics, A-to-T arm alignment, facing correction, hip height scaling, parent-local transforms and quaternion hemisphere continuity. It currently uses the first skin, and assumes ordinary humanoid hierarchy and sensible rest transforms. Complex multi-skin rigs, nonuniform scales, finger motion, unusual axes, and root-motion/foot sliding need dedicated fixtures and corrections. GLB export uses Three.js GLTFExporter, not the original raw binary accessor injection; animation-only export and round-trip preservation of arbitrary glTF extensions are future work.

## Training CLI ports

All commands run from the project directory. No Python required for the local operations below. Full dataset fetching and neural runtime are not bundled.

### 1. Corpus assembly

`npm run prepare-data -- --input=corpora.json --out-dir=data`

Example `corpora.json`:

```json
{"humanml_train":["A person walks."],"humanml_val":["A person jumps."],"motionx":["A person dances."],"coco":[{"caption1":"A person holds a cup.","caption2":"A cup on a table."}],"nli":[{"anchor":"A man is walking.","positive":"A man moves."}],"sharegpt4v":[],"wikipedia":[]}
```

Use local normalized exports of the six source datasets: HumanML3D with original val/test separation, Motion-X++, COCO captions, All-NLI, ShareGPT4V (`conversations` entries), Wikipedia (`text`). The JS script cleans, caps, deduplicates, splits and writes prompt text and summary JSON. It does not download Hugging Face datasets or extract PyTorch checkpoint weights; the seeded JS shuffle differs from Python's RNG and the local dataset adapters must be checked for corpus parity. Export frozen root/body projections separately into JSON `{root:{weight:[...],bias:[...]},body:{weight:[...],bias:[...]}}`, weights in PyTorch row-major [1024,4096] layout.

### 2. Teacher cache

`KIMODO_BASE_URL=http://127.0.0.1:8000 npm run teacher -- --data-dir=data --batch-size=64`

Exact-length batching, validation batch size 1, streaming NPY row writes, FP32 output instead of original FP16. Real teacher must serve LLM2Vec bidirectional Llama with both original adapters, mean pooling and original token formatting. A normal Llama chat endpoint is not an equivalent teacher. Validate cache before use; incomplete jobs may leave partial files.

### 3. Projector warmup

`npm run train -- --x=qwen_train.npy --y=data/teacher_train.fp32.npy --projections=projections.json --epochs=20 --batch-size=64 --out=projector.json`

TensorFlow.js implementation of projector-only warmup with normalized inputs, root/body projection loss, full-space MSE, cosine loss, gradient clipping, dropout, decoupled weight decay and cosine LR. It loads the arrays in memory and writes a large JSON weights file; start with a tiny dataset. This is not a byte-identical reproduction of PyTorch AdamW or the full original training. The actual full-size TensorFlow.js job has not been run here. Full LoRA training: `npm run train -- --stage=full --epochs=3 --batch-size=48` with compatible runtime configured. Native JS LoRA injection, optimizer/autodiff across Qwen, relational loss in co-training and adapter.safetensors export remain milestones.

### 4. Evaluation

`npm run evaluate -- --input=paired.json --out=metrics.json`

Input keys: `text_latents`, `llama_latents`, `qwen_latents` (equal-size arrays of paired TMR vectors), optional `qwen_joints`, `llama_joints` (matched arrays ending in xyz). Computes cosine similarities, MPJPE, R@1/5/10, median retrieval rank with deterministic tie order. For true end-to-end benchmark run `npm run evaluate -- --num-prompts=64` against the configured model runtime. TMR feature extraction is not implemented natively. Benchmark parity, units and tie behavior still require validation against upstream.

## Status and migration roadmap

- v0.1: Node dashboard, JS modules, API proxy, data and math tests, Three.js scene source, local projector and pose tools.
- v0.2: verify real GLB/NPZ fixtures, multi-rig mapping, axes/foot planting, animation-only export and reference Pose Lab integration.
- v0.3: native Qwen model loading and LoRA merge/injection, tokenizer/last-token parity, model cache.
- v0.4: Kimodo denoiser and diffusion scheduler port, skeleton forward kinematics, seeded regression fixtures.
- v0.5: compatible ONNX/WebGPU or native Node runtime, device/precision profiler, quantization comparison; do not equate ONNX int4 with bitsandbytes NF4 without testing.
- v0.6: full data ingestion, teacher parity, streaming projector training, LoRA co-training and safetensors export.
- v0.7: TMR native evaluation, 64-prompt and 4x4 quantization benchmark comparison.
- v0.8: production animation editor, foot locks, IK, weapon sockets, Pose Lab interchange and multiple clip library.
- v1.0: verified Python-free runtime and regression suite on target hardware.

## Verification in this delivery

Nine dependency-free Node tests passed, and all JS files passed Node syntax checks. The package registry was unreachable in the build environment, so the Three.js and TensorFlow.js dependencies could not be installed here. Browser rendering, GLB/NPZ retargeting integration, live model connections and actual TensorFlow.js training remain unverified. Install dependencies on your machine and use the walkthrough above. No claim of neural generation parity is made.
