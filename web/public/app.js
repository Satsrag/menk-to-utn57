import init, {
  infer_standard_latin,
  minimize_unicode_fvs_json,
  resolve_menk_to_unicode,
} from "./pkg/menk_to_utn57.js";

const SPECIAL_LATIN_CHARS = [
  "ɵ",
  "ʉ",
  "ë",
  "ŋ",
  "š",
  "č",
  "ž",
  "ħ",
  "ř",
  "ł",
  "ẑ",
  "ĉ",
];

const UNICODE_CONTROL_BUTTONS = [
  { label: "FVS1", ch: "\u180B" },
  { label: "FVS2", ch: "\u180C" },
  { label: "FVS3", ch: "\u180D" },
  { label: "FVS4", ch: "\u180F" },
  { label: "MVS", ch: "\u180E" },
  { label: "NNBSP", ch: "\u202F" },
];

const LATIN_LEGEND = [
  ["a", "ᠠ"],
  ["e", "ᠡ"],
  ["i", "ᠢ"],
  ["o", "ᠣ"],
  ["u", "ᠤ"],
  ["ɵ / ö", "ᠥ"],
  ["ʉ / ü", "ᠦ"],
  ["ë", "ᠧ"],
  ["n", "ᠨ"],
  ["ŋ", "ᠩ"],
  ["b", "ᠪ"],
  ["p", "ᠫ"],
  ["h", "ᠬ"],
  ["g", "ᠭ"],
  ["m", "ᠮ"],
  ["l", "ᠯ"],
  ["s", "ᠰ"],
  ["š", "ᠱ"],
  ["t", "ᠲ"],
  ["d", "ᠳ"],
  ["c", "ᠴ"],
  ["z", "ᠵ"],
  ["y", "ᠶ"],
  ["r", "ᠷ"],
  ["w", "ᠸ"],
  ["f", "ᠹ"],
  ["k", "ᠺ / ᠻ"],
  ["č", "ᠼ"],
  ["ž", "ᠽ"],
  ["ħ", "ᠾ"],
  ["ř", "ᠿ"],
  ["ł", "ᡀ"],
  ["ẑ", "ᡁ"],
  ["ĉ", "ᡂ"],
];

const MENK_SAMPLES = [
  {
    id: "zuil",
    value: "\uE318\uE2A9\uE27E\uE2F9",
    latin: "zʉil",
    label: { zh: "zʉil · 2 解", en: "zʉil · 2 solutions" },
  },
  {
    id: "ulaganudu",
    value: "\uE28C\uE2FA\uE26C\uE2EA\uE26C\uE2C0\uE290\uE313\uE28D",
    latin: "ulaganudu",
    label: { zh: "ulaganudu · 2 解打平", en: "ulaganudu · 2 tied" },
  },
  {
    id: "baina",
    value: "\uE2C1\uE26C\uE281\uE2B6\uE26A",
    latin: "baina",
    label: { zh: "baina · 分写 MVS", en: "baina · Chachlag MVS" },
  },
  {
    id: "sain",
    value: "\uE2FD\uE26C\uE281\uE2B5",
    latin: "sain",
    label: { zh: "sain · 试改 sein", en: "sain · try editing sein" },
  },
  {
    id: "monggol",
    value: "\uE2F1\uE289\uE2BD\uE2EA\uE289\uE2F9",
    latin: "moŋgol",
    label: { zh: "moŋgol · 试改 muŋgul", en: "moŋgol · try muŋgul" },
  },
  {
    id: "du",
    value: "\uE310\uE2A7",
    latin: "dʉ",
    label: { zh: "dʉ · 2 FVS", en: "dʉ · 2 FVS" },
  },
  {
    id: "kino",
    value: "\uE333\uE27F\uE2B9\uE286",
    latin: "kino",
    label: { zh: "kino · ᠺ/ᠻ", en: "kino · ᠺ/ᠻ" },
  },
];

const UNICODE_SAMPLES = [
  {
    id: "u-baina",
    value: "ᠪᠠᠢ\u180Cᠨ\u180B\u180Eᠠ\u180C",
    label: { zh: "baina · 剥离 3 个冗余 FVS", en: "baina · strip 3 redundant FVS" },
  },
  {
    id: "u-zuil-split",
    value: "ᠵᠦ\u180Dᠢ\u180Cᠯ",
    label: { zh: "zʉil · 保持原切分 (1 FVS)", en: "zʉil · preserve split (1 FVS)" },
  },
  {
    id: "u-ho-direct",
    value: "ᠬ\u180Dᠣ",
    label: { zh: "ho · 纠偏声母副作用 FVS (GB.A)", en: "ho · move FVS to ᠣ (GB.A)" },
  },
  {
    id: "u-ana-direct",
    value: "ᠠᠨ\u180Eᠠ\u180C",
    label: { zh: "an-a · 纠偏字尾副作用 FVS (MVS)", en: "an-a · move FVS to ᠨ (MVS)" },
  },
  {
    id: "u-buu-direct",
    value: "ᠪᠦᠦ\u180D",
    label: { zh: "bʉʉ · 助词移回直接 FVS", en: "bʉʉ · move FVS to medial ᠦ" },
  },
  {
    id: "u-to-repair",
    value: "ᠲ\u180Bᠣ",
    label: { zh: "to · 修复无效 FVS", en: "to · repair invalid FVS" },
  },
  {
    id: "u-nnbsp",
    value: "ᠪᠠᠢᠨ\u202Fᠠ",
    label: { zh: "baina · NNBSP → MVS", en: "baina · NNBSP → MVS" },
  },
];

const I18N = {
  zh: {
    docTitle: "menk-to-utn57 · 蒙科立 & 国际编码 UTN #57 在线演示 (WASM)",
    eyebrow: "PURE RUST · WEBASSEMBLY · 本地浏览器运行",
    heroTitle: "蒙科立（Menk）& 国际编码（Unicode）→ 最少 FVS UTN #57",
    heroSubtitle:
      "在浏览器内通过 WASM 直接运行：支持蒙科立词串转标准 UTN #57 Unicode（可编辑拉丁全解枚举），以及直接输入国际编码蒙古文单词并在保持字母顺序与逐字母字形切分不变的前提下最小化 FVS。",
    wasmLoading: "WASM 加载中...",
    wasmReady: "WASM 已就绪 · 本地运行",
    wasmFailed: "WASM 加载失败",
    inputHeading: "输入 · 蒙科立 / 国际编码",
    inputModeLabel: "输入编码",
    modeMenk: "蒙科立 (Menk PUA)",
    modeUnicode: "国际编码 (Unicode)",
    clear: "清空",
    samplesLabelMenk: "蒙科立示例词（多解、分写 MVS、可改拉丁）",
    samplesLabelUnicode: "国际编码示例词（剥离冗余 FVS、保持原切分、纠偏副作用 FVS、NNBSP→MVS）",
    wordLabelMenk: "蒙科立词串（U+E264..=U+E34F）",
    wordLabelUnicode: "国际编码蒙古文单词（U+1820..=U+1842 + 可选 FVS / MVS / NNBSP）",
    wordPlaceholderMenk: "粘贴蒙科立词串（粘贴国际编码也会自动切换模式）...",
    wordPlaceholderUnicode: "输入或粘贴国际编码蒙古文（粘贴蒙科立也会自动切换模式）...",
    menkPreviewCaption: "蒙科立",
    unicodeInputCaption: "输入原词",
    utnPreviewCaption: "UTN #57",
    minimizedCaption: "最小化",
    unicodeControlsLabel: "快捷插入控制符：",
    unitsLabel: "UTN #57 字形",
    wordCodesSummaryMenk: "查看蒙科立码位",
    wordCodesSummaryUnicode: "查看输入码位（含隐藏 FVS / MVS）",
    latinLabel: "单字符拉丁转写（可编辑）",
    latinPlaceholder: "留空自动转写，或手动编辑拉丁...",
    modeAuto: "自动转写 (get_standard_latin)",
    modeCustom: "已手动编辑",
    resetLatin: "恢复自动转写",
    latinHelp:
      "默认由 get_standard_latin 自动填充；修改同形元音/辅音（如 a↔e、o↔u、ɵ↔ʉ）即可实时重新求解，兼容大小写及 ö/ü。",
    specialLatinLabel: "快捷输入特殊拉丁：",
    kLabel: "字母 k 对应码位",
    kKa: "ᠺ U+183A（内蒙古 Ka）",
    kKha: "ᠻ U+183B（蒙古国 Kha）",
    latinLegendSummary: "展开 34 个单字符拉丁字母对照表",
    unicodeInfoTitle: "国际编码最小化说明（minimize_unicode_fvs）",
    unicodeInfoDesc:
      "严格保持输入词的基础字母顺序（U+1820..=U+1842）和逐字母 UTN #57 字形切分不变（不会切换成其他切分路径），自动剥离冗余或无效 FVS、过滤仅靠跨字母副作用改变邻字母的 FVS，并将词尾分写 NNBSP 规范为 MVS（U+180E）。",
    unicodeAutoHint:
      "提示：仅支持单词（连续词干 + 可选词尾分写 MVS + ᠠ/ᠡ）；在输入框内直接粘贴蒙科立或国际编码词会自动切换模式。",
    outputHeading: "输出 · 全部匹配解法",
    countSolutions: (n) => `共 ${n} 个匹配解法`,
    countError: "无法匹配",
    countEmpty: "等待输入",
    emptyStateMenk: "请输入蒙科立词串，或点击左侧任意示例词开始演示。",
    emptyStateUnicode: "请输入国际编码蒙古文单词，或点击左侧任意示例词开始演示。",
    fvsBadge: (n) => `${n} FVS`,
    strippedBadge: (n) => `去除 ${n} 个冗余 FVS`,
    exactBadge: "精确最少 FVS",
    greedyBadge: "贪心回退 · 建议人工复核",
    copy: "复制",
    copied: "已复制",
    lettersBreakdown: "逐字母笔画切分明细（ResolvedLetter）",
    charCount: (n) => `${n} 字`,
    errInvalidMenkTitle: "包含非蒙科立字符",
    errInvalidMenkDetail: (e) =>
      `第 ${e.index + 1} 个字符 '${e.char}' (${e.codepoint}) 不在蒙科立范围 U+E264..=U+E34F 内。`,
    errInvalidLatinTitle: "包含不支持的拉丁字符",
    errInvalidLatinDetail: (e) =>
      `第 ${e.index + 1} 个字符 '${e.char}' (${e.codepoint}) 不在 34 个单字符拉丁字母表内（不需要输入 MVS / FVS / 连字符）。`,
    errInvalidLetterTitle: "包含非传统胡都木蒙古文字母",
    errInvalidLetterDetail: (e) =>
      `第 ${e.index + 1} 个字符 '${e.char}' (${e.codepoint}) 不在传统胡都木字母范围 U+1820..=U+1842 内。`,
    errShapeMismatchTitleMenk: "字形与拉丁拼写不匹配",
    errShapeMismatchDetailMenk:
      "当前编辑的拉丁拼写无法生成与左侧蒙科立词串相同的 UTN #57 字形。请检查字母数量或点击下方恢复自动转写。",
    errShapeMismatchTitleUnicode: "不支持的单词结构或控制符",
    errShapeMismatchDetailUnicode:
      "国际编码模式仅支持单个蒙古文单词（一段连续词干 + 可选词尾分写 MVS/NNBSP + ᠠ/ᠡ）；不支持 ZWJ、ZWNJ、Nirugu、词中 MVS 或格助词 MVS。",
    errTargetNormTitleMenk: "目标字形规范化失败",
    errTargetNormTitleUnicode: "包含非蒙古文字符或无法规范化",
    errResetBtn: "恢复为自动转写拉丁",
    footerNote: "全程在浏览器本地 WebAssembly 进程内运行，不上传任何文本。",
  },
  en: {
    docTitle: "menk-to-utn57 · Menk & Unicode UTN #57 WASM Demo",
    eyebrow: "PURE RUST · WEBASSEMBLY · RUNS LOCALLY IN BROWSER",
    heroTitle: "Menk PUA & Unicode Mongolian → Minimal-FVS UTN #57",
    heroSubtitle:
      "Runs directly in your browser via WASM: convert Menk PUA words with editable single-character Latin, or pass standard Unicode Mongolian words directly to strip redundant/invalid FVS while preserving base-letter order and exact per-letter shapes.",
    wasmLoading: "Loading WASM...",
    wasmReady: "WASM Ready · Client-side",
    wasmFailed: "WASM Failed",
    inputHeading: "Input · Menk / Unicode",
    inputModeLabel: "Input encoding",
    modeMenk: "Menk PUA",
    modeUnicode: "Unicode Mongolian",
    clear: "Clear",
    samplesLabelMenk: "Menk samples (multi-solution, Chachlag MVS, editable Latin)",
    samplesLabelUnicode:
      "Unicode samples (strip redundant FVS, preserve split, direct-FVS repair, NNBSP → MVS)",
    wordLabelMenk: "Menk PUA Word (U+E264..=U+E34F)",
    wordLabelUnicode: "Unicode Mongolian Word (U+1820..=U+1842 + optional FVS / MVS / NNBSP)",
    wordPlaceholderMenk: "Paste a Menk word (pasting Unicode switches mode automatically)...",
    wordPlaceholderUnicode:
      "Type or paste Unicode Mongolian (pasting Menk switches mode automatically)...",
    menkPreviewCaption: "Menk",
    unicodeInputCaption: "Input",
    utnPreviewCaption: "UTN #57",
    minimizedCaption: "Minimized",
    unicodeControlsLabel: "Quick insert controls:",
    unitsLabel: "UTN #57 Units",
    wordCodesSummaryMenk: "Inspect Menk code points",
    wordCodesSummaryUnicode: "Inspect input code points (including hidden FVS / MVS)",
    latinLabel: "Single-Character Latin (Editable)",
    latinPlaceholder: "Auto-transcribed when empty, or edit freely...",
    modeAuto: "Auto (get_standard_latin)",
    modeCustom: "Custom edited",
    resetLatin: "Reset to auto",
    latinHelp:
      "Auto-filled via get_standard_latin by default. Edit homographic vowels/consonants (e.g. a↔e, o↔u, ɵ↔ʉ) to re-solve live; case-insensitive, ö/ü aliases supported.",
    specialLatinLabel: "Quick insert:",
    kLabel: "Regional letter for 'k'",
    kKa: "ᠺ U+183A (Inner Mongolia Ka)",
    kKha: "ᠻ U+183B (Mongolia Kha)",
    latinLegendSummary: "Show 34-letter single-character Latin reference",
    unicodeInfoTitle: "Unicode FVS Minimization (minimize_unicode_fvs)",
    unicodeInfoDesc:
      "Strictly preserves input base-letter order (U+1820..=U+1842) and exact per-letter UTN #57 shape splits without switching paths. Strips redundant/invalid FVS, prefers direct FVS on the changing letter over cross-letter side-effect FVS, and normalizes Chachlag NNBSP to MVS (U+180E).",
    unicodeAutoHint:
      "Tip: Accepts single words only (one stem + optional Chachlag MVS + ᠠ/ᠡ). Pasting Menk or Unicode auto-switches input mode.",
    outputHeading: "Output · All Matching Solutions",
    countSolutions: (n) => (n === 1 ? "1 solution" : `${n} solutions`),
    countError: "Mismatch / Error",
    countEmpty: "Waiting for input",
    emptyStateMenk: "Enter a Menk PUA word or pick any sample on the left to inspect all solutions.",
    emptyStateUnicode:
      "Enter a Unicode Mongolian word or pick any sample on the left to minimize its FVS.",
    fvsBadge: (n) => `${n} FVS`,
    strippedBadge: (n) => `Stripped ${n} FVS`,
    exactBadge: "Exact min FVS",
    greedyBadge: "Greedy fallback · Review",
    copy: "Copy",
    copied: "Copied",
    lettersBreakdown: "Per-letter decomposition (ResolvedLetter)",
    charCount: (n) => (n === 1 ? "1 char" : `${n} chars`),
    errInvalidMenkTitle: "Invalid Menk character",
    errInvalidMenkDetail: (e) =>
      `Character #${e.index + 1} '${e.char}' (${e.codepoint}) is outside Menk PUA U+E264..=U+E34F.`,
    errInvalidLatinTitle: "Unsupported Latin character",
    errInvalidLatinDetail: (e) =>
      `Character #${e.index + 1} '${e.char}' (${e.codepoint}) is not in the 34-letter single-character Latin inventory (omit MVS/FVS/hyphens).`,
    errInvalidLetterTitle: "Unsupported Mongolian-block letter",
    errInvalidLetterDetail: (e) =>
      `Character #${e.index + 1} '${e.char}' (${e.codepoint}) is outside Hudum Mongolian letters U+1820..=U+1842.`,
    errShapeMismatchTitleMenk: "Shape mismatch",
    errShapeMismatchDetailMenk:
      "The edited Latin spelling cannot produce the same UTN #57 glyph shape as this Menk word. Check the letters or reset to auto-transcribed Latin.",
    errShapeMismatchTitleUnicode: "Unsupported word structure or control character",
    errShapeMismatchDetailUnicode:
      "Unicode mode accepts single words only (one contiguous stem + optional Chachlag MVS/NNBSP + ᠠ/ᠡ). ZWJ, ZWNJ, Nirugu, mid-word MVS, and suffix MVS are not supported.",
    errTargetNormTitleMenk: "Target shape normalization error",
    errTargetNormTitleUnicode: "Non-Mongolian character or normalization error",
    errResetBtn: "Reset to auto-transcribed Latin",
    footerNote: "100% client-side WebAssembly — no text ever leaves your browser.",
  },
};

const CONTROL_LABELS = {
  0x180a: "NIRUGU",
  0x180b: "FVS1",
  0x180c: "FVS2",
  0x180d: "FVS3",
  0x180e: "MVS",
  0x180f: "FVS4",
  0x200c: "ZWNJ",
  0x200d: "ZWJ",
  0x202f: "NNBSP",
};

const state = {
  lang: navigator.language && navigator.language.toLowerCase().startsWith("en") ? "en" : "zh",
  wasmReady: false,
  mode: "menk", // "menk" | "unicode"
  menk: MENK_SAMPLES[0].value,
  unicode: UNICODE_SAMPLES[0].value,
  latinCustom: null, // null => auto (pass None to WASM); string => custom edited
  useKha: false,
};

const els = {
  langZh: document.getElementById("lang-zh"),
  langEn: document.getElementById("lang-en"),
  eyebrowText: document.getElementById("eyebrow-text"),
  heroTitle: document.getElementById("hero-title"),
  heroSubtitle: document.getElementById("hero-subtitle"),
  wasmStatus: document.getElementById("wasm-status-pill"),
  inputHeading: document.getElementById("input-heading"),
  clearBtn: document.getElementById("clear-btn"),
  inputModeLabel: document.getElementById("input-mode-label"),
  modeMenk: document.getElementById("mode-menk"),
  modeUnicode: document.getElementById("mode-unicode"),
  samplesLabel: document.getElementById("samples-label"),
  samplesList: document.getElementById("samples-list"),
  wordLabel: document.getElementById("word-label"),
  wordCount: document.getElementById("word-count"),
  wordInput: document.getElementById("word-input"),
  wordPreviewCaption: document.getElementById("word-preview-caption"),
  wordVerticalPreview: document.getElementById("word-vertical-preview"),
  unicodeControlsBar: document.getElementById("unicode-controls-bar"),
  unicodeControlsLabel: document.getElementById("unicode-controls-label"),
  unicodeControlsButtons: document.getElementById("unicode-controls-buttons"),
  unitsBar: document.getElementById("units-bar"),
  unitsLabel: document.getElementById("units-label"),
  unitsList: document.getElementById("units-list"),
  wordCodesDetails: document.getElementById("word-codes-details"),
  wordCodesSummary: document.getElementById("word-codes-summary"),
  wordCodepoints: document.getElementById("word-codepoints"),
  latinBlock: document.getElementById("latin-block"),
  latinLabel: document.getElementById("latin-label"),
  latinModeBadge: document.getElementById("latin-mode-badge"),
  resetLatinBtn: document.getElementById("reset-latin-btn"),
  latinInput: document.getElementById("latin-input"),
  latinHelp: document.getElementById("latin-help"),
  specialLatinLabel: document.getElementById("special-latin-label"),
  specialLatinButtons: document.getElementById("special-latin-buttons"),
  kLabel: document.getElementById("k-label"),
  kKa: document.getElementById("k-ka"),
  kKha: document.getElementById("k-kha"),
  latinLegendSummary: document.getElementById("latin-legend-summary"),
  latinLegendGrid: document.getElementById("latin-legend-grid"),
  unicodeInfoBlock: document.getElementById("unicode-info-block"),
  unicodeInfoTitle: document.getElementById("unicode-info-title"),
  unicodeInfoDesc: document.getElementById("unicode-info-desc"),
  unicodeAutoHint: document.getElementById("unicode-auto-hint"),
  outputHeading: document.getElementById("output-heading"),
  solutionCountPill: document.getElementById("solution-count-pill"),
  errorBox: document.getElementById("error-box"),
  errorTitle: document.getElementById("error-title"),
  errorDetail: document.getElementById("error-detail"),
  errorResetLatinBtn: document.getElementById("error-reset-latin-btn"),
  emptyState: document.getElementById("empty-state"),
  solutionsList: document.getElementById("solutions-list"),
  footerNote: document.getElementById("footer-note"),
};

function t() {
  return I18N[state.lang];
}

function currentWord() {
  return state.mode === "menk" ? state.menk : state.unicode;
}

function detectInputMode(text) {
  let hasMenk = false;
  let hasUnicode = false;
  for (const ch of text) {
    const cp = ch.codePointAt(0);
    if (cp >= 0xe264 && cp <= 0xe34f) {
      hasMenk = true;
    } else if (cp >= 0x1820 && cp <= 0x1842) {
      hasUnicode = true;
    }
  }
  if (hasMenk && !hasUnicode) {
    return "menk";
  }
  if (hasUnicode && !hasMenk) {
    return "unicode";
  }
  return null;
}

function formatCodepoint(cp) {
  return "U+" + cp.toString(16).toUpperCase().padStart(4, "0");
}

function renderCodepoints(container, text) {
  container.replaceChildren();
  for (const ch of text) {
    const cp = ch.codePointAt(0);
    const pill = document.createElement("span");
    const ctrlName = CONTROL_LABELS[cp];
    pill.className = ctrlName ? "codepoint control" : "codepoint";
    pill.textContent = ctrlName
      ? `${ctrlName} (${formatCodepoint(cp)})`
      : formatCodepoint(cp);
    container.appendChild(pill);
  }
}

function buildStaticControls() {
  els.specialLatinButtons.replaceChildren();
  for (const ch of SPECIAL_LATIN_CHARS) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "char-btn";
    btn.textContent = ch;
    btn.addEventListener("click", () => insertIntoLatin(ch));
    els.specialLatinButtons.appendChild(btn);
  }

  els.unicodeControlsButtons.replaceChildren();
  for (const item of UNICODE_CONTROL_BUTTONS) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "char-btn ctrl-btn";
    btn.textContent = item.label;
    btn.addEventListener("click", () => insertIntoWord(item.ch));
    els.unicodeControlsButtons.appendChild(btn);
  }

  els.latinLegendGrid.replaceChildren();
  for (const [lat, mgl] of LATIN_LEGEND) {
    const item = document.createElement("div");
    item.className = "legend-item";
    const left = document.createElement("span");
    left.className = "legend-latin";
    left.textContent = lat;
    const right = document.createElement("span");
    right.className = "legend-mgl";
    right.textContent = mgl;
    item.appendChild(left);
    item.appendChild(right);
    els.latinLegendGrid.appendChild(item);
  }
}

function renderSamples() {
  els.samplesList.replaceChildren();
  const samples = state.mode === "menk" ? MENK_SAMPLES : UNICODE_SAMPLES;
  const activeValue = currentWord();
  for (const sample of samples) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = activeValue === sample.value ? "sample-btn active" : "sample-btn";
    btn.textContent = sample.label[state.lang];
    btn.addEventListener("click", () => {
      if (state.mode === "menk") {
        state.menk = sample.value;
        state.latinCustom = null;
      } else {
        state.unicode = sample.value;
        els.wordCodesDetails.open = true;
      }
      els.wordInput.value = sample.value;
      syncAndSolve();
    });
    els.samplesList.appendChild(btn);
  }
}

function applyModeUI() {
  const dict = t();
  const isMenk = state.mode === "menk";

  els.modeMenk.classList.toggle("active", isMenk);
  els.modeUnicode.classList.toggle("active", !isMenk);

  els.samplesLabel.textContent = isMenk ? dict.samplesLabelMenk : dict.samplesLabelUnicode;
  els.wordLabel.textContent = isMenk ? dict.wordLabelMenk : dict.wordLabelUnicode;
  els.wordInput.placeholder = isMenk ? dict.wordPlaceholderMenk : dict.wordPlaceholderUnicode;
  els.wordInput.className = isMenk
    ? "text-input menk-text-input"
    : "text-input unicode-text-input";
  els.wordPreviewCaption.textContent = isMenk ? dict.menkPreviewCaption : dict.unicodeInputCaption;
  els.wordVerticalPreview.className = isMenk ? "menk-vertical" : "utn-vertical";
  els.wordCodesSummary.textContent = isMenk
    ? dict.wordCodesSummaryMenk
    : dict.wordCodesSummaryUnicode;
  els.emptyState.textContent = isMenk ? dict.emptyStateMenk : dict.emptyStateUnicode;

  els.unicodeControlsBar.hidden = isMenk;
  els.latinBlock.hidden = !isMenk;
  els.unicodeInfoBlock.hidden = isMenk;
}

function applyLanguage() {
  const dict = t();
  document.documentElement.lang = state.lang === "zh" ? "zh-CN" : "en";
  document.title = dict.docTitle;
  els.langZh.classList.toggle("active", state.lang === "zh");
  els.langEn.classList.toggle("active", state.lang === "en");

  els.eyebrowText.textContent = dict.eyebrow;
  els.heroTitle.textContent = dict.heroTitle;
  els.heroSubtitle.textContent = dict.heroSubtitle;
  if (!state.wasmReady) {
    if (!els.wasmStatus.classList.contains("failed")) {
      els.wasmStatus.textContent = dict.wasmLoading;
    } else {
      els.wasmStatus.textContent = dict.wasmFailed;
    }
  } else {
    els.wasmStatus.textContent = dict.wasmReady;
  }

  els.inputHeading.textContent = dict.inputHeading;
  els.clearBtn.textContent = dict.clear;
  els.inputModeLabel.textContent = dict.inputModeLabel;
  els.modeMenk.textContent = dict.modeMenk;
  els.modeUnicode.textContent = dict.modeUnicode;
  els.unicodeControlsLabel.textContent = dict.unicodeControlsLabel;
  els.unitsLabel.textContent = dict.unitsLabel;
  els.latinLabel.textContent = dict.latinLabel;
  els.latinInput.placeholder = dict.latinPlaceholder;
  els.resetLatinBtn.textContent = dict.resetLatin;
  els.latinHelp.textContent = dict.latinHelp;
  els.specialLatinLabel.textContent = dict.specialLatinLabel;
  els.kLabel.textContent = dict.kLabel;
  els.kKa.textContent = dict.kKa;
  els.kKha.textContent = dict.kKha;
  els.latinLegendSummary.textContent = dict.latinLegendSummary;
  els.unicodeInfoTitle.textContent = dict.unicodeInfoTitle;
  els.unicodeInfoDesc.textContent = dict.unicodeInfoDesc;
  els.unicodeAutoHint.textContent = dict.unicodeAutoHint;
  els.outputHeading.textContent = dict.outputHeading;
  els.errorResetLatinBtn.textContent = dict.errResetBtn;
  els.footerNote.textContent = dict.footerNote;

  applyModeUI();
  renderSamples();
  if (state.wasmReady) {
    syncAndSolve();
  }
}

function setMode(nextMode) {
  if (state.mode === nextMode) {
    return;
  }
  state.mode = nextMode;
  els.wordInput.value = currentWord();
  if (nextMode === "unicode") {
    els.wordCodesDetails.open = true;
  }
  applyModeUI();
  syncAndSolve();
}

function insertIntoWord(ch) {
  const input = els.wordInput;
  const start = input.selectionStart ?? input.value.length;
  const end = input.selectionEnd ?? input.value.length;
  const next = input.value.slice(0, start) + ch + input.value.slice(end);
  input.value = next;
  if (state.mode === "menk") {
    state.menk = next;
    state.latinCustom = null;
  } else {
    state.unicode = next;
    els.wordCodesDetails.open = true;
  }
  input.focus();
  input.setSelectionRange(start + ch.length, start + ch.length);
  syncAndSolve();
}

function insertIntoLatin(ch) {
  const input = els.latinInput;
  const start = input.selectionStart ?? input.value.length;
  const end = input.selectionEnd ?? input.value.length;
  const next = input.value.slice(0, start) + ch + input.value.slice(end);
  input.value = next;
  state.latinCustom = next;
  input.focus();
  input.setSelectionRange(start + ch.length, start + ch.length);
  syncAndSolve();
}

function updateLatinBadge() {
  const dict = t();
  const isCustom = state.latinCustom !== null && state.latinCustom.trim() !== "";
  els.latinModeBadge.textContent = isCustom ? dict.modeCustom : dict.modeAuto;
  els.latinModeBadge.classList.toggle("custom", isCustom);
  els.resetLatinBtn.hidden = state.latinCustom === null;
}

function renderUnits(units) {
  els.unitsList.replaceChildren();
  if (!units || units.length === 0) {
    els.unitsBar.hidden = true;
    return;
  }
  els.unitsBar.hidden = false;
  for (const label of units) {
    const chip = document.createElement("span");
    chip.className = "unit-chip";
    chip.textContent = label;
    els.unitsList.appendChild(chip);
  }
}

function renderError(err) {
  const dict = t();
  const isMenk = state.mode === "menk";
  els.solutionsList.replaceChildren();
  els.emptyState.hidden = true;
  els.errorBox.hidden = false;
  els.solutionCountPill.textContent = dict.countError;
  els.solutionCountPill.className = "count-pill error";

  if (err.kind === "InvalidMenkChar") {
    els.errorTitle.textContent = dict.errInvalidMenkTitle;
    els.errorDetail.textContent = dict.errInvalidMenkDetail(err);
    els.errorResetLatinBtn.hidden = true;
  } else if (err.kind === "InvalidLatin") {
    els.errorTitle.textContent = dict.errInvalidLatinTitle;
    els.errorDetail.textContent = dict.errInvalidLatinDetail(err);
    els.errorResetLatinBtn.hidden = !isMenk || state.latinCustom === null;
  } else if (err.kind === "InvalidLetter") {
    els.errorTitle.textContent = dict.errInvalidLetterTitle;
    els.errorDetail.textContent = dict.errInvalidLetterDetail(err);
    els.errorResetLatinBtn.hidden = true;
  } else if (err.kind === "ShapeMismatch") {
    els.errorTitle.textContent = isMenk
      ? dict.errShapeMismatchTitleMenk
      : dict.errShapeMismatchTitleUnicode;
    els.errorDetail.textContent = isMenk
      ? dict.errShapeMismatchDetailMenk
      : dict.errShapeMismatchDetailUnicode;
    els.errorResetLatinBtn.hidden = !isMenk || state.latinCustom === null;
  } else {
    els.errorTitle.textContent = isMenk
      ? dict.errTargetNormTitleMenk
      : dict.errTargetNormTitleUnicode;
    els.errorDetail.textContent = err.message || "Unknown error";
    els.errorResetLatinBtn.hidden = true;
  }
}

function copyText(text, btn) {
  const dict = t();
  if (!navigator.clipboard || !navigator.clipboard.writeText) {
    return;
  }
  navigator.clipboard.writeText(text).then(() => {
    btn.textContent = dict.copied;
    btn.classList.add("copied");
    window.setTimeout(() => {
      btn.textContent = t().copy;
      btn.classList.remove("copied");
    }, 1200);
  });
}

function createSolutionCard(sol, index, inputText, mode, inputFvsCount) {
  const dict = t();
  const isMenk = mode === "menk";
  const card = document.createElement("article");
  card.className = "solution-card";

  // Header
  const head = document.createElement("div");
  head.className = "solution-head";

  const badges = document.createElement("div");
  badges.className = "solution-badges";

  const idxBadge = document.createElement("span");
  idxBadge.className = "sol-index";
  idxBadge.textContent = `#${index + 1}`;
  badges.appendChild(idxBadge);

  const fvsBadge = document.createElement("span");
  fvsBadge.className = sol.fvs_count === 0 ? "sol-badge fvs-zero" : "sol-badge fvs-nonzero";
  fvsBadge.textContent = dict.fvsBadge(sol.fvs_count);
  badges.appendChild(fvsBadge);

  if (!isMenk && typeof inputFvsCount === "number" && inputFvsCount > sol.fvs_count) {
    const strippedBadge = document.createElement("span");
    strippedBadge.className = "sol-badge stripped";
    strippedBadge.textContent = dict.strippedBadge(inputFvsCount - sol.fvs_count);
    badges.appendChild(strippedBadge);
  }

  const methodBadge = document.createElement("span");
  methodBadge.className = sol.used_greedy_fallback ? "sol-badge greedy" : "sol-badge exact";
  methodBadge.textContent = sol.used_greedy_fallback ? dict.greedyBadge : dict.exactBadge;
  badges.appendChild(methodBadge);

  const copyBtn = document.createElement("button");
  copyBtn.type = "button";
  copyBtn.className = "copy-btn";
  copyBtn.textContent = dict.copy;
  copyBtn.addEventListener("click", () => copyText(sol.unicode, copyBtn));

  head.appendChild(badges);
  head.appendChild(copyBtn);
  card.appendChild(head);

  // Body
  const body = document.createElement("div");
  body.className = "solution-body";

  const visual = document.createElement("div");
  visual.className = "solution-visual";

  // Side-by-side vertical comparison
  const compare = document.createElement("div");
  compare.className = "glyph-compare";

  const srcCol = document.createElement("div");
  srcCol.className = "glyph-col";
  const srcCap = document.createElement("span");
  srcCap.className = "vertical-caption";
  srcCap.textContent = isMenk ? dict.menkPreviewCaption : dict.unicodeInputCaption;
  const srcGlyph = document.createElement("span");
  srcGlyph.className = isMenk ? "menk-vertical" : "utn-vertical";
  srcGlyph.textContent = inputText;
  srcCol.appendChild(srcCap);
  srcCol.appendChild(srcGlyph);

  const utnCol = document.createElement("div");
  utnCol.className = "glyph-col utn-col";
  const utnCap = document.createElement("span");
  utnCap.className = "vertical-caption";
  utnCap.textContent = isMenk ? dict.utnPreviewCaption : dict.minimizedCaption;
  const utnGlyph = document.createElement("span");
  utnGlyph.className = "utn-vertical";
  utnGlyph.textContent = sol.unicode;
  utnCol.appendChild(utnCap);
  utnCol.appendChild(utnGlyph);

  compare.appendChild(srcCol);
  compare.appendChild(utnCol);

  // Horizontal text + code points
  const textCol = document.createElement("div");
  textCol.className = "solution-text-col";

  const unicodeStr = document.createElement("p");
  unicodeStr.className = "unicode-string";
  unicodeStr.textContent = sol.unicode;
  textCol.appendChild(unicodeStr);

  const cps = document.createElement("div");
  cps.className = "codepoints";
  renderCodepoints(cps, sol.unicode);
  textCol.appendChild(cps);

  visual.appendChild(compare);
  visual.appendChild(textCol);
  body.appendChild(visual);

  // Per-letter breakdown
  if (sol.letters && sol.letters.length > 0) {
    const lettersSec = document.createElement("div");
    lettersSec.className = "letters-section";

    const title = document.createElement("p");
    title.className = "letters-title";
    title.textContent = dict.lettersBreakdown;
    lettersSec.appendChild(title);

    const grid = document.createElement("div");
    grid.className = "letters-grid";
    for (const item of sol.letters) {
      const chip = document.createElement("div");
      chip.className = item.fvs ? "letter-chip has-fvs" : "letter-chip";

      const glyph = document.createElement("span");
      glyph.className = "letter-glyph";
      glyph.textContent = item.letter;
      chip.appendChild(glyph);

      const meta = document.createElement("span");
      meta.className = "letter-meta";
      meta.textContent = item.position;
      chip.appendChild(meta);

      const written = document.createElement("span");
      written.className = "letter-written";
      written.textContent = item.written.join("+");
      chip.appendChild(written);

      if (item.fvs) {
        const fvs = document.createElement("span");
        fvs.className = "letter-fvs";
        fvs.textContent = item.fvs;
        chip.appendChild(fvs);
      }

      grid.appendChild(chip);
    }

    lettersSec.appendChild(grid);
    body.appendChild(lettersSec);
  }

  card.appendChild(body);
  return card;
}

function syncAndSolve() {
  const dict = t();
  const isMenk = state.mode === "menk";
  const wordText = currentWord().trim();
  const charLen = [...wordText].length;
  els.wordCount.textContent = dict.charCount(charLen);
  els.wordVerticalPreview.textContent = wordText;
  renderCodepoints(els.wordCodepoints, wordText);
  renderSamples();
  if (isMenk) {
    updateLatinBadge();
  }

  if (!state.wasmReady) {
    return;
  }

  if (wordText.length === 0) {
    if (isMenk && state.latinCustom === null) {
      els.latinInput.value = "";
    }
    renderUnits([]);
    els.errorBox.hidden = true;
    els.solutionsList.replaceChildren();
    els.emptyState.hidden = false;
    els.solutionCountPill.textContent = dict.countEmpty;
    els.solutionCountPill.className = "count-pill";
    return;
  }

  let rawJson;
  if (isMenk) {
    if (state.latinCustom === null) {
      try {
        els.latinInput.value = infer_standard_latin(wordText);
      } catch {
        els.latinInput.value = "";
      }
    }
    const trimmedLatin = state.latinCustom === null ? "" : state.latinCustom.trim();
    const latinArg = trimmedLatin === "" ? undefined : trimmedLatin;
    rawJson = resolve_menk_to_unicode(wordText, latinArg, state.useKha);
  } else {
    rawJson = minimize_unicode_fvs_json(wordText);
  }

  const payload = JSON.parse(rawJson);

  if (!payload.ok) {
    if (!isMenk || payload.error.kind === "InvalidMenkChar") {
      renderUnits([]);
    }
    renderError(payload.error);
    return;
  }

  renderUnits(payload.units);
  els.errorBox.hidden = true;
  els.emptyState.hidden = true;
  els.solutionsList.replaceChildren();

  const solutions = payload.solutions || [];
  els.solutionCountPill.textContent = dict.countSolutions(solutions.length);
  els.solutionCountPill.className =
    solutions.length > 1 ? "count-pill multi" : "count-pill";

  for (let i = 0; i < solutions.length; i += 1) {
    els.solutionsList.appendChild(
      createSolutionCard(solutions[i], i, wordText, state.mode, payload.input_fvs_count)
    );
  }
}

function bindEvents() {
  els.langZh.addEventListener("click", () => {
    state.lang = "zh";
    applyLanguage();
  });
  els.langEn.addEventListener("click", () => {
    state.lang = "en";
    applyLanguage();
  });

  els.modeMenk.addEventListener("click", () => setMode("menk"));
  els.modeUnicode.addEventListener("click", () => setMode("unicode"));

  els.wordInput.addEventListener("input", () => {
    const val = els.wordInput.value;
    const detected = detectInputMode(val);
    if (detected && detected !== state.mode) {
      state.mode = detected;
      if (detected === "unicode") {
        els.wordCodesDetails.open = true;
      }
      applyModeUI();
    }
    if (state.mode === "menk") {
      state.menk = val;
      state.latinCustom = null;
    } else {
      state.unicode = val;
    }
    syncAndSolve();
  });

  els.latinInput.addEventListener("input", () => {
    state.latinCustom = els.latinInput.value;
    syncAndSolve();
  });

  const resetLatin = () => {
    state.latinCustom = null;
    syncAndSolve();
  };
  els.resetLatinBtn.addEventListener("click", resetLatin);
  els.errorResetLatinBtn.addEventListener("click", resetLatin);

  els.clearBtn.addEventListener("click", () => {
    if (state.mode === "menk") {
      state.menk = "";
      state.latinCustom = null;
      els.latinInput.value = "";
    } else {
      state.unicode = "";
    }
    els.wordInput.value = "";
    syncAndSolve();
  });

  els.kKa.addEventListener("click", () => {
    state.useKha = false;
    els.kKa.classList.add("active");
    els.kKha.classList.remove("active");
    syncAndSolve();
  });
  els.kKha.addEventListener("click", () => {
    state.useKha = true;
    els.kKha.classList.add("active");
    els.kKa.classList.remove("active");
    syncAndSolve();
  });
}

async function bootstrap() {
  buildStaticControls();
  bindEvents();
  els.wordInput.value = currentWord();
  els.wasmStatus.classList.add("loading");
  applyLanguage();

  try {
    await init();
    state.wasmReady = true;
    els.wasmStatus.classList.remove("loading");
    els.wasmStatus.textContent = t().wasmReady;
    syncAndSolve();
  } catch {
    els.wasmStatus.classList.remove("loading");
    els.wasmStatus.classList.add("failed");
    els.wasmStatus.textContent = t().wasmFailed;
  }
}

bootstrap();
