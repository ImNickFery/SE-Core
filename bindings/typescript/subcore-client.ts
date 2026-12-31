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
  is_comment: boolean;
  bookmark: string | null;
}

export interface SelectionSpec {
  indices?: number[];
  range?: { start: number; end: number };
  time_range_us?: { start: number; end: number };
  filter?: "all" | "bookmarked" | "comments" | "non_comments";
  style_filter?: string;
  actor_filter?: string;
  invert?: boolean;
}

export interface BookmarkItem {
  index: number;
  number: number;
  id: number;
  start_us: number;
  end_us: number;
  text: string;
  note: string;
}

export interface AssStyleDef {
  name: string;
  font_name: string;
  font_size: number;
  primary_color: string;
  secondary_color: string;
  outline_color: string;
  back_color: string;
  bold: boolean;
  italic: boolean;
  underline: boolean;
  strikeout: boolean;
  scale_x: number;
  scale_y: number;
  spacing: number;
  angle: number;
  border_style: number;
  outline_x10: number;
  shadow_x10: number;
  alignment: number;
  margin_l: number;
  margin_r: number;
  margin_v: number;
  encoding: number;
}

export interface AssKaraokeSyllable {
  text: string;
  kind: "k" | "kf" | "ko" | "K";
  duration_cs: number;
  start_us: number;
  end_us: number;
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
    patch: {
      start_us?: number;
      end_us?: number;
      text?: string;
      actor?: string;
      style?: string;
      is_comment?: boolean;
      bookmark?: string | null;
      layer?: number;
      effect?: string;
    }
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
    opts?: {
      rules?: string[];
      bidi?: "strip" | "rle" | "isolate" | "rlm";
      persian_digits?: boolean;
      selection?: SelectionSpec | string;
    }
  ) {
    return this.call<FixResult>("fix.preview", { doc_id, ...opts });
  }

  applyFixes(
    doc_id: number,
    opts?: {
      rules?: string[];
      bidi?: "strip" | "rle" | "isolate" | "rlm";
      persian_digits?: boolean;
      selection?: SelectionSpec | string;
    }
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

  piecewiseSync(
    doc_id: number,
    opts: (
      | { points: Array<{ old_ms: number; new_ms: number }> }
      | { cue_points: Array<{ index: number; target_ms: number }> }
    ) & {
      extrapolation?: "constant" | "edge" | "global";
      clamp_non_negative?: boolean;
    }
  ) {
    return this.call<{ anchor_count: number; cue_count: number }>("sync.piecewise", {
      doc_id,
      ...opts,
    });
  }

  syncViaReference(
    doc_id: number,
    reference_doc_id: number,
    opts?: {
      detect_fps_drift?: boolean;
      detect_mid_movie_cuts?: boolean;
      max_offset_ms?: number;
      max_cut_jump_ms?: number;
      cut_jump_threshold_ms?: number;
      min_confidence_pct?: number;
      snap_threshold_ms?: number;
      dry_run?: boolean;
    }
  ) {
    return this.call<{
      dry_run: boolean;
      mode: "global_linear" | "piecewise_cuts";
      detected_scale_ppm: number;
      global_offset_ms: number;
      before_score_pct: number;
      confidence_pct: number;
      matched_cues: number;
      detected_cuts: number;
      cues_adjusted: number;
      anchors: Array<{ old_us: number; new_us: number }>;
    }>("sync.via_reference", { doc_id, reference_doc_id, ...opts });
  }

  find(
    doc_id: number,
    query: string,
    opts?: {
      case_sensitive?: boolean;
      whole_word?: boolean;
      ignore_tags?: boolean;
      regex?: boolean;
      multiline?: boolean;
      dot_all?: boolean;
    }
  ) {
    return this.call<{
      count: number;
      matches: Array<{
        cue_index: number;
        byte_start: number;
        byte_end: number;
        matched: string;
        groups?: Array<string | null>;
      }>;
    }>("search.find", { doc_id, query, ...opts });
  }

  replaceAll(
    doc_id: number,
    query: string,
    replacement: string,
    opts?: {
      case_sensitive?: boolean;
      whole_word?: boolean;
      ignore_tags?: boolean;
      regex?: boolean;
      multiline?: boolean;
      dot_all?: boolean;
      max_per_cue?: number;
    }
  ) {
    return this.call<{ replaced: number }>("search.replace", {
      doc_id,
      query,
      replacement,
      ...opts,
    });
  }

  multipleReplace(
    doc_id: number,
    opts: {
      dry_run?: boolean;
      preset?: "common" | "persian";
      xml?: string;
      rules?: Array<{
        find: string;
        replace_with?: string;
        kind?: "normal" | "case-sensitive" | "regex" | "whole-word";
        enabled?: boolean;
        description?: string;
        ignore_tags?: boolean;
      }>;
      groups?: Array<{
        name: string;
        enabled?: boolean;
        rules: Array<{
          find: string;
          replace_with?: string;
          kind?: "normal" | "case-sensitive" | "regex" | "whole-word";
          enabled?: boolean;
          description?: string;
          ignore_tags?: boolean;
        }>;
      }>;
    }
  ) {
    return this.call<{
      dry_run: boolean;
      total_replacements: number;
      cues_changed: number;
      rule_hits: Array<{ group: string; rule_index: number; label: string; hits: number }>;
      changes: Array<{
        cue_index: number;
        cue_number: number;
        before: string;
        after: string;
        applied_rules: string[];
      }>;
    }>("replace.multiple", { doc_id, ...opts });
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

  changeCasing(
    doc_id: number,
    mode: "normal" | "names" | "upper" | "lower" | "title" = "normal",
    custom_names?: string[]
  ) {
    return this.call<{ changed_cues: number }>("tools.change_casing", {
      doc_id,
      mode,
      custom_names,
    });
  }

  applyDialogueStyle(
    doc_id: number,
    style: "both-space" | "both-no-space" | "second-space" | "second-no-space" = "both-space"
  ) {
    return this.call<{ changed_cues: number }>("tools.dialog_style", { doc_id, style });
  }

  mergeRollUp(doc_id: number, max_gap_ms = 250, include_incrementing = true) {
    return this.call<{ before_count: number; after_count: number }>("tools.merge_rollup", {
      doc_id,
      max_gap_ms,
      include_incrementing,
    });
  }

  mergeShortLines(doc_id: number, max_gap_ms = 500, max_cpl = 42, only_continuation = true) {
    return this.call<{ before_count: number; after_count: number }>("tools.merge_short_lines", {
      doc_id,
      max_gap_ms,
      max_cpl,
      only_continuation,
    });
  }

  importPlainText(
    text: string,
    opts?: {
      mode?: "auto" | "one-line" | "paragraph";
      max_cpl?: number;
      max_lines?: number;
      target_cps?: number;
      min_ms?: number;
      max_ms?: number;
      gap_ms?: number;
      start_offset_ms?: number;
    }
  ) {
    return this.call<{ doc_id: number; cue_count: number }>("doc.import_plain_text", {
      text,
      ...opts,
    });
  }

  mergeDual(
    primary_doc_id: number,
    secondary_doc_id: number,
    opts?: {
      mode?: "bottom-and-top" | "stacked" | "interleaved";
      secondary_color?: string;
      secondary_style?: string;
    }
  ) {
    return this.call<{ doc_id: number; cue_count: number }>("doc.merge_dual", {
      primary_doc_id,
      secondary_doc_id,
      ...opts,
    });
  }

  pairDocs(original_doc_id: number, translated_doc_id: number) {
    return this.call<{
      count: number;
      pairs: Array<{
        original_index: number | null;
        translated_index: number | null;
        overlap_pct: number;
      }>;
    }>("doc.pair", { original_doc_id, translated_doc_id });
  }

  splitDoc(
    doc_id: number,
    opts?: { parts?: number; cut_points_ms?: number[]; rebase_to_zero?: boolean }
  ) {
    return this.call<{ doc_ids: number[] }>("doc.split", { doc_id, ...opts });
  }

  buildTranslationBatches(doc_id: number, max_chars = 2000, max_cues = 30) {
    return this.call<{
      batch_count: number;
      batches: Array<{
        batch_index: number;
        total_chars: number;
        items: Array<{ cue_index: number; clean_text: string; tokens: string[] }>;
      }>;
    }>("translate.batches", { doc_id, max_chars, max_cues });
  }

  extractWaveform(path: string, peaks_per_second = 50, detect_speech = false) {
    return this.call<{
      sample_rate: number;
      channels: number;
      bits_per_sample: number;
      duration_us: number;
      peaks_per_second: number;
      peak_count: number;
      peaks: Array<{ min_milli: number; max_milli: number; rms_milli: number }>;
      speech_regions: Array<{ start_us: number; end_us: number; peak_rms_milli: number }> | null;
    }>("media.waveform", { path, peaks_per_second, detect_speech });
  }

  parseShotChanges(text: string, fps = "23.976") {
    return this.call<{ count: number; timestamps_us: number[] }>("media.shot_changes", {
      text,
      fps,
    });
  }

  resolveSelection(doc_id: number, selection: SelectionSpec | string) {
    return this.call<{ count: number; indices: number[] }>("selection.resolve", {
      doc_id,
      selection,
    });
  }

  deleteSelection(doc_id: number, selection: SelectionSpec | string) {
    return this.call<{ deleted: number; cue_count: number }>("selection.delete", {
      doc_id,
      selection,
    });
  }

  duplicateSelection(doc_id: number, selection: SelectionSpec | string) {
    return this.call<{ duplicated: number; cue_count: number }>("selection.duplicate", {
      doc_id,
      selection,
    });
  }

  mergeSelection(
    doc_id: number,
    selection: SelectionSpec | string,
    opts?: { mode?: "all" | "contiguous"; as_dialogue?: boolean }
  ) {
    return this.call<{ merged_away: number; cue_count: number }>("selection.merge", {
      doc_id,
      selection,
      ...opts,
    });
  }

  shiftSelection(doc_id: number, selection: SelectionSpec | string, shift_ms: number) {
    return this.call<{ shifted_ms: number; affected_cues: number }>("selection.shift", {
      doc_id,
      selection,
      shift_ms,
    });
  }

  adjustDurationSelection(
    doc_id: number,
    selection: SelectionSpec | string,
    opts:
      | { mode: "add" | "fixed"; value_ms: number; avoid_overlap?: boolean; min_gap_ms?: number }
      | { mode: "percent"; percent: number; avoid_overlap?: boolean; min_gap_ms?: number }
      | {
          mode: "cps";
          cps?: number;
          min_ms?: number;
          max_ms?: number;
          avoid_overlap?: boolean;
          min_gap_ms?: number;
        }
  ) {
    return this.call<{ changed_cues: number }>("selection.adjust_duration", {
      doc_id,
      selection,
      ...opts,
    });
  }

  setSelectionMeta(
    doc_id: number,
    selection: SelectionSpec | string,
    patch: {
      style?: string | null;
      actor?: string | null;
      is_comment?: boolean;
      toggle_comment?: boolean;
      bookmark?: string | null;
      toggle_bookmark?: boolean;
      default_note?: string;
    }
  ) {
    return this.call<{ changed_fields: number }>("selection.set_meta", {
      doc_id,
      selection,
      ...patch,
    });
  }

  extractSelection(doc_id: number, selection: SelectionSpec | string) {
    return this.call<{ doc_id: number; cue_count: number }>("selection.extract", {
      doc_id,
      selection,
    });
  }

  listBookmarks(doc_id: number) {
    return this.call<{ count: number; bookmarks: BookmarkItem[] }>("bookmark.list", { doc_id });
  }

  setBookmark(
    doc_id: number,
    opts: { index?: number; selection?: SelectionSpec | string; note?: string | null; toggle?: boolean; clear?: boolean }
  ) {
    return this.call<{ affected_cues: number }>("bookmark.set", { doc_id, ...opts });
  }

  navigateBookmark(
    doc_id: number,
    from_index: number,
    direction: "next" | "prev" = "next",
    wrap = true
  ) {
    return this.call<{ found: boolean; index: number | null; cue: SubCue | null }>(
      "bookmark.navigate",
      { doc_id, from_index, direction, wrap }
    );
  }

  listAssStyles(doc_id: number) {
    return this.call<{ count: number; styles: AssStyleDef[] }>("assa.styles.list", { doc_id });
  }

  upsertAssStyle(doc_id: number, style: Partial<AssStyleDef> & { name: string }) {
    return this.call<{ updated: boolean; style_count: number; style: AssStyleDef }>(
      "assa.styles.upsert",
      { doc_id, style }
    );
  }

  deleteAssStyle(doc_id: number, name: string, fallback_style?: string) {
    return this.call<{ removed: boolean; cues_reassigned: number; style_count: number }>(
      "assa.styles.delete",
      { doc_id, name, fallback_style }
    );
  }

  renameAssStyle(doc_id: number, old_name: string, new_name: string) {
    return this.call<{ cues_updated: number }>("assa.styles.rename", {
      doc_id,
      old_name,
      new_name,
    });
  }

  duplicateAssStyle(doc_id: number, source_name: string, new_name: string) {
    return this.call<{ style_count: number }>("assa.styles.duplicate", {
      doc_id,
      source_name,
      new_name,
    });
  }

  applyAssBackgroundBox(
    doc_id: number,
    opts?: {
      selection?: SelectionSpec | string;
      style_name?: string;
      color?: string;
      padding_x10?: number;
      padding_px?: number;
    }
  ) {
    return this.call<{ style_name: string; affected_cues: number; style_count: number }>(
      "assa.background_box",
      { doc_id, ...opts }
    );
  }

  resampleAss(
    doc_id: number,
    width: number,
    height: number,
    opts?: { layout_width?: number; layout_height?: number; clear_layout?: boolean }
  ) {
    return this.call<{
      play_res_x: number;
      play_res_y: number;
      layout_res_x: number | null;
      layout_res_y: number | null;
      changed_cues: number;
    }>("assa.resample", { doc_id, width, height, ...opts });
  }

  applyAssOverride(
    doc_id: number,
    opts: {
      selection?: SelectionSpec | string;
      fade_in_ms?: number;
      fade_out_ms?: number;
      alignment?: number;
      color?: string;
      color_channel?: 1 | 2 | 3 | 4;
      remove_tag?: string;
      strip_comments?: boolean;
      karaoke_kind?: "k" | "kf" | "ko" | "K";
      strip_karaoke?: boolean;
      to_srt_html?: boolean;
      keep_alignment?: boolean;
    }
  ) {
    return this.call<{ changed_cues: number; cue_count: number }>("assa.override", {
      doc_id,
      ...opts,
    });
  }

  parseAssKaraoke(doc_id: number, index: number) {
    return this.call<{ count: number; syllables: AssKaraokeSyllable[] }>("assa.karaoke.parse", {
      doc_id,
      index,
    });
  }

  normalizePersian(
    doc_id: number,
    opts?: {
      selection?: SelectionSpec | string;
      preset?: "standard" | "strict" | "minimal";
      normalize_letters?: boolean;
      normalize_teh_marbuta?: boolean;
      ezafe_style?: "hamza" | "ye" | "keep";
      strip_kashida?: boolean;
      strip_diacritics?: boolean;
      digits?: "keep" | "persian" | "latin";
      fix_zwnj_prefixes?: boolean;
      fix_joined_mi?: boolean;
      fix_zwnj_suffixes?: boolean;
      fix_zwnj_compounds?: boolean;
      strip_non_joining_zwnj?: boolean;
      fix_punctuation?: boolean;
      fix_spacing?: boolean;
      convert_quotes_to_guillemets?: boolean;
      dry_run?: boolean;
    }
  ) {
    return this.call<{
      dry_run: boolean;
      changed_cues: number;
      changes: Array<{ cue_index: number; cue_number: number; before: string; after: string }>;
    }>("persian.normalize", { doc_id, ...opts });
  }

  ocrFix(
    doc_id: number,
    opts?: {
      selection?: SelectionSpec | string;
      language?: "auto" | "en" | "fa";
      xml?: string;
      replace_builtin?: boolean;
      custom_words?: string[];
      fix_i_l_and_digits?: boolean;
      use_dictionary_partial_fixes?: boolean;
      apply_regex_rules?: boolean;
      apply_persian_orthography?: boolean;
      dry_run?: boolean;
    }
  ) {
    return this.call<{
      dry_run: boolean;
      changed_cues: number;
      changes: Array<{ cue_index: number; cue_number: number; before: string; after: string }>;
    }>("ocr.fix", { doc_id, ...opts });
  }

  findUnknownWords(
    doc_id: number,
    opts?: {
      selection?: SelectionSpec | string;
      language?: "auto" | "en" | "fa";
      custom_words?: string[];
      max_suggestions?: number;
      limit?: number;
    }
  ) {
    return this.call<{
      count: number;
      hits: Array<{ cue_index: number; cue_number: number; word: string; suggestions: string[] }>;
    }>("ocr.unknown_words", { doc_id, ...opts });
  }

  suggestSpelling(
    word: string,
    opts?: { language?: "auto" | "en" | "fa"; custom_words?: string[]; max_suggestions?: number }
  ) {
    return this.call<{ word: string; known: boolean; suggestions: string[] }>("ocr.suggest", {
      word,
      ...opts,
    });
  }

  listTeletextPages(path: string, pid?: number) {
    return this.call<{ count: number; pages: Array<{ page: number; cue_count: number }> }>(
      "teletext.pages",
      { path, pid }
    );
  }

  extractTeletext(path: string, opts?: { pid?: number; page?: number }) {
    return this.call<{ doc_id: number; page: number; cue_count: number }>("teletext.extract", {
      path,
      ...opts,
    });
  }

  batchConvert(
    inputs: string[],
    opts?: {
      target_format?: string;
      output_dir?: string;
      recursive?: boolean;
      preserve_tree?: boolean;
      extensions?: string[];
      suffix?: string;
      overwrite?: boolean;
      dry_run?: boolean;
      encoding?: string;
      crlf?: boolean;
      fps?: string;
      fix_rules?: string[];
      persian_preset?: "standard" | "strict" | "minimal";
      ocr_lang?: "auto" | "en" | "fa";
      strip_formatting?: string;
      shift_ms?: number;
      fps_from?: string;
      fps_to?: string;
      ass_width?: number;
      ass_height?: number;
      strip_comments?: boolean;
      strip_ass_comment_blocks?: boolean;
      qc_profile?: string;
    }
  ) {
    return this.call<{
      dry_run: boolean;
      total: number;
      succeeded: number;
      skipped: number;
      failed: number;
      files: Array<{
        input_path: string;
        output_path: string;
        source_format: string | null;
        source_encoding: string | null;
        cue_count_before: number;
        cue_count_after: number;
        qc_errors: number;
        qc_warnings: number;
        status: "succeeded" | "skipped" | "failed";
        message: string | null;
      }>;
    }>("batch.convert", { inputs, ...opts });
  }
}
