# Kimodo Motion Studio — Part I: Animation Studio

**Target:** v0.1a–v0.2c, v0.8–v0.9; cumulative v1.0 integration preview.

This branch upgrades the existing JavaScript project without requiring any AI model. The source remains ES modules and Three.js r170. Changes are present in the delivered folder, not instructions to apply to an unchanged build. Browser runtime and real character validation are still required.

## 1. Start and verify

From the extracted folder on macOS:

```sh
node --version             # Node 20+; 22 recommended
npm install
npm test
npm start
```

Open http://127.0.0.1:5173. The server binds only to loopback. Do not open the HTML via file://. Keep your v0.1 folder as a separate backup. The preview's dark and light appearance uses neutral backgrounds and the green accent from the original dashboard. The user controls the theme via the top bar.

## 2. Changed file map

| File | Change |
|---|---|
| `index.html` | Pose inspector, transform modes, calibration, foot IK, timeline edits, export controls |
| `style.css` | Reference image area, embedding inspector, larger console, scrollable panels |
| `src/app.js` | Event bindings, character lifecycle, selected-joint gizmo, import/export, undo/redo, corrections |
| `src/animation_tools.js` | New editor algorithms: baking, CCD IK, angle limit, T-pose, root/foot correction, legacy bridge |
| `src/kimodo_glb.js` | Retained SOMA77 source mapping and GLB import/export from v0.1 |
| `src/pose_lab.js` | Retained demo rig, procedural clips, pose snapshots and clip builder |
| `test/three.test.js` | New optional Three.js mannequin, playback, mapping and retarget smoke test |

The v0.1 data contract remains intact: NPZ with `soma_global_rots` [T,77,3,3], `soma_root_pos` [T,3], `soma_hip_y` scalar and `fps`; equivalent JSON is accepted. Output is a Three.js AnimationClip with a hips position track and mapped local quaternion tracks.

## 3. v0.1a — GLB loading and playback

Start with the procedural walk or wave, then import an actual rigged GLB. Existing clips appear in the left library. Test play/pause, loop, speed, scrub, reset, frame and skeleton overlay. GLB export stores the selected rig with animation clips. The first skin is the source of the bone list, so outfits with several independent skeletons need further consolidation.

The included Node test instantiates the mannequin, runs the animation mixer and creates a 77-joint identity-rotation fixture with two frames. It expects 22 mapped bones and 23 tracks (one root position plus 22 quaternion tracks). It is skipped when Three.js/fflate are not installed. The default mannequin is made of rigid geometry parented to bones; it is not a production skinned model.

**Acceptance:** test a known character with an embedded clip; export and reimport; compare frame 0, midpoint and last frame. Confirm skin weights and materials remain unchanged, all joint quaternions finite, no mirrored left/right arms, and duration matches within one frame. For a real SOMA fixture use a motion exported from upstream, not the synthetic identity fixture.

## 4. v0.1b / v0.8 — Corsair-Knight Pose Lab bridge

The earlier `v0.8.5.8_juke_roll_timeline_editing.html` exposes a native correction layer keyed by clip and bone, local rotation delta in degrees, and local translation delta in centimeters. This build reuses that *interchange convention*. It does not embed the entire legacy app, its Wayfarer rig, weapons, roll orbital controls, or locomotion-specific procedural logic.

Example correction JSON:

```json
{
  "fps": 30,
  "interpolation": "smooth",
  "clips": {
    "run_sword": {
      "mixamorig:LeftArm": [
        {"t": 0, "r": [0, 0, 0], "p": [0, 0, 0]},
        {"t": 0.4, "r": [5, -12, 0], "p": [0, 1, 0]}
      ]
    }
  }
}
```

Load the matching base character and clip, then choose **Import Corsair correction JSON**. Select the clip name when asked. At least one exact bone name must match; the bake samples the base and multiplies its local quaternion by the interpolated correction, and adds position offsets scaled by 0.01. It creates a separate clip rather than modifying the source. Interpolation is step, linear quaternion slerp, or eased slerp. It assumes the source Euler order XYZ and original rig units; verify against the source app. `rollTimeline`, weapon pseudo-joints and exact orbit/IK layer semantics are not converted. Avoid using an arbitrary rig with similarly named but differently oriented bones without calibration.

Next full integration: extract clip registry, pose schema validators, roll phase and source frame mapping into shared pure modules. Migrate the exact native-sampling code, with regression fixtures from the original editor. Implement non-destructive correction layers and per-layer toggles rather than always baking. Add weapon socket tracks as independent bindings and named animation events for slash impacts, dodge start/end, draw and holster.

## 5. v0.1c — interactive skeleton and transform gizmos

Double-click near a bone in the viewport to select it, or use the Selected joint dropdown. **Gizmo on/off** attaches Three.js TransformControls; choose Rotate or Translate. Orbit controls disable during dragging. Local-space changes affect the current bone; no skin weights are rewritten. The existing Euler sliders remain available.

Implementation sketch from `src/app.js`:

```js
const gizmo = new TransformControls(camera, renderer.domElement);
gizmo.setSpace('local');
scene.add(gizmo.getHelper());
gizmo.attach(selectedBone());
```

Pose capture stores position/quaternion per bone. The undo stack snapshots before editing gestures; Redo restores a prior pose. History is pose-only: clip deletion, timeline changes and mapping edits are not included in this history. Avoid changing bone lengths through translation unless intentional. Before committing, compare a rest pose and the corrected pose and inspect the skinned surface, not just bone markers.

## 6. v0.2 / v0.2a — SOMA retargeting and calibration

Existing name aliases recognize Mixamo-style names and common humanoid rigs. A topology fallback attempts spine, leg and arm chains. The mapping inspector allows manual correction, and JSON import/export persists mappings. This is a humanoid subset of SOMA77, not complete hand/facial/foot mapping. Do not accept automatic mapping solely because it has many matches.

Calibration workflow:

1. Import the target in its actual rest pose; save the bone mapping.
2. Stop animation and click **Preview T-pose**. The tool aligns mapped upper/forearm vectors with world ±X; it is a heuristic and assumes Y-up.
3. Manually adjust shoulder, wrist and spine alignment as needed. Click **Use current pose for retargeting**. This saves a calibration snapshot in memory; it does not rewrite inverse bind matrices. Reset returns to original rest transforms.
4. Import a SOMA clip. The original retargeter uses target world orientations, arm alignment corrections and parent-inverse quaternions to convert to local tracks. It scales root translation using target and source hip heights.
5. Inspect front, side, and rear poses. Verify that the right-hand limb is actually the right-hand limb.

Further work for production: extract source SOMA77 parents and reference offsets from actual model assets; compare against Python reference retargets; solve per-joint axis frames rather than assuming arms on X; use explicit source/target scale and facing settings; add finger/toe mapping and quaternion continuity tests. Calibration is not persistent across asset reload yet.

## 7. v0.2b — root motion and foot planting

**Bake in-place motion** resamples the clip at 30 Hz and fixes horizontal local hips position to its first sample while preserving vertical motion. **Bake foot planting (heuristic)** detects slow, low ankle pivots and holds the first contact target with two-link CCD. It creates a new clip. The default velocity threshold is 0.18 scene units/second and height threshold is 0.08 scene units above the rest ankle level. This is not sole-aware contact detection, and units may need adjustment for non-meter assets.

The new clip contains position and quaternion tracks on the bone hierarchy. The original remains available for A/B comparison. A dedicated locomotion pipeline should identify actual support phases, enforce pole vectors, preserve ankle orientation and toe roll, blend entry/exit contacts, compensate hips vertically, and handle stairs, crouches and airborne moves. In-place conversion needs to retain a separate root-motion curve for gameplay movement; this version creates the in-place clip only.

Measure before/after: foot horizontal drift while planted, hip height discontinuities, target residual, leg length changes, toe/sole penetration, and contact duration. No visual acceptance or numerical drift improvement is claimed without real source clips.

## 8. v0.2c — IK and joint constraints

Enter world target XYZ, select a wrist or ankle, then click **Solve selected end joint**. The CCD solver uses two ancestor bones by default, a bounded rotation step, and reports residual distance in scene units. Select any bone and use **Apply selected joint limit** to clamp its rest-relative quaternion angular distance to a user-entered degree limit. This is a spherical cone approximation, not a complete anatomical hinge/twist model. It is not automatically enforced in all IK or animation evaluations.

Production improvement: explicit elbow/knee hinge axes, swing/twist decomposition, pole target control, per-character limits, two-bone analytic IK and unreachable-target diagnostics. Verify orientation with the actual shoulder and knee rest axes. A small end-point residual does not guarantee a natural pose.

## 9. v0.8 — keyframe and timeline editing

Set keyframe time, edit joints, then Capture pose keyframe. Add two or more keys, then Build pose clip. Keyframes use seconds with the default frame interpretation at 30 FPS. `Insert gap` shifts keys at/after the start frame by the specified duration. `Ripple delete` removes keys in the half-open range and shifts later keys back. These actions edit the authored keys, not the active imported GLB source tracks. Existing corrections are baked in a separate clip; there is no full multi-track NLE, timeline undo, or legacy roll frame hold yet.

Next: explicit source and output time maps, hold insertion, exact range trimming by interpolation at cut boundaries, multi-select keys, undoable transactions, playback markers, root path curve, and clip blending. Store immutable source clips and operations as versioned project JSON, then regenerate derived tracks.

## 10. v0.9 — animation library and batch GLB export

Choose **Batch GLB + manifest ZIP**. It writes one GLB per clip with the current character and an ordered manifest containing filename, clip name, duration and track count. The UI also retains the combined animated GLB export. Both require a real Three.js browser session; neither was exercised here due to unavailable dependencies.

Suggested naming convention for game integration: `idle`, `walk_forward`, `run_forward`, `strafe_l`, `strafe_r`, `roll_l`, `roll_r`, `slash_01`, `slash_02`, `slash_03`, `draw`, `holster`. Keep FPS, root-motion policy and rig revision alongside each clip. Use the manifest to build the gameplay state registry. Animation blending, IK and combat hitboxes should remain distinct responsibilities.

## 11. Acceptance matrix

| Test | Expected |
|---|---|
| Import a rigged GLB | Character visible, correct bone count, no stretching |
| Playback / scrub | No NaNs, no sudden pose reset mid-clip |
| Transform gizmo | Correct selected joint and local axes |
| T-pose calibration | Source arms/legs oriented correctly without modifying bind matrices |
| Retarget NPZ | Correct side mapping, floor and motion scale |
| Foot correction | Compare drift/penetration to unmodified clip |
| IK limit | Reachable targets converge; no unnatural bend accepted |
| Legacy correction import | Matching base clip plus expected offsets; no duplicate application |
| Ripple timeline | Authored keys shift by exact frame duration |
| Export / reimport | Correct animations, mesh, materials, skeleton, duration |

The supplied build has syntax checks and dependency-free tests. The optional Three.js test is skipped in the build environment because npm registry DNS fails. Run the real-character and browser tests before assigning a production v1.0 tag.
