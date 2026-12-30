# Kimodo Motion Studio v1.6 — Rust-first backend conversion

## Scope
This is a source-level migration preview based on the actual v1.5 `server.js`, not a native Rust port of Qwen or Kimodo. Three.js, Pose Lab, browser GIF/video processing, MediaPipe, and JavaScript training utilities stay where they are. The original Node HTTP server is byte-for-byte unchanged. Rust becomes the default `npm start` command; there is no automatic failover (avoids accidentally sending a generation/training job twice). Node remains a deliberate manual rollback.

## Run on macOS
Install stable Rust with `rustup` (https://rustup.rs/) or Homebrew (`brew install rust`). Open a new terminal or source `$HOME/.cargo/env` if using rustup. Verify `cargo --version` and `rustc --version`. Node/npm are still needed for frontend dependencies and optional JS training; they are not required as HTTP server processes. In the extracted project root:

```sh
npm install
cargo check --manifest-path backend-rust/Cargo.toml
cargo test --manifest-path backend-rust/Cargo.toml
cargo build --manifest-path backend-rust/Cargo.toml
TEST_RUST=1 npm run test:contract
npm start
```
Open http://127.0.0.1:5173. Or run `./scripts/start-rust.sh` directly after installing frontend assets. For a moved prebuilt binary, set `STUDIO_ROOT` to the extracted project directory. Cargo will generate a lockfile on first resolution; commit it once the build is verified. No Cargo.lock is supplied because Cargo is unavailable in the creation environment.

Stop the server with Ctrl-C before starting `npm run start:node` (same port). `npm test` runs the JS suite and Node contract by default; it does not test Rust unless explicitly requested. Set `TEST_RUST=1 RUST_BINARY=backend-rust/target/release/kimodo-server npm run test:contract` to test a release binary. Use a separate port, e.g. `PORT=5174 npm run start:node`, if comparing concurrently.

## API compatibility map
| Browser route | Rust upstream path | Method |
|---|---|---|
| /api/config | local JSON | GET |
| /api/health | local health JSON (new) | GET |
| /api/qwen/chat | QWEN_BASE_URL/chat/completions | POST |
| /api/qwen/embed | QWEN_BASE_URL/embeddings | POST |
| /api/qwen/vision | QWEN_VISION_BASE_URL/chat/completions | POST |
| /api/runtime/status | KIMODO_BASE_URL/status | GET |
| /api/runtime/encode | KIMODO_BASE_URL/encode | POST |
| /api/runtime/motion | KIMODO_BASE_URL/motion | POST |
| /api/runtime/constrained-motion | KIMODO_BASE_URL/constrained-motion | POST |
| /api/runtime/tokenize | KIMODO_BASE_URL/tokenize | POST |
| /api/runtime/teacher | KIMODO_BASE_URL/teacher | POST |
| /api/runtime/train | KIMODO_BASE_URL/train | POST |
| /api/runtime/evaluate | KIMODO_BASE_URL/evaluate | POST |
| /api/local/qwen | LOCAL_QWEN_BRIDGE_URL/api/local/qwen | POST |

All request/response JSON interfaces are retained for normal successful calls. Rust intentionally differs for malformed requests: JSON-only POST, explicit 400/413/415, 502/504 gateway errors, a maximum of four concurrent provider requests (429 when busy), no redirects, 64 MiB upstream response cap and a 300-second request timeout. Long training should use job IDs, rather than increasing timeouts indefinitely. `/api/config` adds `backend` and `localQwenMode`; `/api/health` is liveness, not proof of model availability. Frontend displays Rust vs Node.js. No credentials are returned by configuration. Upstream JSON is trusted provider data, not sanitized for arbitrary secrets a provider may echo.

## Provider environment
`PORT` defaults to 5173. Rust listens on 127.0.0.1 only. Set `QWEN_BASE_URL`, `QWEN_API_KEY`, `QWEN_CHAT_MODEL`, `QWEN_EMBED_MODEL`, `QWEN_VISION_BASE_URL`, `QWEN_VISION_API_KEY`, `QWEN_VISION_MODEL`, `KIMODO_BASE_URL`, and `KIMODO_API_KEY` just as before. The vision endpoint falls back to the Qwen URL/key when unset, but requires a configured vision model. Use an actual installed model identifier. GIF/video remains decoded in the browser; the Rust server accepts ordered still-image sheets, validates PNG/JPEG/WebP data URLs and constructs the same vision chat payload. No file is written to disk by the upload route. Data goes to the configured vision provider only on submission. Use trusted providers; HTTPS for remote endpoints.

```sh
QWEN_BASE_URL=http://127.0.0.1:11434/v1 \
QWEN_VISION_BASE_URL=http://127.0.0.1:11434/v1 \
QWEN_VISION_MODEL=YOUR_INSTALLED_VISION_MODEL \
./scripts/start-rust.sh
```

### Optional legacy local ONNX bridge
`ENABLE_LOCAL_QWEN=1` belongs to the existing Node model loader. Rust does not pretend to run that model locally. To retain the old feature temporarily, install its optional package (`npm install @huggingface/transformers@3.6.0`), then use two terminals:

```sh
# terminal A (old local encoder only; don't use its UI)
PORT=5174 ENABLE_LOCAL_QWEN=1 npm run start:node
# terminal B (primary Rust server)
LOCAL_QWEN_BRIDGE_URL=http://127.0.0.1:5174 ./scripts/start-rust.sh
```
Rust forwards only `/api/local/qwen` to this bridge. The legacy Node server still exposes its other original routes on loopback; use a clean environment with remote provider variables unset for the worker. A future dedicated worker can implement this exact interface without Node. Rust does not auto-start the worker, does not silently fall back, and does not announce it as healthy merely because a URL is configured. Without the bridge the local route returns 503. `LOCAL_QWEN_BRIDGE_API_KEY` is optional for a future authenticated service.

## Conversion milestones
| Version | Target and acceptance |
|---|---|
| v1.6a | Axum/Tokio HTTP gateway, static serving and all routes; cargo check + contract parity |
| v1.6b | Integrate provider configuration and UI status; test vision and GIF storyboards on actual provider |
| v1.6c | Request validation, bounded concurrency, error handling and graceful shutdown; adversarial request tests |
| v1.7 | Asynchronous motion/training jobs, job IDs, cancellation, progress via SSE; preserve old synchronous routes |
| v1.7a | Project, asset and animation persistence using SQLite + local content-addressed files; schema migrations |
| v1.8 | Rust native Qwen embedding worker using candidate ONNX Runtime Rust binding or Candle; exact tokenizer, pooling, 1024D output parity |
| v1.8a | Safetensors MLP, LoRA loading/merge, 4096D projector parity; verify against reference fixtures |
| v1.8b | ARM64/macOS memory and precision benchmark; CPU baseline, investigate Core ML or Metal with supported runtime |
| v1.9 | Kimodo denoiser, scheduler and SOMA77 normalization/FK parity; actual checkpoint required |
| v1.9a | Rust NPZ and batch processing; keep Three.js authoring and GLB UI |
| v2.0 | Rust-only serving and inference runtime (if parity validated), Node as archived fallback; reproducible binary and documented weights |

For native Qwen, start with the same ONNX export already used by the optional JS model and compare tokenizer IDs, last-token pooling, normalization and numeric tolerance. Do not confuse base embeddings with LoRA-adapted embeddings. For Kimodo, get original model weights, skeleton/normalization assets and fixed seeds before porting network operations. Rust alone is not a guarantee of faster inference; benchmark CPU/GPU execution and cold-load time, RSS, token/embedding latency, concurrent requests and motion generation. Mac model runtime support depends on actual hardware, memory and model format; detect architecture using `uname -m`.

## Verification gates
- `cargo fmt --manifest-path backend-rust/Cargo.toml -- --check` after formatting; `cargo check` and `cargo test`.
- Run the shared contract against both backends (mock upstream); verify all routes, error codes, credentials, MIME and static files.
- In browser: load GLB and NPZ, preview rig controls, play/export, collapse console, upload GIF and request vision, inspect embeddings and request motion.
- Verify native inference against reference embeddings and motion tensors before enabling by default.
- Node remains fallback until the first three gates pass on the user's machine.

## Status
Actual source changes: Rust gateway, route table, vision transformer, restricted static server, status and launcher, shared contract test. Existing Node server and all animation/runtime modules retained. Node tests pass 20, fail 0, skip 2 (missing browser dependencies); Rust compilation and Rust HTTP test not run because Cargo/rustc are unavailable. Model weights not supplied. No measured performance advantage yet. Keep the original v1.5 ZIP until validated.
