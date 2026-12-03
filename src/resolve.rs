//! Resolve all valid minimal-FVS UTN #57 Unicode Mongolian solutions for a word from UTN #57 shapes and pure Unicode Mongolian letters.
//!
//! 根据单词的 UTN #57 位置书写单元（`PositionedWrittenUnit`）与纯蒙古文 Unicode 基础字母串（`U+1820..=U+1842`，不含 `FVS` / `MVS`），
//! 从目标字形自动推导词尾分写 `Chachlag` 的 `MVS`（`U+180E` + `ᠠ`/`ᠡ`），枚举全部合法的逐字母子字形切分路径，并为每条路径计算出严格最少 `FVS` 的标准 Unicode 解法。

use crate::generated::utn57_variants::utn57_letter_variants;
use crate::{get_standard_latin, menk_word_to_utn57, KLetter, MenkShapeError};
use mongol_norm::{Fvs, Locale, Position, PositionedWrittenUnit, Shaper, WrittenUnit};
use std::error::Error;
use std::fmt::{self, Display};
use std::sync::OnceLock;

/// Per-letter shape and FVS assignment inside a [`Solution`].
///
/// 单个匹配解法（[`Solution`]）中，单个蒙古文字母对应的位置、子字形与 FVS 明细。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ResolvedLetter {
    /// Unicode Mongolian base letter (`U+1820..=U+1842`).
    /// 蒙古文 Unicode 基础字母（`U+1820..=U+1842`）。
    pub letter: char,
    /// Positional slot of this letter (`Isol`, `Init`, `Medi`, `Fina`).
    /// 该字母所处的位置槽位（`Isol`、`Init`、`Medi`、`Fina`）。
    pub position: Position,
    /// Canonical expanded UTN #57 written units attributed to this letter by [`mongol_norm::Shaper::shape_detailed`].
    /// [`mongol_norm::Shaper::shape_detailed`] 归属到该字母的规范展开 UTN #57 书写单元序列（如 `[A]` 或 `[A, A]`）。
    pub written: Vec<WrittenUnit>,
    /// Minimal FVS attached to this letter (`None` when the contextual default already produces `written`).
    /// 当前字母最终保留的最小 FVS（若默认上下文规则已能产出 `written` 则为 `None`）。
    pub fvs: Option<Fvs>,
}

/// One valid minimal-FVS word solution matching the target UTN #57 glyph shape.
///
/// 匹配目标 UTN #57 字形的一条完整解法（包含最终最少 FVS 的 Unicode 字符串及逐字母明细）。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Solution {
    /// Canonical Unicode Mongolian word with minimal `FVS` (and Chachlag `MVS` `U+180E` when applicable).
    /// 最终生成的带最少 `FVS`（及词尾分写 `Chachlag` 所需的 `MVS` `U+180E`）的蒙古文 Unicode 字符串。
    pub unicode: String,
    /// Total number of `FVS` characters inserted in [`Self::unicode`].
    /// [`Self::unicode`] 中实际附加的 `FVS` 总数。
    pub fvs_count: usize,
    /// Per-letter breakdown in 1-to-1 correspondence with the input `letters`.
    /// 与输入 `letters` 按顺序一一对应的逐字母子字形与 `FVS` 明细。
    pub letters: Vec<ResolvedLetter>,
    /// Whether FVS minimization fell back to greedy right-to-left stripping after exhausting the
    /// exact subset-search budget (`false` = proven globally minimal FVS; `true` = valid minimal
    /// rendering produced via greedy fallback, flagged for optional manual review).
    /// 是否在精确子集搜索预算耗尽后回退到了从右向左贪心剥离（`false` = 精确搜索保证全局最少 FVS；`true` = 走了贪心回退，字形仍严格正确，可供后续人工复核是否有多余 FVS）。
    pub used_greedy_fallback: bool,
}

/// Error returned when resolving UTN #57 [`PositionedWrittenUnit`]s or a Menk PUA word with
/// Mongolian letters / single-character Latin into Unicode Mongolian.
///
/// 将 UTN #57 [`PositionedWrittenUnit`] 或蒙科立词串结合蒙古文字母 / 单字符拉丁转写求解为标准蒙古文 Unicode 时返回的错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResolveError {
    /// Input Menk PUA word contains a character outside `U+E264..=U+E34F`.
    /// 输入的蒙科立词串包含不在范围 `U+E264..=U+E34F` 内的字符。
    InvalidMenkChar(MenkShapeError),
    /// Input `letters` string contains a character outside `U+1820..=U+1842` at 0-based char `index`.
    /// 输入的 `letters` 在第 `index` 个字符（从 0 计数）处包含不在基础字母范围 `U+1820..=U+1842` 内的字符。
    InvalidLetter {
        /// 0-based character index in `letters.chars()`.
        /// `letters.chars()` 中的字符下标（从 0 开始）。
        index: usize,
        /// Offending character.
        /// 触发错误的字符。
        character: char,
    },
    /// Input `latin` string contains a character not in the 34-letter single-character Mongolian Latin inventory at 0-based char `index`.
    /// 输入的 `latin` 在第 `index` 个字符（从 0 计数）处包含不在单字符蒙古文拉丁字母表内的字符。
    InvalidLatin {
        /// 0-based character index in `latin.chars()`.
        /// `latin.chars()` 中的字符下标（从 0 开始）。
        index: usize,
        /// Offending character.
        /// 触发错误的字符。
        character: char,
    },
    /// Target positioned written-unit sequence or Unicode Mongolian word was rejected by [`mongol_norm::Shaper`].
    /// 目标位置书写单元序列或国际编码蒙古文单词未通过 [`mongol_norm::Shaper`] 校验。
    TargetNormalization(mongol_norm::Error),
    /// No FVS assignment for the given Mongolian letters matches the target UTN #57 glyph shape.
    /// 在给定的蒙古文字母序列下，没有任何 FVS 组合能够生成与目标一致的 UTN #57 字形。
    ShapeMismatch,
}

impl Display for ResolveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMenkChar(err) => write!(f, "{err}"),
            Self::InvalidLetter { index, character } => write!(
                f,
                "invalid Mongolian letter {:?} (U+{:04X}) at char index {} (expected U+1820..=U+1842)",
                character, *character as u32, index
            ),
            Self::InvalidLatin { index, character } => write!(
                f,
                "invalid Mongolian Latin character {:?} (U+{:04X}) at char index {}",
                character, *character as u32, index
            ),
            Self::TargetNormalization(err) => {
                write!(f, "failed to normalize target UTN #57 units: {err}")
            }
            Self::ShapeMismatch => {
                write!(
                    f,
                    "Mongolian letters cannot produce the target UTN #57 shape"
                )
            }
        }
    }
}

impl Error for ResolveError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::InvalidMenkChar(err) => Some(err),
            Self::TargetNormalization(err) => Some(err),
            Self::InvalidLetter { .. } | Self::InvalidLatin { .. } | Self::ShapeMismatch => None,
        }
    }
}

impl From<MenkShapeError> for ResolveError {
    fn from(err: MenkShapeError) -> Self {
        Self::InvalidMenkChar(err)
    }
}

impl From<mongol_norm::Error> for ResolveError {
    fn from(err: mongol_norm::Error) -> Self {
        Self::TargetNormalization(err)
    }
}

pub use mongol_norm::is_mongolian_letter;

/// Map one single-character Mongolian Latin letter (case-insensitive, plus `ö`/`ü` aliases)
/// 1-to-1 onto its Unicode Mongolian base letter (`U+1820..=U+1842`), using `k_letter` for `'k'`/`'K'`.
///
/// 将单个蒙古文单字符拉丁字母（兼容大小写及 `ö`/`ü` 别名）一对一映射为标准蒙古文 Unicode 基础字母（`U+1820..=U+1842`），
/// 其中 `'k'` / `'K'` 按 `k_letter` 映射为 `'ᠺ'`（内蒙古）或 `'ᠻ'`（蒙古国）。
pub const fn latin_to_mongolian_letter(ch: char, k_letter: KLetter) -> Option<char> {
    match ch {
        'a' | 'A' => Some('ᠠ'),             // U+1820
        'e' | 'E' => Some('ᠡ'),             // U+1821
        'i' | 'I' => Some('ᠢ'),             // U+1822
        'o' | 'O' => Some('ᠣ'),             // U+1823
        'u' | 'U' => Some('ᠤ'),             // U+1824
        'ɵ' | 'Ɵ' | 'ö' | 'Ö' => Some('ᠥ'), // U+1825
        'ʉ' | 'Ʉ' | 'ü' | 'Ü' => Some('ᠦ'), // U+1826
        'ë' | 'Ë' => Some('ᠧ'),             // U+1827
        'n' | 'N' => Some('ᠨ'),             // U+1828
        'ŋ' | 'Ŋ' => Some('ᠩ'),             // U+1829
        'b' | 'B' => Some('ᠪ'),             // U+182A
        'p' | 'P' => Some('ᠫ'),             // U+182B
        'h' | 'H' => Some('ᠬ'),             // U+182C
        'g' | 'G' => Some('ᠭ'),             // U+182D
        'm' | 'M' => Some('ᠮ'),             // U+182E
        'l' | 'L' => Some('ᠯ'),             // U+182F
        's' | 'S' => Some('ᠰ'),             // U+1830
        'š' | 'Š' => Some('ᠱ'),             // U+1831
        't' | 'T' => Some('ᠲ'),             // U+1832
        'd' | 'D' => Some('ᠳ'),             // U+1833
        'c' | 'C' => Some('ᠴ'),             // U+1834
        'z' | 'Z' => Some('ᠵ'),             // U+1835
        'y' | 'Y' => Some('ᠶ'),             // U+1836
        'r' | 'R' => Some('ᠷ'),             // U+1837
        'w' | 'W' => Some('ᠸ'),             // U+1838
        'f' | 'F' => Some('ᠹ'),             // U+1839
        'k' | 'K' => Some(k_letter.as_char()),
        'č' | 'Č' => Some('ᠼ'), // U+183C
        'ž' | 'Ž' => Some('ᠽ'), // U+183D
        'ħ' | 'Ħ' => Some('ᠾ'), // U+183E
        'ř' | 'Ř' => Some('ᠿ'), // U+183F
        'ł' | 'Ł' => Some('ᡀ'), // U+1840
        'ẑ' | 'Ẑ' => Some('ᡁ'), // U+1841
        'ĉ' | 'Ĉ' => Some('ᡂ'), // U+1842
        _ => None,
    }
}

/// Convert a single-character Mongolian Latin string into pure Unicode Mongolian letters (`U+1820..=U+1842`).
///
/// 将单字符蒙古文拉丁字符串一对一转换为纯蒙古文 Unicode 基础字母串（`U+1820..=U+1842`）。
fn parse_latin_to_letters(latin: &str, k_letter: KLetter) -> Result<String, ResolveError> {
    let mut out = String::with_capacity(latin.len() * 3);
    for (index, character) in latin.chars().enumerate() {
        let letter = latin_to_mongolian_letter(character, k_letter)
            .ok_or(ResolveError::InvalidLatin { index, character })?;
        out.push(letter);
    }
    Ok(out)
}

/// Shared process-wide [`Shaper`] instance (`Shaper` is `Send + Sync`).
///
/// 进程级共享的 [`Shaper`] 实例（`Shaper` 实现了 `Send + Sync`，只需初始化一次）。
fn default_shaper() -> &'static Shaper {
    static SHAPER: OnceLock<Shaper> = OnceLock::new();
    SHAPER.get_or_init(|| Shaper::new(Locale::Mng))
}

/// Resolve a Menk PUA word (`U+E264..=U+E34F`) together with an optional single-character
/// Mongolian Latin spelling into all matching minimal-FVS UTN #57 Unicode [`Solution`]s, using
/// [`KLetter::Ka`] (`'ᠺ'` `U+183A`) for `'k'`.
///
/// - When `latin` is `Some(text)`, uses the caller-provided Latin spelling directly.
/// - When `latin` is `None`, automatically transcribes `menk_word` via [`get_standard_latin`] first.
///
/// Internally converts `menk_word` to UTN #57 [`PositionedWrittenUnit`]s via [`menk_word_to_utn57`],
/// maps each Latin letter 1-to-1 via [`latin_to_mongolian_letter`], and delegates to
/// [`written_units_and_letters_to_unicode`].
///
/// 将蒙科立（Menk PUA，`U+E264..=U+E34F`）词串与可选的单字符蒙古文拉丁转写结合，求解全部匹配的标准 UTN #57 Unicode
/// 最小 FVS 解法（`'k'` 默认映射为内蒙古标准 [`KLetter::Ka`] `'ᠺ'` `U+183A`）：
/// - 传入 `Some(latin)` 时直接使用指定的拉丁转写；
/// - 传入 `None` 时默认自动调用 [`get_standard_latin`] 从 `menk_word` 转写拉丁后再进行转换。
pub fn menk_word_and_latin_to_unicode(
    menk_word: &str,
    latin: Option<&str>,
) -> Result<Vec<Solution>, ResolveError> {
    menk_word_and_latin_to_unicode_with_k(menk_word, latin, KLetter::default())
}

/// Resolve a Menk PUA word (`U+E264..=U+E34F`) together with an optional single-character
/// Mongolian Latin spelling into all matching minimal-FVS UTN #57 Unicode [`Solution`]s with an
/// explicit [`KLetter`] choice (`'ᠺ'` vs `'ᠻ'`).
///
/// When `latin` is `None`, automatically transcribes `menk_word` via [`get_standard_latin`].
///
/// 按指定的 [`KLetter`]（`'ᠺ'` `U+183A` 或 `'ᠻ'` `U+183B`）将蒙科立词串与可选的单字符蒙古文拉丁转写求解为全部匹配的标准
/// UTN #57 Unicode 最小 FVS 解法；当 `latin` 为 `None` 时自动调用 [`get_standard_latin`] 转写拉丁。
pub fn menk_word_and_latin_to_unicode_with_k(
    menk_word: &str,
    latin: Option<&str>,
    k_letter: KLetter,
) -> Result<Vec<Solution>, ResolveError> {
    let units = menk_word_to_utn57(menk_word)?;
    let letters = match latin {
        Some(latin) => parse_latin_to_letters(latin, k_letter)?,
        None => {
            let inferred_latin = get_standard_latin(menk_word)?;
            parse_latin_to_letters(&inferred_latin, k_letter)?
        }
    };
    written_units_and_letters_to_unicode(&units, &letters)
}

/// Compute all valid minimal-FVS [`Solution`]s for a word from its UTN #57 [`PositionedWrittenUnit`]s
/// and pure Unicode Mongolian letters (`U+1820..=U+1842`, without `MVS` or `FVS`).
///
/// - Enumerates **every** valid per-letter written-unit decomposition that shapes to the target glyph
///   sequence (including trailing/standalone Chachlag `MVS` `U+180E` + `'ᠠ'`/`'ᠡ'`) without pruning
///   alternative FVS decompositions.
/// - Solves each decomposition for its strictly minimal `FVS` assignment while preserving each letter's
///   assigned written units.
/// - Returns a non-empty `Vec<Solution>` sorted by `fvs_count` ascending (fewest `FVS` first), or
///   [`ResolveError::ShapeMismatch`] if no decomposition matches.
/// - Accepts both Inner Mongolia `'ᠺ'` (`U+183A`, `K2`) and Mongolia `'ᠻ'` (`U+183B`, `K`) directly
///   in `letters`, aligning them automatically with `K` / `K2` glyph units.
///
/// 根据单词的 UTN #57 [`PositionedWrittenUnit`] 字形序列与纯蒙古文基础字母串（`U+1820..=U+1842`，不含 `MVS` / `FVS`）计算全部匹配解法：
/// - 枚举能够拼出目标字形（含词尾或独立分写 `Chachlag` 的 `MVS` `U+180E` + `'ᠠ'`/`'ᠡ'`）的**全部**合法逐字母子字形切分路径（不做 0-FVS 剪枝）；
/// - 对每条切分路径求解保持逐字母子字形不变的严格最少 `FVS` 组合；
/// - 返回按 `fvs_count` 升序排列（最少 `FVS` 在前）的非空 `Vec<Solution>`；若无任何合法解法则返回 [`ResolveError::ShapeMismatch`]；
/// - `letters` 中可直接使用内蒙古标准 `'ᠺ'`（`U+183A`）或蒙古国标准 `'ᠻ'`（`U+183B`），自动与字形中的 `K` / `K2` 对齐。
pub fn written_units_and_letters_to_unicode(
    units: &[PositionedWrittenUnit],
    letters: &str,
) -> Result<Vec<Solution>, ResolveError> {
    let letter_vec = parse_mongolian_letters(letters)?;
    if units.is_empty() {
        if !letter_vec.is_empty() {
            return Err(ResolveError::ShapeMismatch);
        }
        return Ok(vec![Solution {
            unicode: String::new(),
            fvs_count: 0,
            letters: Vec::new(),
            used_greedy_fallback: false,
        }]);
    }
    if letter_vec.is_empty() {
        return Err(ResolveError::ShapeMismatch);
    }

    let shaper = default_shaper();

    // Align `WrittenUnit::K` / `WrittenUnit::K2` in `units` left-to-right with `'ᠺ'` (`U+183A`, `K2`)
    // and `'ᠻ'` (`U+183B`, `K`) in `letters`, since both share identical visual glyphs in UTN #57.
    // 由于 `'ᠺ'`（`U+183A`，`K2`）与 `'ᠻ'`（`U+183B`，`K`）在 UTN #57 中视觉字形相同，按 `letters` 中的顺序对齐目标单元中的 `K` / `K2`。
    let mut k_targets = letter_vec.iter().filter_map(|&ch| match ch {
        '\u{183A}' => Some(WrittenUnit::K2), // 'ᠺ' U+183A MONGOLIAN LETTER KA
        '\u{183B}' => Some(WrittenUnit::K),  // 'ᠻ' U+183B MONGOLIAN LETTER KHA
        _ => None,
    });
    let adjusted_units: Vec<PositionedWrittenUnit> = units
        .iter()
        .map(|item| {
            if matches!(item.unit, WrittenUnit::K | WrittenUnit::K2) {
                if let Some(target_k) = k_targets.next() {
                    return PositionedWrittenUnit::new(target_k, item.position);
                }
            }
            *item
        })
        .collect();

    let target_shape = shaper.canonical_positioned_units(&adjusted_units)?;
    resolve_target_shape_and_letters(shaper, &target_shape, &letter_vec)
}

/// Core solver shared by [`written_units_and_letters_to_unicode`] and [`minimize_unicode_fvs`]:
/// given a canonical `target_shape` and pure Hudum `letter_vec`, enumerate all valid per-letter
/// decompositions and return every minimal-FVS [`Solution`] sorted by `fvs_count` ascending.
///
/// [`written_units_and_letters_to_unicode`] 与 [`minimize_unicode_fvs`] 共用的核心求解流程：
/// 给定规范目标字形 `target_shape` 与纯胡都木基础字母序列 `letter_vec`，枚举全部合法切分并按 `fvs_count` 升序返回全部最少 FVS 解法。
fn resolve_target_shape_and_letters(
    shaper: &Shaper,
    target_shape: &[WrittenUnit],
    letter_vec: &[char],
) -> Result<Vec<Solution>, ResolveError> {
    let target = parse_word_target(target_shape).ok_or(ResolveError::ShapeMismatch)?;

    let (stem_letters, chachlag_slot) = if target.has_chachlag {
        let last = *letter_vec.last().expect("letter_vec is non-empty");
        let slot = resolve_chachlag_slot(shaper, last).ok_or(ResolveError::ShapeMismatch)?;
        let stem = &letter_vec[..letter_vec.len() - 1];
        if stem.is_empty() != target.stem_units.is_empty() {
            return Err(ResolveError::ShapeMismatch);
        }
        (stem, Some(slot))
    } else {
        (letter_vec, None)
    };

    // 1. Enumerate all valid per-letter variant decompositions.
    // 1. 枚举全部合法的逐字母变体切分路径。
    let raw_paths = enumerate_paths(shaper, target.stem_units, stem_letters, chachlag_slot);
    if raw_paths.is_empty() {
        return Err(ResolveError::ShapeMismatch);
    }

    // 2. Verify each decomposition in full word context, skip duplicate per-letter shapes, and
    //    solve each unique path for its minimal-FVS rendering.
    // 2. 在整词上下文中校验每条切分路径并提取权威逐字母单元，去重后逐条求解最少 FVS 编码。
    let mut solutions: Vec<Solution> = Vec::with_capacity(raw_paths.len());
    for path in raw_paths {
        let Some((full, expected_written)) =
            resolve_path_expected(shaper, &path, target.has_chachlag, target_shape)
        else {
            continue;
        };
        if solutions.iter().any(|sol| {
            sol.letters
                .iter()
                .zip(&expected_written)
                .all(|(rl, w)| rl.written == *w)
        }) {
            continue;
        }
        solutions.extend(
            FvsMinimizer::new(shaper, path, target.has_chachlag, full, expected_written).solve(),
        );
    }

    if solutions.is_empty() {
        return Err(ResolveError::ShapeMismatch);
    }

    // 3. Stable sort by `fvs_count` ascending so 0-FVS / fewest-FVS solutions come first.
    // 3. 按 `fvs_count` 升序稳定排序，保证 0-FVS 及最少 FVS 的解法排在最前。
    solutions.sort_by_key(|s| s.fvs_count);
    Ok(solutions)
}

/// Minimize `FVS` on a standard Unicode Mongolian word (`U+1820..=U+1842` with optional `FVS`
/// and Chachlag `MVS`/`NNBSP`) while preserving both the input base-letter order and its exact
/// per-letter UTN #57 shape split (`Shaper::shape_detailed`).
///
/// - Preserves every base letter (`U+1820..=U+1842`) in order and keeps the per-letter canonical
///   written-unit split produced by [`mongol_norm::Shaper::shape_detailed`] on `word` (never
///   switching to a different letter-boundary decomposition).
/// - Strips redundant (and invalid/ignored) `FVS` characters and returns minimal-FVS [`Solution`]s
///   that reproduce that exact per-letter shape. When multiple placements tie at the minimum
///   `fvs_count`, placements whose `FVS` directly changes its own letter are preferred over
///   side-effect-only placements that leave their own letter unchanged and only alter a neighbor
///   via cross-letter rules (e.g. `"ᠬ\u{180D}ᠣ"` normalizes to `"ᠬᠣ\u{180C}"`,
///   `"ᠠᠨ\u{180E}ᠠ\u{180C}"` to `"ᠠᠨ\u{180C}\u{180E}ᠠ"`, and `"ᠪᠦᠦ\u{180D}"` to `"ᠪᠦ\u{180B}ᠦ"`).
/// - Accepts single words only (one contiguous stem plus optional trailing/standalone Chachlag
///   `MVS`/`NNBSP` + `'ᠠ'`/`'ᠡ'`, normalized to `U+180E`); words containing `ZWJ`, `ZWNJ`,
///   `Nirugu`, mid-word `MVS`, or suffix `MVS` return [`ResolveError::ShapeMismatch`].
/// - Non-Mongolian characters return [`ResolveError::TargetNormalization`], and non-Hudum
///   Mongolian-block letters outside `U+1820..=U+1842` return [`ResolveError::InvalidLetter`].
///
/// 对标准国际编码（Unicode）蒙古文单词最小化 `FVS`：在严格保持原词基础字母顺序（`U+1820..=U+1842`）与
/// 原词逐字母 UTN #57 字形切分（[`mongol_norm::Shaper::shape_detailed`]）不变的前提下，去除冗余（或无效）`FVS`，
/// 返回该固定切分路径下的最少 FVS [`Solution`]；若同一最小 `fvs_count` 存在多个放置位置，优先保留
/// 直接改变本字母字形的 FVS，过滤仅靠跨字母副作用改变邻字母的 FVS（例如 `"ᠬ\u{180D}ᠣ"` 规范为
/// `"ᠬᠣ\u{180C}"`、`"ᠠᠨ\u{180E}ᠠ\u{180C}"` 规范为 `"ᠠᠨ\u{180C}\u{180E}ᠠ"`、`"ᠪᠦᠦ\u{180D}"` 规范为 `"ᠪᠦ\u{180B}ᠦ"`）：
/// - 仅支持单词（一段连续词干 + 可选词尾或独立分写 `Chachlag` `MVS`/`NNBSP` + `'ᠠ'`/`'ᠡ'`，统一输出 `U+180E`）；
///   含 `ZWJ`、`ZWNJ`、`Nirugu`、词中 `MVS` 或格助词 `MVS` 时返回 [`ResolveError::ShapeMismatch`]；
/// - 含非蒙古文字符时返回 [`ResolveError::TargetNormalization`]；含 `U+1820..=U+1842` 之外的其他蒙古文区块字母时返回 [`ResolveError::InvalidLetter`]。
pub fn minimize_unicode_fvs(word: &str) -> Result<Vec<Solution>, ResolveError> {
    if word.is_empty() {
        return Ok(vec![Solution {
            unicode: String::new(),
            fvs_count: 0,
            letters: Vec::new(),
            used_greedy_fallback: false,
        }]);
    }

    let shaper = default_shaper();
    let details = shaper.shape_detailed(word)?;

    for (index, ch) in word.chars().enumerate() {
        if matches!(ch, NIRUGU | ZWNJ | ZWJ) {
            return Err(ResolveError::ShapeMismatch);
        }
        if !is_hudum_letter(ch) && Fvs::from_cp(ch as u32).is_none() && !matches!(ch, MVS | NNBSP) {
            return Err(ResolveError::InvalidLetter {
                index,
                character: ch,
            });
        }
    }

    let mut target_shape = Vec::with_capacity(details.len() * 2);
    let mut letter_vec = Vec::with_capacity(details.len());
    let mut expected_per_letter = Vec::with_capacity(details.len());
    for tok in details {
        target_shape.extend_from_slice(&tok.written);
        if tok.alias.is_some() {
            letter_vec.push(tok.cp);
            expected_per_letter.push((tok.position, tok.written));
        }
    }

    if letter_vec.is_empty() {
        return Err(ResolveError::ShapeMismatch);
    }

    let mut solutions = resolve_target_shape_and_letters(shaper, &target_shape, &letter_vec)?;
    solutions.retain(|sol| {
        sol.letters.len() == expected_per_letter.len()
            && sol
                .letters
                .iter()
                .zip(&expected_per_letter)
                .all(|(rl, (pos, w))| rl.position == *pos && rl.written == *w)
    });
    if solutions.is_empty() {
        return Err(ResolveError::ShapeMismatch);
    }
    Ok(solutions)
}

/// Validate that every character in `letters` is a pure Traditional Mongolian letter (`U+1820..=U+1842`).
///
/// 校验 `letters` 中的每个字符均属于纯蒙古文基础字母（`U+1820..=U+1842`）；出现任何其他字符（含 `MVS` / `FVS`）即报错。
fn parse_mongolian_letters(letters: &str) -> Result<Vec<char>, ResolveError> {
    let mut out = Vec::with_capacity(letters.len() / 3);
    for (index, character) in letters.chars().enumerate() {
        if !is_hudum_letter(character) {
            return Err(ResolveError::InvalidLetter { index, character });
        }
        out.push(character);
    }
    Ok(out)
}

/// Parsed single-word target shape: one contiguous stem chain plus optional trailing Chachlag (`MVS + Aa`).
///
/// 解析后的单词目标字形：一段连续词干 + 可选的词尾（或独立）分写 `Chachlag`（`MVS + Aa`）。
struct WordTarget<'a> {
    stem_units: &'a [WrittenUnit],
    has_chachlag: bool,
}

/// Parse canonical single-word `shape` (`Shaper::shape` output).
/// Only trailing/standalone Chachlag (`MVS + Aa`) is accepted as a control sequence;
/// suffixes (`MVS + non-Aa`), mid-word `MVS`, `ZWNJ`, `ZWJ`, etc. return `None`.
///
/// 解析单个单词的规范字形：仅允许词尾或独立的分写 `Chachlag`（`MVS + Aa`）；
/// 格助词（`MVS + 非 Aa`）、词中 `MVS` 及 `ZWNJ` / `ZWJ` 等均视为非单词返回 `None`。
fn parse_word_target(shape: &[WrittenUnit]) -> Option<WordTarget<'_>> {
    let (stem_units, has_chachlag) = match shape {
        [stem @ .., WrittenUnit::Mvs, WrittenUnit::Aa] => (stem, true),
        _ => (shape, false),
    };
    if (!has_chachlag && stem_units.is_empty()) || stem_units.iter().any(|u| u.is_structural()) {
        return None;
    }
    Some(WordTarget {
        stem_units,
        has_chachlag,
    })
}

const LETTER_START: u32 = 0x1820;
const LETTER_END: u32 = 0x1842;
const LETTER_COUNT: usize = (LETTER_END - LETTER_START) as usize + 1;

/// `U+180A` MONGOLIAN NIRUGU.
const NIRUGU: char = '\u{180A}';
/// `U+180E` MONGOLIAN VOWEL SEPARATOR (`MVS`).
const MVS: char = '\u{180E}';
/// `U+200C` ZERO WIDTH NON-JOINER (`ZWNJ`).
const ZWNJ: char = '\u{200C}';
/// `U+200D` ZERO WIDTH JOINER (`ZWJ`).
const ZWJ: char = '\u{200D}';
/// `U+202F` NARROW NO-BREAK SPACE (`NNBSP`).
const NNBSP: char = '\u{202F}';

const fn is_hudum_letter(ch: char) -> bool {
    let cp = ch as u32;
    cp >= LETTER_START && cp <= LETTER_END
}

const fn position_index(position: Position) -> usize {
    match position {
        Position::Isol => 0,
        Position::Init => 1,
        Position::Medi => 2,
        Position::Fina => 3,
    }
}

/// Deduplicated candidate variant for `(letter, position)` with canonical single-letter units
/// queried dynamically from [`mongol_norm::Shaper::shape_detailed`].
///
/// 单个 `(字母, 位置)` 的去重候选变体，其单字母规范展开单元在初始化时直接向
/// [`mongol_norm::Shaper::shape_detailed`] 查询，避免在本仓库复写上游展开规则。
#[derive(Clone, Debug)]
struct PinningVariant {
    fvs: Option<Fvs>,
    expanded_written: Vec<WrittenUnit>,
}

/// Build the process-wide `(letter, position) -> Vec<PinningVariant>` cache by probing
/// [`Shaper::shape_detailed`] on every UTN #57 variant once.
///
/// 通过对全部 UTN #57 变体调用一次 [`Shaper::shape_detailed`]，构建进程级 `(字母, 位置)` 候选变体缓存。
fn build_pinning_variant_table(shaper: &Shaper) -> Vec<Vec<PinningVariant>> {
    let mut table = Vec::with_capacity(LETTER_COUNT * Position::ALL.len());
    for cp in LETTER_START..=LETTER_END {
        let ch = char::from_u32(cp).expect("U+1820..=U+1842 are valid scalar values");
        for pos in Position::ALL {
            let mut ordered = utn57_letter_variants(ch, pos).to_vec();
            // Prefer explicit `Some(Fvs)` before `None` when deduplicating identical expanded shapes,
            // while keeping default variants earlier for deterministic tie-breaking.
            // 去重时优先保留带显式 `Some(Fvs)` 的条目以便锁定字形，同时优先保留默认变体以维持稳定排序。
            ordered.sort_by_key(|v| (v.fvs.is_none(), !v.default, v.fvs.map_or(0, Fvs::index)));

            let mut deduped: Vec<(bool, Option<Fvs>, Vec<WrittenUnit>)> = Vec::new();
            for var in ordered {
                let (sample, tok_idx) = match (pos, var.fvs) {
                    (Position::Isol, Some(fvs)) => (format!("{ch}{}", fvs.as_char()), 0),
                    (Position::Isol, None) => (ch.to_string(), 0),
                    (Position::Init, Some(fvs)) => (format!("{ch}{}{ZWJ}", fvs.as_char()), 0),
                    (Position::Init, None) => (format!("{ch}{ZWJ}"), 0),
                    (Position::Medi, Some(fvs)) => (format!("{ZWJ}{ch}{}{ZWJ}", fvs.as_char()), 1),
                    (Position::Medi, None) => (format!("{ZWJ}{ch}{ZWJ}"), 1),
                    (Position::Fina, Some(fvs)) => (format!("{ZWJ}{ch}{}", fvs.as_char()), 1),
                    (Position::Fina, None) => (format!("{ZWJ}{ch}"), 1),
                };
                let expanded_written = shaper
                    .shape_detailed(&sample)
                    .expect("valid UTN #57 letter variant must shape")
                    .swap_remove(tok_idx)
                    .written;
                if !deduped.iter().any(|(_, _, w)| *w == expanded_written) {
                    deduped.push((var.default, var.fvs, expanded_written));
                }
            }
            deduped.sort_by_key(|(default, fvs, _)| (!*default, fvs.map_or(0, Fvs::index)));
            table.push(
                deduped
                    .into_iter()
                    .map(|(_, fvs, expanded_written)| PinningVariant {
                        fvs,
                        expanded_written,
                    })
                    .collect(),
            );
        }
    }
    table
}

/// Look up cached deduplicated [`PinningVariant`]s for `(letter, position)`.
///
/// 查询缓存中 `(letter, position)` 对应的去重 [`PinningVariant`] 列表。
fn pinning_variants(
    shaper: &Shaper,
    letter: char,
    position: Position,
) -> &'static [PinningVariant] {
    static TABLE: OnceLock<Vec<Vec<PinningVariant>>> = OnceLock::new();
    let table = TABLE.get_or_init(|| build_pinning_variant_table(shaper));
    let cp = letter as u32;
    if !(LETTER_START..=LETTER_END).contains(&cp) {
        return &[];
    }
    let idx = (cp - LETTER_START) as usize * Position::ALL.len() + position_index(position);
    &table[idx]
}

/// Build the fixed Chachlag [`LetterSlot`] for `'ᠠ'` (`U+1820`) or `'ᠡ'` (`U+1821`) matching `Aa:isol`.
/// Any other letter returns `None`.
///
/// 为分写字尾 `'ᠠ'`（`U+1820`）或 `'ᠡ'`（`U+1821`）构造对应 `Aa:isol` 的固定 [`LetterSlot`]；其他字母返回 `None`。
fn resolve_chachlag_slot(shaper: &Shaper, letter: char) -> Option<LetterSlot> {
    if !matches!(letter, 'ᠠ' | 'ᠡ') {
        return None;
    }
    let var = pinning_variants(shaper, letter, Position::Isol)
        .iter()
        .find(|v| v.expanded_written == [WrittenUnit::Aa])?;
    Some(LetterSlot {
        letter,
        position: Position::Isol,
        pin_fvs: var.fvs,
        kept_fvs: None,
    })
}

/// Positional slot (`Isol`, `Init`, `Medi`, `Fina`) of letter `index` inside a single contiguous chain of length `count`.
///
/// 计算长度为 `count` 的单条连写链中第 `index` 个字母的固定位置（`Isol`、`Init`、`Medi`、`Fina`）。
const fn letter_position(index: usize, count: usize) -> Position {
    match (index, count) {
        (0, 1) => Position::Isol,
        (0, _) => Position::Init,
        _ if index + 1 == count => Position::Fina,
        _ => Position::Medi,
    }
}

/// Check whether `raw_units` in a sub-chain matches `target_units` after UTN #57 duplicate
/// unification via [`Shaper::canonical_units`].
///
/// 检查子链的 `raw_units` 经 [`Shaper::canonical_units`] 统一同形异码后是否与 `target_units` 完全一致。
fn matches_chain_units(
    shaper: &Shaper,
    raw_units: &[WrittenUnit],
    target_units: &[WrittenUnit],
) -> bool {
    raw_units == target_units || shaper.canonical_units(raw_units) == target_units
}

/// Check whether `cur_units` (emitted by non-final stem letters) matches a strict prefix of
/// `target_units`.
///
/// Since `mongol-norm >= 0.5` unifies duplicates strictly by 1 → 2 expansion (`E1–E9`) and never
/// contracts units in `shape` / `canonical_units`, units emitted by earlier letters are never
/// altered or merged by later letters, so exact strict-prefix matching is both sound and complete.
///
/// 校验非末位字母已生成的 `cur_units` 是否为 `target_units` 的严格前缀：
/// `mongol-norm >= 0.5` 在塑形阶段仅做 1 → 2 纯展开（`E1–E9`）而不做合并，前序字母产出的单元不会被后续字母修改或合并，
/// 因此直接做严格前缀匹配既完备又无须耦合上游合并规则。
fn matches_chain_prefix(cur_units: &[WrittenUnit], target_units: &[WrittenUnit]) -> bool {
    cur_units.len() < target_units.len() && target_units.starts_with(cur_units)
}

/// Internal per-letter state during path enumeration and FVS minimization.
///
/// 路径枚举与 FVS 最小化过程中单个蒙古文字母的位置与 FVS 状态。
#[derive(Clone, Copy, Debug)]
struct LetterSlot {
    letter: char,
    position: Position,
    pin_fvs: Option<Fvs>,
    kept_fvs: Option<Fvs>,
}

/// Backtracking enumerator that maps a single contiguous stem (`stem_letters` -> `stem_units`)
/// plus an optional fixed Chachlag tail (`MVS + ᠠ/ᠡ`).
///
/// 将单条连续词干（`stem_letters` -> `stem_units`）及可选词尾分写 `Chachlag`（`MVS + ᠠ/ᠡ`）做回溯切分的枚举器。
struct PathEnumerator<'a> {
    shaper: &'a Shaper,
    stem_units: &'a [WrittenUnit],
    stem_letters: &'a [char],
    chachlag_slot: Option<LetterSlot>,
    cur_units: Vec<WrittenUnit>,
    cur_slots: Vec<LetterSlot>,
    out_paths: Vec<Vec<LetterSlot>>,
}

/// Enumerate all valid per-letter variant decompositions for a single word.
///
/// 枚举单个单词（单条词干 + 可选 `Chachlag` 字尾）的全部合法切分路径。
fn enumerate_paths(
    shaper: &Shaper,
    stem_units: &[WrittenUnit],
    stem_letters: &[char],
    chachlag_slot: Option<LetterSlot>,
) -> Vec<Vec<LetterSlot>> {
    if let Some(chachlag) = chachlag_slot {
        if stem_letters.is_empty() {
            return vec![vec![chachlag]];
        }
    }

    let mut enumerator = PathEnumerator::new(shaper, stem_units, stem_letters, chachlag_slot);
    enumerator.step(0);
    enumerator.out_paths
}

impl<'a> PathEnumerator<'a> {
    fn new(
        shaper: &'a Shaper,
        stem_units: &'a [WrittenUnit],
        stem_letters: &'a [char],
        chachlag_slot: Option<LetterSlot>,
    ) -> Self {
        Self {
            shaper,
            stem_units,
            stem_letters,
            chachlag_slot,
            cur_units: Vec::with_capacity(stem_units.len() + 1),
            cur_slots: Vec::with_capacity(stem_letters.len()),
            out_paths: Vec::new(),
        }
    }

    /// Enumerate valid pinning variants for `stem_letters[letter_index]` at its fixed positional slot.
    ///
    /// 按 `stem_letters[letter_index]` 在单链中的固定位置枚举合法变体并线性向后回溯。
    fn step(&mut self, letter_index: usize) {
        let letter = self.stem_letters[letter_index];
        let is_last = letter_index + 1 == self.stem_letters.len();
        let position = letter_position(letter_index, self.stem_letters.len());

        for var in pinning_variants(self.shaper, letter, position) {
            let prev_len = self.cur_units.len();
            self.cur_units.extend_from_slice(&var.expanded_written);

            let matched = if is_last {
                matches_chain_units(self.shaper, &self.cur_units, self.stem_units)
            } else {
                matches_chain_prefix(&self.cur_units, self.stem_units)
            };

            if matched {
                self.cur_slots.push(LetterSlot {
                    letter,
                    position,
                    pin_fvs: var.fvs,
                    kept_fvs: None,
                });
                if is_last {
                    let mut path = self.cur_slots.clone();
                    if let Some(chachlag) = self.chachlag_slot {
                        path.push(chachlag);
                    }
                    self.out_paths.push(path);
                } else {
                    self.step(letter_index + 1);
                }
                self.cur_slots.pop();
            }
            self.cur_units.truncate(prev_len);
        }
    }
}

/// Render `slots` using the FVS returned by `fvs_of`, inserting `MVS` (`U+180E`) before the last
/// slot when `has_chachlag` is `true`.
///
/// 按 `fvs_of` 指定的 FVS 渲染出蒙古文 Unicode 单词；当 `has_chachlag` 为 `true` 时在末位字母前插入 `MVS`（`U+180E`）。
fn render_slots_with(
    slots: &[LetterSlot],
    has_chachlag: bool,
    fvs_of: impl Fn(&LetterSlot) -> Option<Fvs>,
) -> String {
    let mut out = String::with_capacity(slots.len() * 6 + 3);
    let mvs_idx = has_chachlag.then(|| slots.len() - 1);
    for (i, slot) in slots.iter().enumerate() {
        if mvs_idx == Some(i) {
            out.push(MVS);
        }
        out.push(slot.letter);
        if let Some(fvs) = fvs_of(slot) {
            out.push(fvs.as_char());
        }
    }
    out
}

/// Render `slots` using `kept_fvs` on each [`LetterSlot`].
///
/// 按每个 [`LetterSlot`] 上的 `kept_fvs` 渲染出蒙古文 Unicode 单词。
fn render_slots(slots: &[LetterSlot], has_chachlag: bool) -> String {
    render_slots_with(slots, has_chachlag, |s| s.kept_fvs)
}

/// Shape `candidate` via [`Shaper::shape_detailed`], verify its flattened units equal
/// `target_shape`, and return each letter token's canonical `written` units.
///
/// 通过 [`Shaper::shape_detailed`] 塑形 `candidate`，校验总展开序列等于 `target_shape`，
/// 并提取各字母 token 对应的规范 `written` 单元序列。
fn detailed_letter_written(
    shaper: &Shaper,
    candidate: &str,
    target_shape: &[WrittenUnit],
) -> Option<Vec<Vec<WrittenUnit>>> {
    let details = shaper.shape_detailed(candidate).ok()?;
    let mut flat_idx = 0usize;
    let mut per_letter = Vec::with_capacity(details.len());
    for tok in details {
        let end = flat_idx + tok.written.len();
        if target_shape.get(flat_idx..end) != Some(tok.written.as_slice()) {
            return None;
        }
        flat_idx = end;
        if tok.alias.is_some() {
            per_letter.push(tok.written);
        }
    }
    (flat_idx == target_shape.len()).then_some(per_letter)
}

/// Pin every slot in `slots` to `pin_fvs`, verify the full-context shape equals `target_shape` via
/// [`Shaper::shape_detailed`], and return `(full, expected_written)` for this path (covering all
/// upstream expansion rules including cross-letter E8 without duplicating them here).
///
/// 将 `slots` 全锁定至 `pin_fvs`，通过 [`Shaper::shape_detailed`] 校验整词字形等于 `target_shape`，
/// 并返回全锁定字符串与权威逐字母规范单元 `(full, expected_written)`（自动覆盖含跨字母 E8 在内的全部上游展开规则）。
fn resolve_path_expected(
    shaper: &Shaper,
    slots: &[LetterSlot],
    has_chachlag: bool,
    target_shape: &[WrittenUnit],
) -> Option<(String, Vec<Vec<WrittenUnit>>)> {
    let full = render_slots_with(slots, has_chachlag, |s| s.pin_fvs);
    let expected = detailed_letter_written(shaper, &full, target_shape)?;
    (expected.len() == slots.len()).then_some((full, expected))
}

/// Verify via [`Shaper::shape_detailed`] that every letter token of `candidate` produces its
/// assigned canonical `written` slice in `expected_written` (which already flattens to the target
/// shape, so stripping FVS can neither alter the word shape nor silently collapse into another path).
///
/// 通过 [`Shaper::shape_detailed`] 核对 `candidate` 每个字母产出的规范子字形与 `expected_written`
/// 完全一致（`expected_written` 已校验对应目标总字形，因此剥离 FVS 时既不会改变整词字形也不会串入其他切分路径）。
fn matches_path_shape(
    shaper: &Shaper,
    candidate: &str,
    expected_written: &[Vec<WrittenUnit>],
) -> bool {
    let Ok(details) = shaper.shape_detailed(candidate) else {
        return false;
    };
    let mut idx = 0usize;
    for tok in details {
        if tok.alias.is_none() {
            continue;
        }
        let Some(exp) = expected_written.get(idx) else {
            return false;
        };
        if tok.written != *exp {
            return false;
        }
        idx += 1;
    }
    idx == expected_written.len()
}

/// Convert finalized `slots` and per-letter canonical `written` units into a public [`Solution`].
///
/// 将确定了 `kept_fvs` 的 `slots` 与逐字母规范 `written` 封装为公开的 [`Solution`]。
fn build_solution(
    unicode: String,
    fvs_count: usize,
    slots: Vec<LetterSlot>,
    per_letter_written: Vec<Vec<WrittenUnit>>,
    used_greedy_fallback: bool,
) -> Solution {
    debug_assert_eq!(slots.len(), per_letter_written.len());
    let letters = slots
        .into_iter()
        .zip(per_letter_written)
        .map(|(slot, written)| ResolvedLetter {
            letter: slot.letter,
            position: slot.position,
            written,
            fvs: slot.kept_fvs,
        })
        .collect();
    Solution {
        unicode,
        fvs_count,
        letters,
        used_greedy_fallback,
    }
}

/// Maximum candidate evaluations allowed for exact minimum-cardinality FVS subset search
/// (`65_536 = 2^16`, ~200 ms worst-case in release builds).
///
/// Guarantees exhaustive exact search for every path with `<= 16` FVS-capable slots, and still
/// resolves longer words exactly when few FVS are needed (e.g. `k = 1..3`). Only paths that
/// exhaust this budget fall back to greedy right-to-left fixpoint stripping with
/// [`Solution::used_greedy_fallback`] set to `true`.
///
/// 精确最少 FVS 子集枚举允许的最大候选校验次数（`65_536 = 2^16`，release 下最坏约 200ms）：
/// 保证可加 FVS 槽位 `<= 16` 的路径 100% 穷举完；更长的词若实际只需少量 FVS（如 `k = 1..3`）同样可精确求得；
/// 仅在耗尽预算时才回退至贪心剥离，并将 [`Solution::used_greedy_fallback`] 置为 `true` 以便后续人工复核。
const EXACT_FVS_SEARCH_MAX_CHECKS: usize = 65_536;

/// Outcome of a bounded-budget exact subset scan at a given FVS count `k`.
///
/// 带预算限制的精确子集扫描结果。
enum ExactCollectOutcome {
    /// Finished scanning every `k`-element subset within the budget.
    Complete,
    /// Ran out of candidate-check budget before finishing level `k`.
    BudgetExhausted,
}

/// Helper that finds all minimal-FVS renderings for a single verified decomposition path.
///
/// 针对单条已校验过全锁定字形的切分路径求解全部最少 FVS 解法的辅助结构体。
struct FvsMinimizer<'a> {
    shaper: &'a Shaper,
    slots: Vec<LetterSlot>,
    has_chachlag: bool,
    full: String,
    expected_written: Vec<Vec<WrittenUnit>>,
    fvs_indices: Vec<usize>,
    remaining_budget: usize,
}

impl<'a> FvsMinimizer<'a> {
    fn new(
        shaper: &'a Shaper,
        slots: Vec<LetterSlot>,
        has_chachlag: bool,
        full: String,
        expected_written: Vec<Vec<WrittenUnit>>,
    ) -> Self {
        Self::with_budget(
            shaper,
            slots,
            has_chachlag,
            full,
            expected_written,
            EXACT_FVS_SEARCH_MAX_CHECKS,
        )
    }

    fn with_budget(
        shaper: &'a Shaper,
        mut slots: Vec<LetterSlot>,
        has_chachlag: bool,
        full: String,
        expected_written: Vec<Vec<WrittenUnit>>,
        exact_search_budget: usize,
    ) -> Self {
        debug_assert_eq!(slots.len(), expected_written.len());
        let mut fvs_indices = Vec::new();
        for (i, slot) in slots.iter_mut().enumerate() {
            slot.kept_fvs = None;
            if slot.pin_fvs.is_some() {
                fvs_indices.push(i);
            }
        }
        Self {
            shaper,
            slots,
            has_chachlag,
            full,
            expected_written,
            fvs_indices,
            remaining_budget: exact_search_budget,
        }
    }

    fn matches(&self, candidate: &str) -> bool {
        matches_path_shape(self.shaper, candidate, &self.expected_written)
    }

    fn set_all_fvs(&mut self, enabled: bool) {
        for &slot_idx in &self.fvs_indices {
            self.slots[slot_idx].kept_fvs = if enabled {
                self.slots[slot_idx].pin_fvs
            } else {
                None
            };
        }
    }

    fn finish_solution(
        self,
        unicode: String,
        fvs_count: usize,
        used_greedy_fallback: bool,
    ) -> Solution {
        build_solution(
            unicode,
            fvs_count,
            self.slots,
            self.expected_written,
            used_greedy_fallback,
        )
    }

    /// Recursively choose `remaining` slots from `fvs_indices[start..]` to enable `pin_fvs`,
    /// collecting every valid match at this FVS cardinality until all combinations finish or
    /// `remaining_budget` reaches 0.
    ///
    /// 从 `fvs_indices[start..]` 中枚举所有大小为 `remaining` 的组合并收集全部命中解，直到穷举完毕或预算耗尽。
    fn collect_with_k_fvs(
        &mut self,
        start: usize,
        remaining: usize,
        out: &mut Vec<(String, Vec<LetterSlot>)>,
    ) -> ExactCollectOutcome {
        if remaining == 0 {
            if self.remaining_budget == 0 {
                return ExactCollectOutcome::BudgetExhausted;
            }
            self.remaining_budget -= 1;
            let cand = render_slots(&self.slots, self.has_chachlag);
            if self.matches(&cand) {
                out.push((cand, self.slots.clone()));
            }
            return ExactCollectOutcome::Complete;
        }

        let max_start = self.fvs_indices.len() - remaining;
        for i in start..=max_start {
            let slot_idx = self.fvs_indices[i];
            self.slots[slot_idx].kept_fvs = self.slots[slot_idx].pin_fvs;
            let outcome = self.collect_with_k_fvs(i + 1, remaining - 1, out);
            self.slots[slot_idx].kept_fvs = None;
            if matches!(outcome, ExactCollectOutcome::BudgetExhausted) {
                return ExactCollectOutcome::BudgetExhausted;
            }
        }
        ExactCollectOutcome::Complete
    }

    /// Greedily strip redundant FVS right-to-left until no further removal keeps the path valid.
    ///
    /// 从右向左反复剥离冗余 FVS，直到再去掉任意一个都会改变字形或串路径为止。
    fn strip_redundant_fvs_greedy(&mut self) {
        loop {
            let mut changed = false;
            for &slot_idx in self.fvs_indices.iter().rev() {
                if let Some(prev_fvs) = self.slots[slot_idx].kept_fvs.take() {
                    let cand = render_slots(&self.slots, self.has_chachlag);
                    if self.matches(&cand) {
                        changed = true;
                    } else {
                        self.slots[slot_idx].kept_fvs = Some(prev_fvs);
                    }
                }
            }
            if !changed {
                break;
            }
        }
    }

    /// Count how many retained FVS in `slots` have no direct effect on their own letter:
    /// removing that single FVS leaves its own letter's `written` unchanged and only alters
    /// another letter via a cross-letter GB rule (e.g. `h + FVS3 + o` altering `o` instead of `h`).
    ///
    /// 统计 `slots` 中仅靠跨字母副作用生效的 FVS 数量：若去掉某个字母上的 FVS 后，
    /// 该字母自身的 `written` 完全不变（只改变了其它字母），则视为非直接（副作用）FVS。
    fn count_side_effect_fvs(&self, slots: &[LetterSlot]) -> usize {
        let mut scratch = slots.to_vec();
        let mut side_effects = 0usize;
        for (slot_idx, slot) in slots.iter().enumerate() {
            let Some(orig_fvs) = slot.kept_fvs else {
                continue;
            };
            scratch[slot_idx].kept_fvs = None;
            let without = render_slots(&scratch, self.has_chachlag);
            scratch[slot_idx].kept_fvs = Some(orig_fvs);

            let own_unchanged = self
                .shaper
                .shape_detailed(&without)
                .ok()
                .and_then(|details| {
                    details
                        .into_iter()
                        .filter(|tok| tok.alias.is_some())
                        .nth(slot_idx)
                })
                .is_some_and(|tok| tok.written == self.expected_written[slot_idx]);
            if own_unchanged {
                side_effects += 1;
            }
        }
        side_effects
    }

    fn solve(mut self) -> Vec<Solution> {
        if self.fvs_indices.is_empty() {
            let full = std::mem::take(&mut self.full);
            return vec![self.finish_solution(full, 0, false)];
        }

        // 1. Test 0 FVS for this path.
        // 1. 优先测试当前路径在不加任何 FVS 时是否直接命中。
        let bare = render_slots(&self.slots, self.has_chachlag);
        if self.matches(&bare) {
            return vec![self.finish_solution(bare, 0, false)];
        }

        let total = self.fvs_indices.len();

        // 2. Bounded-budget exact minimum-cardinality subset search (`k = 1, 2, ...`),
        //    collecting every valid minimal-FVS placement at the smallest matching `k`.
        //    When multiple placements tie at the same minimum `k`, discard side-effect-only
        //    placements (whose FVS does not change its own letter) in favor of direct ones.
        // 2. 在校验预算内按子集大小 `k = 1, 2, ...` 递增做精确最少 FVS 搜索；
        //    若同一最小 `k` 命中多解，优先保留直接改变本字母字形的放置位置，过滤仅靠跨字母副作用生效的 FVS。
        for k in 1..total {
            let mut found = Vec::new();
            let outcome = self.collect_with_k_fvs(0, k, &mut found);
            if !found.is_empty() {
                if found.len() > 1 {
                    let scored: Vec<_> = found
                        .into_iter()
                        .map(|entry| {
                            let se = self.count_side_effect_fvs(&entry.1);
                            (se, entry)
                        })
                        .collect();
                    let min_se = scored.iter().map(|(se, _)| *se).min().unwrap_or(0);
                    found = scored
                        .into_iter()
                        .filter_map(|(se, entry)| (se == min_se).then_some(entry))
                        .collect();
                }
                let mut solutions = Vec::with_capacity(found.len());
                let last_idx = found.len() - 1;
                for (i, (unicode, slots)) in found.into_iter().enumerate() {
                    let per_letter = if i == last_idx {
                        std::mem::take(&mut self.expected_written)
                    } else {
                        self.expected_written.clone()
                    };
                    solutions.push(build_solution(unicode, k, slots, per_letter, false));
                }
                return solutions;
            }
            if matches!(outcome, ExactCollectOutcome::BudgetExhausted) {
                // 3. Budget exhausted: fall back to greedy right-to-left fixpoint stripping
                //    and mark `used_greedy_fallback = true` for downstream manual review.
                // 3. 预算耗尽：回退到从右向左贪心不动点剥离，并标记 `used_greedy_fallback = true` 供后续人工复核。
                self.set_all_fvs(true);
                self.strip_redundant_fvs_greedy();
                let unicode = render_slots(&self.slots, self.has_chachlag);
                let fvs_count = self.slots.iter().filter(|s| s.kept_fvs.is_some()).count();
                return vec![self.finish_solution(unicode, fvs_count, true)];
            }
        }

        self.set_all_fvs(true);
        let full = std::mem::take(&mut self.full);
        vec![self.finish_solution(full, total, false)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fvs_minimizer_reports_greedy_fallback_when_budget_is_exhausted() {
        // Construct `ᠪᠠ᠋ᠨ᠋ᠠ᠋ᠯ` (3 FVS slots where all 3 FVS are needed: medial `A+A`, medial `A` on `ᠨ`, medial `A+A`).
        // 构造一个需要多个 FVS 的路径，验证预算耗尽时自动回退到贪心并标记 `used_greedy_fallback = true`。
        let shaper = default_shaper();
        let expected_unicode = "ᠪᠠ\u{180B}ᠨ\u{180B}ᠠ\u{180B}ᠯ";
        let target_shape = shaper.shape(expected_unicode).unwrap();
        let letters: Vec<char> = "ᠪᠠᠨᠠᠯ".chars().collect();
        let paths = enumerate_paths(shaper, &target_shape, &letters, None);
        let path = paths
            .into_iter()
            .find(|p| p.iter().filter(|s| s.pin_fvs.is_some()).count() >= 3)
            .expect("expected path with >= 3 FVS-capable slots");
        let (full, expected_written) =
            resolve_path_expected(shaper, &path, false, &target_shape).unwrap();

        let exact = FvsMinimizer::with_budget(
            shaper,
            path.clone(),
            false,
            full.clone(),
            expected_written.clone(),
            EXACT_FVS_SEARCH_MAX_CHECKS,
        )
        .solve();
        assert_eq!(exact.len(), 1);
        assert!(!exact[0].used_greedy_fallback);
        assert_eq!(shaper.shape(&exact[0].unicode).unwrap(), target_shape);

        let greedy =
            FvsMinimizer::with_budget(shaper, path, false, full, expected_written, 1).solve();
        assert_eq!(greedy.len(), 1);
        assert!(greedy[0].used_greedy_fallback);
        assert_eq!(shaper.shape(&greedy[0].unicode).unwrap(), target_shape);
        assert_eq!(greedy[0].fvs_count, exact[0].fvs_count);
    }
}
