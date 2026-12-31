# Connecting UIs to `SE-Core`

`SE-Core` exposes **one unified zero-dependency protocol** across every UI technology:

| UI Stack | Recommended Bridge | Entry Point |
|---|---|---|
| **Tauri (React/Vue/Svelte/Solid)** | In-process Rust `SessionHost` or `subtool serve` sidecar | `subcore::SessionHost` + `bindings/typescript/subcore-client.ts` |
| **Electron / Node / VS Code / Neovim** | Long-lived subprocess IPC (newline-delimited JSON-RPC 2.0) | `subtool serve` |
| **C / C++ / Qt / C# (WPF, Avalonia, WinUI) / Swift / Go / Flutter** | Native C ABI shared or static library | `crates/subffi` + `crates/subffi/include/subcore.h` |
| **Python (PyQt, Gradio, Streamlit, Whisper)** | `ctypes` (`libsubffi.so` / `subffi.dll`) or `subprocess` (`subtool serve`) | `subcore_session_rpc` or `subtool serve` |
| **Web / Browser / WebAssembly** | Compile `subcore` to `wasm32` and wrap `SessionHost::handle_json` | `subcore::bridge::SessionHost` |

All timestamps crossing the JSON-RPC wire are **exact signed `i64` microseconds** (`start_us`, `end_us`).

---

## 1. Tauri (Rust backend + React/TypeScript frontend)

```rust
use std::sync::Mutex;
use subcore::SessionHost;

struct EngineState(Mutex<SessionHost>);

#[tauri::command]
fn subcore_rpc(state: tauri::State<'_, EngineState>, request: String) -> String {
    state.0.lock().unwrap().handle_json(&request)
}
```

Frontend:

```ts
import { invoke } from "@tauri-apps/api/core";
import { SubcoreClient } from "./bindings/typescript/subcore-client";

const client = new SubcoreClient((req) => invoke<string>("subcore_rpc", { request: req }));
const doc = await client.openText(srtContent);
const fixes = await client.previewFixes(doc.doc_id, { rules: ["all"] });
```

---

## 2. Electron / Node.js (`subtool serve`)

```ts
import { spawn } from "node:child_process";
import readline from "node:readline";
import { SubcoreClient } from "./bindings/typescript/subcore-client";

const proc = spawn("subtool", ["serve"]);
const rl = readline.createInterface({ input: proc.stdout });
const pending: Array<(line: string) => void> = [];
rl.on("line", (line) => pending.shift()?.(line));

const client = new SubcoreClient((req) => new Promise((resolve) => {
  pending.push(resolve);
  proc.stdin.write(req + "\n");
}));

console.log(await client.engineInfo());
```

---

## 3. Python (`ctypes` with `libsubffi`)

```python
import ctypes, json

lib = ctypes.CDLL("./target/release/libsubffi.so")  # or subffi.dll on Windows
lib.subcore_session_new.restype = ctypes.c_void_p
lib.subcore_session_free.argtypes = [ctypes.c_void_p]
lib.subcore_session_rpc.argtypes = [ctypes.c_void_p, ctypes.c_char_p]
lib.subcore_session_rpc.restype = ctypes.c_void_p
lib.subcore_string_free.argtypes = [ctypes.c_void_p]

session = lib.subcore_session_new()
try:
    req = json.dumps({"jsonrpc": "2.0", "id": 1, "method": "formats.list"}).encode()
    ptr = lib.subcore_session_rpc(session, req)
    print(json.loads(ctypes.cast(ptr, ctypes.c_char_p).value.decode()))
    lib.subcore_string_free(ptr)
finally:
    lib.subcore_session_free(session)
```

---

## 4. C / C++ / Qt / C# (`subcore.h`)

Build the native library:

```sh
cargo build --release -p subffi
# Outputs target/release/libsubffi.so + libsubffi.a (or subffi.dll + subffi.lib on Windows)
```

Include [`crates/subffi/include/subcore.h`](../crates/subffi/include/subcore.h) and link against `subffi`:

```c
SubcoreSession *s = subcore_session_new();
char *resp = subcore_session_rpc(s, "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"engine.info\"}");
puts(resp);
subcore_string_free(resp);
subcore_session_free(s);
```

---

## 5. JSON-RPC 2.0 Method Reference

- **Meta:** `engine.info`, `formats.list`, `fix.rules`, `qc.profiles`
- **Documents, Import, Dual-Sub & Diff:** `doc.open_text`, `doc.open_file`, `doc.import_plain_text`, `doc.list`, `doc.get` (supports `offset`, `limit`, and `filter: all|bookmarked|comments|non_comments`), `doc.save_text`, `doc.save_file`, `doc.close`, `doc.diff`, `doc.merge_dual`, `doc.pair`, `doc.split`
- **Interactive Editing & History:** `cue.update` (supports `is_comment`, `bookmark`, `layer`, `effect`), `cue.insert`, `cue.delete`, `cue.split`, `cue.merge`, `doc.undo`, `doc.redo`
- **Selection Scope & Bookmarks:** `selection.resolve`, `selection.delete`, `selection.duplicate`, `selection.merge`, `selection.shift`, `selection.adjust_duration`, `selection.set_meta`, `selection.extract`, `bookmark.list`, `bookmark.set`, `bookmark.navigate` (plus optional `selection` parameter on `fix.*`, `sync.shift`, `tools.change_casing`, `fmt.remove`, `tools.dialog_style`, and `replace.multiple`)
- **Language, Dictionaries & Formatting:** `lang.detect`, `fmt.remove`, `fmt.colors_to_dialog`, `fmt.convert_actors`, `tools.change_casing`, `tools.dialog_style`
- **Merge, Translation & Conversion:** `tools.merge_rollup`, `tools.merge_short_lines`, `translate.batches`, `tools.sort`, `tools.unbreak`, `tools.fix_duration_limits`, `tools.remove_hi`, `tools.webvtt_to_assa`
- **Fix & QC:** `fix.preview` (dry-run), `fix.apply`, `qc.check` (supports `netflix-cjk` & `length_strategy`)
- **Sync:** `sync.shift` (supports optional `selection`), `sync.change_fps`, `sync.linear`, `sync.piecewise` (multi-anchor `points` or `cue_points` w/ jump-slope duration guard), `sync.via_reference` (automatic language-agnostic reference-subtitle sync w/ FPS drift & commercial-break detection)
- **Search & Multiple Replace:** `search.find` (literal & linear-time regex w/ capture groups), `search.replace` (literal & regex w/ `\u \l \U \L \E`), `replace.multiple` (groups, dry-run diff, Subtitle Edit XML, presets)
- **Advanced ASS / SSA Engine:** `assa.styles.list`, `assa.styles.upsert`, `assa.styles.duplicate`, `assa.styles.rename`, `assa.styles.delete`, `assa.background_box`, `assa.resample` (styles, margins, override tags, vector drawings & `LayoutResX`/`LayoutResY`), `assa.override` (selection-scoped `\fad`, `\an`, `\c`/`\1c..\4c`, tag removal, inline comment stripping, karaoke generation/stripping, `ASS → SRT/HTML`), `assa.karaoke.parse`
- **Persian Orthography & OCR Fix Engine:** `persian.normalize` (presets `standard`/`strict`/`minimal`, tag/URL/Latin-digit-safe ZWNJ & orthography w/ `selection` & `dry_run`), `ocr.fix` (7-section Subtitle Edit `OcrFixReplaceList` XML, dictionary-guided partial fixes, contextual `I`/`l`/`1`/`0` disambiguation), `ocr.unknown_words`, `ocr.suggest` (OCR-weighted Damerau-Levenshtein)
- **Containers, DVB Teletext, MPEG-PS/VOB & Batch Convert (zero FFmpeg):** `container.tracks` (MKV, MP4, TS/M2TS, MPEG-PS/VOB), `container.extract` (MKV, MP4, and TS DVB Teletext), `teletext.pages`, `teletext.extract` (ETS 300 706 / EN 300 472 Level 1 & 2.5), `batch.convert` (recursive multi-stage pipeline + QC + dry-run), `media.movie_hash`, `media.waveform` (WAV peaks + energy VAD), `media.shot_changes`
