/**
 * Zero-dependency TypeScript client for `subcore` JSON-RPC 2.0.
 *
 * Works over ANY transport:
 * - Tauri command (`invoke('subcore_rpc', { request })`)
 * - Electron / Node / Deno / Bun spawning `subtool serve`
 * - WebSocket / Worker / WebAssembly wrapper calling `handle_json`
 */

export type RpcTransport = (rawRequestJson: string) => Promise<string>;

export interface EngineInfo {
  name: string;
  version: string;
  protocol: string;
  format_count: number;
  fix_rule_count: number;
  capabilities: string[];
}

export interface FormatInfo {
  id: string;
  name: string;
  extensions: string[];
  is_binary: boolean;
  is_frame_based: boolean;
}

export interface SubCue {
  id: number;
  number: number;
  start_us: number;
  end_us: number;
  text: string;
  actor: string | null;
  style: string | null;
  settings: string | null;
}

export interface OpenDocSummary {
  doc_id: number;
  format_id: string | null;
  confidence?: number;
  encoding?: string;
  cue_count: number;
  dirty?: boolean;
  can_undo?: boolean;
  can_redo?: boolean;
  source_path?: string | null;
}

export interface DocumentPage {
  doc_id: number;
  total_cues: number;
  offset: number;
  dirty: boolean;
  can_undo: boolean;
  can_redo: boolean;
  metadata: Record<string, string>;
  cues: SubCue[];
}

export interface FixChange {
  cue_number: number;
  rule: string;
  before: string;
  after: string;
}

export interface FixResult {
  dry_run: boolean;
  total_changes: number;
  changes: FixChange[];
}

export interface QcIssue {
  cue_number: number;
  severity: "info" | "warning" | "error";
  code: string;
  message: string;
}

export interface QcResult {
  profile: string;
  error_count: number;
  warning_count: number;
  info_count: number;
  issues: QcIssue[];
}

export interface TrackInfo {
  track_number: number;
  codec_id: string;
  language: string | null;
  name: string | null;
  is_text: boolean;
}

export class SubcoreRpcError extends Error {
  constructor(
    public readonly code: number,
    message: string
  ) {
    super(`Subcore RPC error (${code}): ${message}`);
    this.name = "SubcoreRpcError";
  }
}

export class SubcoreClient {
  private nextId = 1;

  constructor(private readonly transport: RpcTransport) {}

  async call<T>(method: string, params: Record<string, unknown> = {}): Promise<T> {
    const id = this.nextId++;
    const rawReq = JSON.stringify({ jsonrpc: "2.0", id, method, params });
    const rawResp = await this.transport(rawReq);
    const resp = JSON.parse(rawResp) as {
      result?: T;
      error?: { code: number; message: string };
    };
    if (resp.error) {
      throw new SubcoreRpcError(resp.error.code, resp.error.message);
    }
    return resp.result as T;
  }

  engineInfo() {
    return this.call<EngineInfo>("engine.info");
  }

  listFormats() {
    return this.call<FormatInfo[]>("formats.list");
  }

  listFixRules() {
    return this.call<string[]>("fix.rules");
  }

  listQcProfiles() {
    return this.call<string[]>("qc.profiles");
  }

  openText(text: string, opts?: { format?: string; encoding?: string; fps?: string }) {
    return this.call<OpenDocSummary>("doc.open_text", { text, ...opts });
  }

  openFile(path: string, opts?: { format?: string; encoding?: string; fps?: string }) {
    return this.call<OpenDocSummary>("doc.open_file", { path, ...opts });
  }

  listDocs() {
    return this.call<OpenDocSummary[]>("doc.list");
  }

  getDoc(doc_id: number, offset?: number, limit?: number) {
    return this.call<DocumentPage>("doc.get", { doc_id, offset, limit });
  }

  closeDoc(doc_id: number) {
    return this.call<{ closed: boolean }>("doc.close", { doc_id });
  }

  saveText(doc_id: number, opts?: { format?: string; fps?: string; crlf?: boolean }) {
    return this.call<{ format_id: string; text: string }>("doc.save_text", { doc_id, ...opts });
  }

  saveFile(
    doc_id: number,
    path: string,
    opts?: { format?: string; encoding?: string; fps?: string; crlf?: boolean }
  ) {
    return this.call<{ saved: boolean; path: string }>("doc.save_file", { doc_id, path, ...opts });
  }

  updateCue(
    doc_id: number,
    index: number,
    patch: { start_us?: number; end_us?: number; text?: string; actor?: string; style?: string }
  ) {
    return this.call<{ cue: SubCue; can_undo: boolean }>("cue.update", { doc_id, index, ...patch });
  }

  insertCue(doc_id: number, start_us: number, end_us: number, text: string, index?: number) {
    return this.call<{ index: number; cue_count: number }>("cue.insert", {
      doc_id,
      start_us,
      end_us,
      text,
      index,
    });
  }

  deleteCue(doc_id: number, index: number) {
    return this.call<{ cue_count: number }>("cue.delete", { doc_id, index });
  }

  splitCue(doc_id: number, index: number) {
    return this.call<{ cue_count: number }>("cue.split", { doc_id, index });
  }

  mergeCues(doc_id: number, index: number, as_dialogue = false) {
    return this.call<{ cue_count: number }>("cue.merge", { doc_id, index, as_dialogue });
  }

  undo(doc_id: number) {
    return this.call<{
      applied: boolean;
      label: string | null;
      can_undo: boolean;
      can_redo: boolean;
      cue_count: number;
    }>("doc.undo", { doc_id });
  }

  redo(doc_id: number) {
    return this.call<{
      applied: boolean;
      label: string | null;
      can_undo: boolean;
      can_redo: boolean;
      cue_count: number;
    }>("doc.redo", { doc_id });
  }

  previewFixes(
    doc_id: number,
    opts?: { rules?: string[]; bidi?: "strip" | "rle" | "isolate" | "rlm"; persian_digits?: boolean }
  ) {
    return this.call<FixResult>("fix.preview", { doc_id, ...opts });
  }

  applyFixes(
    doc_id: number,
    opts?: { rules?: string[]; bidi?: "strip" | "rle" | "isolate" | "rlm"; persian_digits?: boolean }
  ) {
    return this.call<FixResult>("fix.apply", { doc_id, ...opts });
  }

  checkQc(
    doc_id: number,
    profile: "netflix-en" | "netflix-fa" | "netflix-cjk" | "bbc" | "ebu" = "netflix-en",
    length_strategy?:
      | "all"
      | "no-space"
      | "no-space-or-punctuation"
      | "cjk"
      | "cjk-no-space"
      | "ignore-arabic-diacritics"
      | "ignore-arabic-diacritics-no-space"
      | "include-composition"
  ) {
    return this.call<QcResult>("qc.check", { doc_id, profile, length_strategy });
  }

  shiftAll(doc_id: number, shift_ms: number) {
    return this.call<{ shifted_ms: number }>("sync.shift", { doc_id, shift_ms });
  }

  changeFps(doc_id: number, from: string, to: string) {
    return this.call<{ ok: boolean }>("sync.change_fps", { doc_id, from, to });
  }

  linearSync(doc_id: number, points: Array<{ old_ms: number; new_ms: number }>) {
    return this.call<{ points_used: number }>("sync.linear", { doc_id, points });
  }

  find(
    doc_id: number,
    query: string,
    opts?: { case_sensitive?: boolean; whole_word?: boolean; ignore_tags?: boolean }
  ) {
    return this.call<{
      count: number;
      matches: Array<{ cue_index: number; byte_start: number; byte_end: number; matched: string }>;
    }>("search.find", { doc_id, query, ...opts });
  }

  replaceAll(
    doc_id: number,
    query: string,
    replacement: string,
    opts?: { case_sensitive?: boolean; whole_word?: boolean; ignore_tags?: boolean }
  ) {
    return this.call<{ replaced: number }>("search.replace", {
      doc_id,
      query,
      replacement,
      ...opts,
    });
  }

  listContainerTracks(path: string) {
    return this.call<TrackInfo[]>("container.tracks", { path });
  }

  extractContainerTrack(path: string, track: number) {
    return this.call<{ doc_id: number; cue_count: number }>("container.extract", { path, track });
  }

  detectLanguage(params: { doc_id?: number; text?: string; filename?: string }) {
    return this.call<{
      iso639_1: string;
      iso639_2: string;
      name: string;
      is_rtl: boolean;
      confidence_pct: number;
    } | null>("lang.detect", params);
  }

  removeFormatting(doc_id: number, rules = "all") {
    return this.call<{ changed_cues: number }>("fmt.remove", { doc_id, rules });
  }

  colorsToDialog(doc_id: number, dash_on_first = true) {
    return this.call<{ changed_cues: number }>("fmt.colors_to_dialog", { doc_id, dash_on_first });
  }

  convertActors(
    doc_id: number,
    source: "square" | "parens" | "colon" | "actor",
    target: "square" | "parens" | "colon" | "actor" | "strip",
    casing: "keep" | "upper" | "lower" | "title" = "keep"
  ) {
    return this.call<{ changed_cues: number; actors: string[] }>("fmt.convert_actors", {
      doc_id,
      source,
      target,
      casing,
    });
  }

  sortCues(
    doc_id: number,
    by: "start" | "end" | "duration" | "text" | "lines" | "cps" | "cpl" | "style" | "actor" = "start",
    descending = false
  ) {
    return this.call<{ sorted: boolean }>("tools.sort", { doc_id, by, descending });
  }

  unbreakLines(doc_id: number, max_len = 42) {
    return this.call<{ changed_cues: number }>("tools.unbreak", { doc_id, max_len });
  }

  fixDurationLimits(doc_id: number, min_ms = 1000, max_ms = 7000, min_gap_ms = 40) {
    return this.call<{ changed_cues: number }>("tools.fix_duration_limits", {
      doc_id,
      min_ms,
      max_ms,
      min_gap_ms,
    });
  }

  removeHi(
    doc_id: number,
    opts?: {
      square_brackets?: boolean;
      parentheses?: boolean;
      music_lines?: boolean;
      speaker_colon?: boolean;
      only_uppercase_speakers?: boolean;
      interjections?: boolean;
      remove_empty_cues?: boolean;
    }
  ) {
    return this.call<{ changed_cues: number; cue_count: number }>("tools.remove_hi", {
      doc_id,
      ...opts,
    });
  }

  webvttToAssa(doc_id: number, width = 1920, height = 1080) {
    return this.call<{ style_count: number; cue_count: number }>("tools.webvtt_to_assa", {
      doc_id,
      width,
      height,
    });
  }

  diffDocs(doc_a: number, doc_b: number) {
    return this.call<{
      unchanged: number;
      modified: number;
      added: number;
      removed: number;
      differences: Array<{
        index: number;
        kind: "modified" | "added" | "removed";
        text_changed: boolean;
        timing_changed: boolean;
        left: SubCue | null;
        right: SubCue | null;
      }>;
    }>("doc.diff", { doc_a, doc_b });
  }

  movieHash(path: string) {
    return this.call<{ hash: string }>("media.movie_hash", { path });
  }
}
