# Kimodo Motion Studio — Part II: AI runtime, vision, training and evaluation

**Target:** v0.3–v0.7, v1.0 integration preview. This guide distinguishes working JS utilities from model-specific work that is not yet validated or implemented. There are no pretrained weights in the supplied ZIP or this build.

## 1. Architecture and file responsibilities

| File | Role |
|---|---|
| `server.js` | Loopback HTTP static server and allowlisted model proxies; optional local encoder route |
| `src/vision.js` | Vision prompt instructions, image payload validation, OpenAI-compatible messages |
| `src/kimodo_qwen_encoder.js` | Existing tokenizer-pooling helper, FP16/BF16/F32 safetensors read, projector |
| `runtime/qwen.js` | Optional Transformers.js base Qwen ONNX inference, token IDs, timings, vector metrics |
| `runtime/model_math.js` | LoRA merge math, safetensors writer, cosine/RMSE, embedding summary, quantization experiment |
| `runtime/diffusion.js` | Generic seeded reference DDIM epsilon scheduler and configurable skeleton FK |
| `runtime/onnx_denoiser.js` | Experimental loader for a compatible exported graph, not a full Kimodo model |
| `train/acquire.js` | Opt-in paginated HF dataset-server acquisition |
| `train/embedding_cache.js` | Local base Qwen embeddings → NumPy-compatible .npy |
| `train/prepare_data.js` | Original JS normalized corpus preparation and splits |
| `train/precompute_teacher.js` | Original JS exact-length bucketed teacher cache using runtime |
| `train/train.js` | Existing TensorFlow.js projector-only optimizer, remote full LoRA request |
| `train/export_adapter.js` | Projector JSON → FP32 safetensors |
| `train/merge_lora.js` | Explicit matrix-map LoRA merging CLI |
| `train/evaluate.js` | TMR latent comparison, retrieval and MPJPE metrics from supplied latent/joint arrays |

The original adapter uses Qwen3-Embedding-0.6B (1024D), learned projector (1024→2048→2048→4096, LayerNorm/GELU), and Kimodo SOMA-RP. Original inference truncation defaults to 256 tokens. Training uses 192 tokens for Qwen batches, 256 for validation, and rank-32 LoRA with alpha 64, dropout 0.05 and target modules q/k/v/o/gate/up/down projections. The teacher is LLM2Vec, not Qwen VL. Reference original commit: `9d78389a1478e1e622adf80adf9448e449cb5973`.

## 2. Image uploading — Qwen vision console

The image input intentionally uses a separate vision provider and model ID. A text-only embedding model cannot directly interpret image pixels. Qwen3-VL supports image/text reasoning. The OpenAI-compatible wire format below is supported by compatible serving software, not necessarily every raw Qwen endpoint.

Start the normal application after installing dependencies. For a local service already running on port 11434 (example):

```sh
QWEN_BASE_URL=http://127.0.0.1:11434/v1 \
QWEN_CHAT_MODEL=YOUR_TEXT_MODEL_ID \
QWEN_EMBED_MODEL=YOUR_EMBEDDING_MODEL_ID \
QWEN_VISION_BASE_URL=http://127.0.0.1:11434/v1 \
QWEN_VISION_MODEL=YOUR_VISION_MODEL_ID \
npm start
```

Replace the IDs with ones actually installed in the provider. Vision can use a different local or remote base URL. `QWEN_VISION_API_KEY` overrides the general `QWEN_API_KEY`. Credentials are environment variables on the Node side. Do not put keys in frontend source. The app currently expects an OpenAI-compatible `/chat/completions` vision route, so adapt any provider that uses a different schema.

Workflow: attach up to four PNG, JPEG or WebP references → preview attachments → type instructions in the console or leave the motion prompt as the instruction → **Analyze reference with Qwen VL** → review the returned text → edit it → **Use edited description as motion prompt** → Generate Kimodo motion (requires actual motion runtime). Remove images clears the browser attachment state and result. Image files are sent only on Analyze. An external provider may retain them according to its policy; no image is automatically sent to the motion generator.

The browser encodes files with FileReader, checks MIME and size (10 MB each, 16 MB combined), and sends JSON to the server. The server validates the data URL structure and combined length and reconstructs the model request. Example:

```js
{
  model: visionModel,
  stream: false,
  messages: [{ role: 'user', content: [
    { type: 'text', text: 'Describe visible pose and suggest motion.' },
    { type: 'image_url', image_url: { url: imageDataURL } }
  ] }]
}
```

The MIME/base64 validation is not a complete image decoder or malware scanner. Requests are capped at the server, and external URLs from the UI are not accepted. The app keeps files in memory for the current page, not persistent storage. For a production remote deployment add authentication, stricter image decode and rate limits; this preview is loopback only.

The model is instructed to distinguish the observed posture from inferred animation. No automatic pixel-to-SOMA pose or joint reconstruction is implemented. For actual image-conditioned motion, add a dedicated 2D/3D pose estimation stage with confidence scores, camera geometry and SMPL/SOMA fitting, then condition an appropriate model on pose constraints. Multi-image storyboards or video can reduce ambiguity but do not automatically yield ground-truth 3D.

## 3. v0.3 / v0.3a — local JavaScript Qwen encoder

The optional local provider uses a public ONNX conversion of the **base** Qwen3 embedding model through Transformers.js. It is JavaScript orchestration of a native ONNX runtime, not a handwritten Qwen transformer. Model weights download only after explicitly requesting local inference. Install the optional dependency separately:

```sh
npm install @huggingface/transformers@3.6.0
ENABLE_LOCAL_QWEN=1 npm start
```

Select **Local Qwen ONNX (base)** in the debug console, choose q8 or fp16 (bf16 UI maps to fp32 for this provider), enter a prompt, and Send. The q4 selection is experimental and requires a matching artifact; supported files depend on the model repo. The default model is `onnx-community/Qwen3-Embedding-0.6B-ONNX`. Use `LOCAL_QWEN_MODEL` to override with a compatible local directory or repository, and `LOCAL_QWEN_DEVICE` (default CPU) to choose a supported Node execution device. Some variants may not be supported on your host. The Node service caches one dtype at a time and serializes requests. Changing dtype reloads the pipeline. Expect a substantial initial download, depending on the selected precision.

The base pipeline uses last-token pooling, normalization, and 256-token truncation options. It reports token IDs from a separate tokenizer call, embedding length, loading and inference times, and base-model identity. Confirm that tokenizer truncation and pipeline behavior match the original in actual parity tests. Do not treat `adapted:false` outputs as Kimodo 4096D conditions. The original training uses different token limits; for a faithful training cache explicitly match the source training settings in a later revision.

Reference JSON:

```json
{"embedding": [0.1, 0.2], "tokens": [123, 456]}
```

Use a full 1024-element reference generated using the same model revision, prompt and pooling. Attach via Embedding lab → Load reference JSON. The local request compares token IDs exactly, plus cosine similarity, RMSE and max absolute error. For a 4096D adapted endpoint, compare an adapted 4096D fixture instead; do not compare across dimensions. The shown toy JSON is only schema illustration. Record model revision, tokenizer revision, padding/truncation behavior and dtype in your reference dataset. Proposed initial acceptance for same FP32 model: exact token IDs, cosine ≥0.9999, max absolute error and RMSE documented; thresholds are targets, not measured parity results. Include blank text, punctuation, long prompts, non-English text, and padding orientations. The original adapter returns zero for blank text, whereas the base provider rejects blank input.

## 4. v0.3b — LoRA loader and merge

The safetensors reader supports float32, float16 and bfloat16. The new merge code implements W' = W + (alpha/r) BA for an explicitly mapped linear layer, including transpose for fan-in/fan-out weight storage. It does not discover architecture automatically, handle quantized bitsandbytes tensors, or create a runnable ONNX graph by itself.

```json
[
  {
    "weight": "model.layers.0.self_attn.q_proj.weight",
    "A": "example.q_proj.lora_A.weight",
    "B": "example.q_proj.lora_B.weight",
    "alpha": 64
  }
]
```

These names are illustrative. Inspect actual checkpoint keys, PEFT config, target modules and rank; map every intended layer exactly. For sharded base checkpoints, build a shard-aware conversion process first. Use:

```sh
npm run merge-lora -- --base=base.safetensors --adapter=adapter.safetensors --map=merge-map.json --out=merged.safetensors
```

The CLI loads full float tensors into memory and is not suitable for arbitrary giant shards on a low-memory Mac. It writes FP32, increasing disk and memory use. Next: export the merged model to ONNX (or implement Qwen transformer layers directly), set the tokenizer and config to the same revision, validate adapted hidden states, and only then connect the projector. If using a pre-exported adapted ONNX model, add an explicit model provenance flag and validate it; the local route presently labels every output base-only.

The existing `QwenKimodoEncoder` can consume a *verified* adapted 1024D embedding provider plus matching projector. Load projector safetensors in the UI, tick Use local JS projector and confirm the provider matches LoRA. The confirmation is manual; it is not proof of parity. The adapted encoder returns `[B,1,4096]` and sequence lengths. Do not route a normal Qwen chat response into this tensor pipeline.

## 5. v0.3c — embedding/projector visualization

The Embedding lab shows the RMS magnitude in 32 contiguous index bins, dimension, norm, min/max, token and timing/parity results when available. Export latest embedding to JSON. A histogram is useful to find dead/nonfinite outputs and compare distributions, but it cannot prove semantic motion quality. Quantization estimates in the local response simulate symmetric 4-bit and 8-bit quantization of the output vector alone, not model weight quantization or measured GPU speed.

## 6. v0.4–v0.4c — native Kimodo diffusion migration

The original adapter repository calls Kimodo as an external model; it does not include the full Kimodo denoiser implementation, weight files, motion representation statistics, SOMA rest offsets or scheduler. The delivered native JS utilities are generic and do not yet replace the real model.

`runtime/diffusion.js` implements a reference epsilon-prediction DDIM step: derive x0 from x_t and epsilon, then compute the preceding noise level. It includes cumulative alpha products and seeded Gaussian noise. The included deterministic PRNG is not PyTorch's RNG, and schedule/model prediction type must be matched to upstream before real generation. `forwardKinematics(parents, offsets, localQuats, root)` accepts parent-before-child order and xyzw quaternions; use actual SOMA77 hierarchy and offsets, not guessed human proportions.

`runtime/onnx_denoiser.js` can load a graph with explicitly named x, timestep and condition inputs and epsilon output. Optional package: `npm install onnxruntime-node`. The experimental manifest uses `prediction: 'epsilon'`, `scheduler: 'ddim-reference'`, `inputs: {x, t, condition}` and `output`. It is a library module, not the dashboard motion route. It expects tensor shapes and timestep dtype to match the exported graph. No compatible graph or full motion decoder is bundled.

Implementation sequence to finish the actual port:

1. Obtain official Kimodo source/checkpoints and model assets under their terms. Pin revisions; record exact model configuration, denoiser blocks, condition masks and motion feature representation.
2. Trace upstream scheduler, timesteps, prediction type, guidance, normalization, padding/masks, constraints and post-processing. Export an ONNX graph for the denoiser with a known test shape. Include the exact conditioning and time inputs, not only the simplified reference signature.
3. Capture Python reference fixtures once (or receive them from upstream) including identical initial noise tensors, one denoise step, full trajectory, final feature output and decoded SOMA global rotations/root position. A shared seed alone does not imply shared noise across runtimes.
4. Implement matching JS scheduler and decoder, undo feature normalization, apply actual SOMA FK and motion conventions. Verify shapes and finiteness at each boundary. Preserve the original model's semantics rather than substituting a different scheduler.
5. Run one-step and full-sequence parity checks; compare raw features, world joints and rotations, then semantic TMR metrics. Wire the verified runtime to the dashboard `/api/runtime/motion` endpoint. Return the existing SOMA JSON contract.
6. Implement actual job cancellation, progress streaming and memory release in a separate worker/process to avoid blocking the Node HTTP loop. The preview still uses a five-minute upstream timeout and no progress stream.

Until then start a compatible runtime implementing the original contract and set `KIMODO_BASE_URL=http://127.0.0.1:8000` (example). `POST /motion` must return `{clip: {soma_global_rots, soma_root_pos, soma_hip_y, fps}}` or the clip object itself. The dashboard sends prompts, number of frames/steps, seed, quantization, adapter, model and post_processing=false. `POST /encode` returns `{embeddings: [[4096 numbers], ...]}`. Existing status, teacher, training and evaluate endpoints remain as in v0.1. A generic Ollama endpoint alone will not generate Kimodo motion.

## 7. v0.5–v0.5b — ONNX, WebGPU and Apple Silicon

The Runtime contract tab has **Probe browser compute** to query WebGL availability, WebGPU adapter, shader-f16 and logical threads. Device memory reporting is optional and may be absent on Safari. This does not benchmark or guarantee an available acceleration path for every operator. ONNX Runtime Web supports browser WebGPU and WASM options; the Node loader currently uses CPU for portability. Add the WebGPU runtime as an explicit alternate provider once the graph is verified. Keep render and inference work separate, avoid moving large tensors between CPU/GPU each denoise step, and provide CPU fallback. Do not assume your MacBook has CUDA.

Benchmark matrix on the actual machine: FP32 baseline, FP16 where supported, q8, q4 where model files exist. Record model revision, backend, dtype, RAM peak, initial load time, median/p95 warm inference, embedding cosine, one-step motion parity, and motion quality. Try a short clip first (e.g. 60 frames). Record failures instead of silently swapping dtype. For Mac hardware, investigate native CoreML/Metal-compatible runtimes only after checking support for the exact graph/operators; no measured Apple Silicon speedup is included.

## 8. v0.6a — dataset acquisition and preparation

The original project names HumanML3D, Motion-X++, COCO captions, NLI, ShareGPT4V and Wikipedia as sources. The included optional acquisition CLI uses HF dataset-server rows and paginates explicit config/split. You must check each dataset's license, access terms, configs, splits and row schema. It does not automatically reconcile all six datasets or download full gated corpora. Use `HF_TOKEN` for permitted gated access. Example (replace config/split with verified values):

```sh
npm run acquire -- --dataset=owner/name --config=default --split=train --limit=100 --out=data/rows.json
```

Normalize acquired rows into the existing `corpora.json` structure: `humanml_train`/`humanml_val` arrays of caption strings, `motionx` caption strings, `coco` objects with caption1/caption2, `nli` with anchor/positive, `sharegpt4v` conversation records, `wikipedia` with text. The normalized corpus preparation performs deterministic shuffles, deduplication and held-out validation filtering. Exact source split/size parity must be audited with the full corpora. No bulk downloads are initiated at startup.

```sh
npm run prepare-data -- --input=corpora.json --out-dir=data
```

## 9. v0.6b — teacher and base embedding caches

The teacher cache implementation groups by exact token length, writes float32 [N,4096] in original prompt order, and uses validation batch size 1. It calls a real teacher runtime for `tokenize` and `teacher`; no teacher weights are supplied. With a compatible service configured:

```sh
KIMODO_BASE_URL=http://127.0.0.1:8000 npm run teacher -- --data-dir=data --batch-size=64
```

Node optional base Qwen cache writer:

```sh
npm run cache-base -- --input=data/train_prompts.txt --out=data/qwen_base.npy --dtype=q8
```

The base cache uses 256-token inference; original training uses 192. Exact original cache parity is pending. The CLI refuses to overwrite an existing file, so remove or rename incomplete outputs after failure. For large runs add resumable manifests, model revision metadata and per-row checksum. The existing teacher writer does not provide atomic or resumable cache guarantees. Keep both cache matrices in identical row order and confirm counts before training.

## 10. v0.6 / v0.6c — projector and full LoRA training

The retained TensorFlow.js local optimizer is **projector-only**. It uses frozen Qwen embeddings and teacher vectors and needs the original root/body projection matrices in `projections.json` (see README). Training uses MSE, cosine objective, projected feature losses, gradient clipping and cosine LR schedule. No local backpropagation through Qwen is implemented. Confirm tensor orientation and initial values against the Python source. A small CPU training run is preferable before full corpora.

```sh
npm run train -- --x=data/qwen_base.npy --y=data/teacher_train.fp32.npy --projections=projections.json --epochs=1 --batch-size=4 --out=projector.json
```

Full LoRA + projector co-training remains a runtime delegation, not a native implementation:

```sh
KIMODO_BASE_URL=http://127.0.0.1:8000 npm run train -- --stage=full --epochs=3 --batch-size=48
```

To migrate it completely, choose a JS-capable differentiable backend, implement differentiable Qwen attention/MLP with frozen backbone and trainable A/B matrices, retain tokenizer and last-token pooling, add dropout/training mode, optimize both parameter groups, and compare gradients and one optimizer step against the source. For memory-limited hardware use small microbatches and gradient accumulation. Current Transformers.js/ONNX inference alone does not provide this full autograd pipeline. Do not claim training parity until validation losses and retrieval metrics are reproduced.

## 11. v0.6d — safetensors export

```sh
npm run export-adapter -- --input=projector.json --out=projector.safetensors
```

Writes padded safetensors JSON header and little-endian FP32 values with `projector.` key prefix. Roundtrip unit test passed. This is a projector checkpoint, not a complete PEFT adapter bundle: LoRA weights, configuration, model revision and exact model graph must accompany a fully adapted release.

## 12. v0.7 — TMR evaluation and text-to-motion parity

```sh
npm run evaluate -- --input=paired_latents.json --out=benchmark.json
```

Input schema: `text_latents`, `llama_latents`, `qwen_latents` as equal-size arrays of vectors, optional `qwen_joints`/`llama_joints` as paired joint positions. Produces mean TMR text-to-motion cosine for each, motion-to-motion similarity, same-seed MPJPE when joint arrays exist, R@1/5/10 and median rank. This calculates metrics from supplied embeddings; it does not load the TMR model itself. The remote evaluate route can delegate model execution. Real benchmark requires same prompts/seed/noise, clips, preprocessing and TMR encoder as reference. Record dataset version and compute backend. Same-seed joint differences quantify output differences but do not alone establish semantic quality. Use paired model-independent tests, reference source comparisons and visual reviews.

## 13. v1.0 release gates

- Application launches on actual Mac, imports/exports a rigged GLB and retargets an upstream SOMA clip; no render errors.
- Vision provider accepts actual images; result can be reviewed and used without silently submitting images elsewhere.
- Base Qwen tokenizer/embedding reference parity is measured; full LoRA-adapted encoder and projector parity are measured independently.
- Exact Kimodo denoiser, scheduler, decoder, normalization and SOMA77 assets are implemented in the chosen runtime and compared with reference outputs.
- Full local teacher/TMR/LoRA training paths work without Python if standalone training is a required release condition. A Python-free inference/editor release is a different milestone from a complete Python-free training release.
- Precision and performance are benchmarked on the actual target device.
- No mock or procedural output is labeled AI-generated. Missing models fail explicitly.

Current deliverable is an integration preview, not a verified standalone v1.0. npm registry DNS failed in the build environment; optional neural models and Three.js could not be installed. 16 tests passed, 1 optional Three.js smoke test skipped. The HTTP test uses a mock vision provider and does not prove actual Qwen VL inference. See TEST_RESULTS.txt.

## References

- Original adapter: https://github.com/ubaada/kimodo-qwen-adapter (uploaded snapshot)
- Qwen3-VL: https://github.com/QwenLM/Qwen3-VL
- Qwen embedding ONNX example and pooling: https://huggingface.co/onnx-community/Qwen3-Embedding-0.6B-ONNX
- ONNX Runtime Web: https://onnxruntime.ai/docs/tutorials/web/
- WebGPU: https://onnxruntime.ai/docs/tutorials/web/ep-webgpu.html
