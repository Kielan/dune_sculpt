# v1.5 cumulative upgrade guide

## Part 1: Workspace and media

`index.html` relocates the former right sidebar under `#viewport` as `#rigPanel`. Existing control IDs and animation handlers are preserved. Native `details` elements split transform, IK/alignment, locomotion, keyframes and mapping. `style.css` sets a near-black shell, neutral composer, two-column layout, viewport-local floating tools, dark/light variants and responsive sidebar. `workspace.js` owns scene-only/split/Qwen-focus states, persistence, sidebar and rig visibility, and drag-resize. The supplied vertical collapse icon is in `src/collapse_vertical_icon.svg` and served with SVG MIME type. The existing Three.js ResizeObserver adjusts the camera when dock dimensions change.

`reference_media.js`: local decode, uniform sample indices, GIF timestamps derived from decoded frame durations, bounded JPEG conversion, video seeking, and ordered contact sheets. File limits are applied before reading. The browser needs ImageDecoder support for GIF and native codec support for video. Upload uses original selected file order; two or more GIF/videos divide the frame budget. Frame timing is normalized to the requested animation duration; still-image sequences are spaced evenly. This is not lossless video input to Qwen.

`reference_ui.js`: reference state, thumbnails, editable text description, structured prompt, correction advice, local detection, frame selector, reference overlay and landmarks interchange. Text analysis sends JPEG contact sheets to `/api/qwen/vision` and uses the configured vision model. There is no request at attachment time. No persistent media storage. Qwen correction suggestions are not automatically executed.

## Part 2: Estimated motion and runtime

`landmarks.js` uses the optional browser MediaPipe Pose Landmarker model (CDN assets only after explicit confirmation). It produces 33 image and estimated world landmarks per detected pose, with confidence checks. World coordinates are hip-centered, not calibrated scene coordinates. Two actors are sorted by screen X; identities can swap when people cross. The overlay is canvas drawing, separate from the three.js renderer.

`pose_reconstruction.js` fits bone directions from the landmark pairs using mapped SOMA slots. It transforms source coordinates into Three.js (Y up, selectable depth sign and mirror), compares each mapped bone's current world direction with the reference direction, uses `Quaternion.setFromUnitVectors`, then converts the corrected world rotation into the parent's local frame. Unmapped/low-confidence/zero-length segments are skipped. It does not modify bone lengths or positions. No full SOMA77 hand/finger or facial reconstruction, root tracking or twist recovery. Existing `pose_lab.js` creates quaternion/position tracks from snapshots. `app.js` connects start/end and full-track reconstruction to the existing key editor and animation library. Preview two actors uses separate procedural rigs and a combined AnimationClip, not imported per-actor custom rigs or a learned choreography model.

`server.js` adds `POST /api/runtime/constrained-motion` → `POST $KIMODO_BASE_URL/constrained-motion`. Request shape:

```json
{"prompts":["A person performs a roll"],"num_frames":150,"num_denoising_steps":50,"seed":42,"model":"configured model","adapter":"configured adapter","reference":{"schema":"kimodo.landmark-constraints.v1","coordinateSystem":"mediapipe_world_hip_centered","fps":30,"track":[{"time":0,"points":[{"x":0,"y":0,"z":0,"visibility":0.9}]}],"options":{"mirror":false,"flipDepth":false}}}
```
The example abbreviates points; each real frame has 33. The provider must translate landmarks and times to genuine model-compatible constraints and return the same SOMA77 clip JSON used by `/motion` (global rotation matrices `[T,77,3,3]`, root positions `[T,3]`, hip height, fps). No constrained Kimodo solver is supplied by this branch. Missing endpoint errors are shown in the console.

## Milestone status

| Version | Delivered scope |
|---|---|
| v1.1a | Image attachment and vision proxy retained |
| v1.1b | Multi-image/GIF/video ordered contact sheets |
| v1.1c | Structured Qwen posture prompt (response not schema-enforced) |
| v1.1d | Optional 33-point local detector integration |
| v1.1e | Estimated world landmarks, not calibrated 3D reconstruction |
| v1.1f | Canvas skeleton overlay |
| v1.1g | Partial body-landmark-to-SOMA mapping and directional fitting |
| v1.1h | Scene image overlay opacity/scale/translation |
| v1.1i | Start/end estimated keyframe capture |
| v1.2 | Constraint payload/proxy only; native solver pending |
| v1.3 | Video sampling and approximate clip reconstruction |
| v1.4 | Advisory Qwen motion corrections, manually reviewed |
| v1.5 | Two-actor demo choreography preview and GLB export code |

## Local acceptance checklist

- Start server, open localhost in Chrome, import GLB and try Sample walk. Collapse/restore console and confirm renderer resizes, orbit/zoom stays usable, and timeline remains visible. Hide/restore sidebar and rig tools, try dropdown modes, resize dock, reload to verify persistence.
- Attach a GIF with visibly different first/last frames; inspect thumbnail order/timestamps; send analysis through configured Qwen VL. Attach MP4, test sampling and rejection of unsupported media; verify source is not transmitted until Analyze/Send. Check overlay, opacity and alignment controls.
- On a front-facing human image, detect 33 landmarks after model download. Inspect confidence/overlay, apply to rig, mirror/depth as needed, inspect elbows and knees, use IK to correct. Import/export landmark JSON. Use two or more frames for capture and playback. Export GLB and reimport in Blender/Three.js, verify tracks and rest pose.
- Test two actors, watch for identity swapping, export combined clip. Reimport and check both rigs animate. This uses fixed spacing, not observed absolute trajectories.
- If a compatible constrained endpoint exists, compare text-only and constrained output; verify adherence to target poses and model parity separately. No native generation or constraint guarantee implied.
- Run npm test after installation to execute the previously skipped Three.js tests. Review v1.0 documentation for the remaining model/training requirements.
