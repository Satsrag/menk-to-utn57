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
    /// Target positioned written-unit sequence was rejected by [`mongol_norm::Shaper`].
    /// 目标位置书写单元序列未通过 [`mongol_norm::Shaper`] 校验。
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
    let target = parse_word_target(&target_shape).ok_or(ResolveError::ShapeMismatch)?;

    let (stem_letters, chachlag_slot) = if target.has_chachlag {
        let last = *letter_vec.last().expect("letter_vec is non-empty");
        let slot = resolve_chachlag_slot(shaper, last).ok_or(ResolveError::ShapeMismatch)?;
        let stem = &letter_vec[..letter_vec.len() - 1];
        if stem.is_empty() != target.stem_units.is_empty() {
            return Err(ResolveError::ShapeMismatch);
        }
        (stem, Some(slot))
    } else {
        (letter_vec.as_slice(), None)
    };

    // 1. Enumerate all valid per-letter variant decompositions.
    // 1. 枚举全部合法的逐字母变体切分路径。
    let raw_paths = enumerate_paths(shaper, target.stem_units, stem_letters, chachlag_slot);
    if raw_paths.is_empty() {
        return Err(ResolveError::ShapeMismatch);
    }

    // 2. Solve each valid decomposition for its exact minimal-FVS rendering while preserving per-letter written units.
    // 2. 对每条合法切分路径求解保持逐字母子字形不变的精确最少 FVS 编码。
    let is_unique_path = raw_paths.len() == 1;
    let mut solutions: Vec<Solution> = Vec::with_capacity(raw_paths.len());
    for path in raw_paths {
        if let Some(sol) = minimize_path_fvs(
            shaper,
            path,
            target.has_chachlag,
            &target_shape,
            is_unique_path,
        ) {
            if is_unique_path || !solutions.contains(&sol) {
                solutions.push(sol);
            }
        }
    }

    if solutions.is_empty() {
        return Err(ResolveError::ShapeMismatch);
    }

    // 3. Stable sort by `fvs_count` ascending so 0-FVS / fewest-FVS solutions come first.
    // 3. 按 `fvs_count` 升序稳定排序，保证 0-FVS 及最少 FVS 的解法排在最前。
    solutions.sort_by_key(|s| s.fvs_count);
    Ok(solutions)
}

/// Validate that every character in `letters` is a pure Traditional Mongolian letter (`U+1820..=U+1842`).
///
/// 校验 `letters` 中的每个字符均属于纯蒙古文基础字母（`U+1820..=U+1842`）；出现任何其他字符（含 `MVS` / `FVS`）即报错。
fn parse_mongolian_letters(letters: &str) -> Result<Vec<char>, ResolveError> {
    let mut out = Vec::with_capacity(letters.len() / 3);
    for (index, character) in letters.chars().enumerate() {
        if !is_mongolian_letter(character) {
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
                    (Position::Init, Some(fvs)) => (format!("{ch}{}\u{200D}", fvs.as_char()), 0),
                    (Position::Init, None) => (format!("{ch}\u{200D}"), 0),
                    (Position::Medi, Some(fvs)) => {
                        (format!("\u{200D}{ch}{}\u{200D}", fvs.as_char()), 1)
                    }
                    (Position::Medi, None) => (format!("\u{200D}{ch}\u{200D}"), 1),
                    (Position::Fina, Some(fvs)) => (format!("\u{200D}{ch}{}", fvs.as_char()), 1),
                    (Position::Fina, None) => (format!("\u{200D}{ch}"), 1),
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

/// Render `slots` using `kept_fvs` on each [`LetterSlot`], inserting `MVS` (`U+180E`) before the
/// last slot when `has_chachlag` is `true`.
///
/// 按每个 [`LetterSlot`] 上的 `kept_fvs` 渲染出蒙古文 Unicode 单词；当 `has_chachlag` 为 `true` 时在末位字母前插入 `MVS`（`U+180E`）。
fn render_slots(slots: &[LetterSlot], has_chachlag: bool) -> String {
    let mut out = String::with_capacity(slots.len() * 6 + 3);
    let mvs_idx = has_chachlag.then(|| slots.len() - 1);
    for (i, slot) in slots.iter().enumerate() {
        if mvs_idx == Some(i) {
            out.push('᠎'); // U+180E MONGOLIAN VOWEL SEPARATOR
        }
        out.push(slot.letter);
        if let Some(fvs) = slot.kept_fvs {
            out.push(fvs.as_char());
        }
    }
    out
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

/// Verify that `candidate` shapes to `target_shape` AND (when `expected_written` is `Some`, i.e.
/// multiple decompositions exist) every letter token produces its assigned canonical `written`
/// slice so stripping FVS on Path B cannot silently collapse into Path A.
///
/// 校验 `candidate` 整词塑形等于 `target_shape`；当存在多条切分路径时进一步核对每个字母产出的规范子字形与 `expected_written` 完全一致，防止剥离 FVS 时串入其他切分路径。
fn matches_path_shape(
    shaper: &Shaper,
    candidate: &str,
    target_shape: &[WrittenUnit],
    expected_written: Option<&[Vec<WrittenUnit>]>,
) -> bool {
    if shaper.shape(candidate).ok().as_deref() != Some(target_shape) {
        return false;
    }
    let Some(expected) = expected_written else {
        return true;
    };
    let Ok(details) = shaper.shape_detailed(candidate) else {
        return false;
    };
    let mut idx = 0usize;
    for tok in details {
        if tok.alias.is_none() {
            continue;
        }
        let Some(exp) = expected.get(idx) else {
            return false;
        };
        if tok.written != *exp {
            return false;
        }
        idx += 1;
    }
    idx == expected.len()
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
) -> Option<Solution> {
    if slots.len() != per_letter_written.len() {
        return None;
    }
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
    Some(Solution {
        unicode,
        fvs_count,
        letters,
        used_greedy_fallback,
    })
}

/// Maximum candidate evaluations allowed for exact minimum-cardinality FVS subset search
/// (`65_536 = 2^16`, ~100 ms worst-case in release builds).
///
/// Guarantees exhaustive exact search for every path with `<= 16` FVS-capable slots, and still
/// resolves longer words exactly when few FVS are needed (e.g. `k = 1..3`). Only paths that
/// exhaust this budget fall back to greedy right-to-left fixpoint stripping with
/// [`Solution::used_greedy_fallback`] set to `true`.
///
/// 精确最少 FVS 子集枚举允许的最大候选校验次数（`65_536 = 2^16`，release 下最坏约 100ms）：
/// 保证可加 FVS 槽位 `<= 16` 的路径 100% 穷举完；更长的词若实际只需少量 FVS（如 `k = 1..3`）同样可精确求得；
/// 仅在耗尽预算时才回退至贪心剥离，并将 [`Solution::used_greedy_fallback`] 置为 `true` 以便后续人工复核。
const EXACT_FVS_SEARCH_MAX_CHECKS: usize = 65_536;

/// Outcome of a bounded-budget exact subset search at a given FVS count `k`.
///
/// 带预算限制的精确子集搜索结果。
enum ExactSearchOutcome {
    /// Found a valid rendering using `k` FVS within the budget.
    Found(String),
    /// Exhausted all combinations at this `k` without finding a match.
    NotFound,
    /// Ran out of candidate-check budget before finishing this `k`.
    BudgetExhausted,
}

/// Helper that finds the minimal-FVS rendering for a single decomposition path.
///
/// 针对单条已确定变体分配的切分路径求解最少 FVS 的辅助结构体。
struct FvsMinimizer<'a> {
    shaper: &'a Shaper,
    slots: Vec<LetterSlot>,
    has_chachlag: bool,
    target_shape: &'a [WrittenUnit],
    expected_written: Option<Vec<Vec<WrittenUnit>>>,
    fvs_indices: Vec<usize>,
    is_unique_path: bool,
    remaining_budget: usize,
}

impl<'a> FvsMinimizer<'a> {
    fn new(
        shaper: &'a Shaper,
        slots: Vec<LetterSlot>,
        has_chachlag: bool,
        target_shape: &'a [WrittenUnit],
        is_unique_path: bool,
    ) -> Self {
        Self::with_budget(
            shaper,
            slots,
            has_chachlag,
            target_shape,
            is_unique_path,
            EXACT_FVS_SEARCH_MAX_CHECKS,
        )
    }

    fn with_budget(
        shaper: &'a Shaper,
        mut slots: Vec<LetterSlot>,
        has_chachlag: bool,
        target_shape: &'a [WrittenUnit],
        is_unique_path: bool,
        exact_search_budget: usize,
    ) -> Self {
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
            target_shape,
            expected_written: None,
            fvs_indices,
            is_unique_path,
            remaining_budget: exact_search_budget,
        }
    }

    fn matches(&self, candidate: &str) -> bool {
        matches_path_shape(
            self.shaper,
            candidate,
            self.target_shape,
            self.expected_written.as_deref(),
        )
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
    ) -> Option<Solution> {
        let per_letter = match self.expected_written {
            Some(written) => written,
            None => detailed_letter_written(self.shaper, &unicode, self.target_shape)?,
        };
        build_solution(
            unicode,
            fvs_count,
            self.slots,
            per_letter,
            used_greedy_fallback,
        )
    }

    /// Recursively choose `remaining` slots from `fvs_indices[start..]` to enable `pin_fvs`,
    /// stopping early if a match is found or `remaining_budget` reaches 0.
    ///
    /// 从 `fvs_indices[start..]` 中选出 `remaining` 个槽位保留 `pin_fvs`，命中或预算耗尽时立即返回。
    fn find_with_k_fvs(&mut self, start: usize, remaining: usize) -> ExactSearchOutcome {
        if remaining == 0 {
            if self.remaining_budget == 0 {
                return ExactSearchOutcome::BudgetExhausted;
            }
            self.remaining_budget -= 1;
            let cand = render_slots(&self.slots, self.has_chachlag);
            return if self.matches(&cand) {
                ExactSearchOutcome::Found(cand)
            } else {
                ExactSearchOutcome::NotFound
            };
        }

        let max_start = self.fvs_indices.len() - remaining;
        for i in start..=max_start {
            let slot_idx = self.fvs_indices[i];
            self.slots[slot_idx].kept_fvs = self.slots[slot_idx].pin_fvs;
            match self.find_with_k_fvs(i + 1, remaining - 1) {
                ExactSearchOutcome::NotFound => self.slots[slot_idx].kept_fvs = None,
                outcome => return outcome,
            }
        }
        ExactSearchOutcome::NotFound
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

    fn solve(mut self) -> Option<Solution> {
        // When multiple paths exist, pin all FVS first so `Shaper::shape_detailed` supplies
        // the authoritative per-letter canonical written units for this exact path (covering
        // all upstream expansion rules including cross-letter E8 without duplicating them here).
        // 存在多条切分路径时，先对全锁定形态调用一次 `Shaper::shape_detailed` 获取权威逐字母单元（自动覆盖含跨字母 E8 在内的全部上游展开规则）。
        let mut full_cache: Option<String> = None;
        if !self.is_unique_path {
            self.set_all_fvs(true);
            let full = render_slots(&self.slots, self.has_chachlag);
            let expected = detailed_letter_written(self.shaper, &full, self.target_shape)?;
            if expected.len() != self.slots.len() {
                return None;
            }
            self.expected_written = Some(expected);
            full_cache = Some(full);
            self.set_all_fvs(false);
        }

        // 1. Test 0 FVS for this path.
        // 1. 优先测试当前路径在不加任何 FVS 时是否直接命中。
        let bare = render_slots(&self.slots, self.has_chachlag);
        if self.matches(&bare) {
            return self.finish_solution(bare, 0, false);
        }

        if self.fvs_indices.is_empty() {
            return None;
        }

        // Verify all-pinned candidate works in full word context.
        // 校验全锁定 FVS 在整词上下文中有效。
        let full = match full_cache {
            Some(full) => full,
            None => {
                self.set_all_fvs(true);
                let full = render_slots(&self.slots, self.has_chachlag);
                if !self.matches(&full) {
                    return None;
                }
                full
            }
        };

        let total = self.fvs_indices.len();

        // 2. Bounded-budget exact minimum-cardinality subset search (`k = 1, 2, ...`).
        // 2. 在校验预算内按子集大小 `k = 1, 2, ...` 递增做精确最少 FVS 搜索。
        self.set_all_fvs(false);
        for k in 1..total {
            match self.find_with_k_fvs(0, k) {
                ExactSearchOutcome::Found(unicode) => {
                    return self.finish_solution(unicode, k, false);
                }
                ExactSearchOutcome::NotFound => continue,
                ExactSearchOutcome::BudgetExhausted => {
                    // 3. Budget exhausted: fall back to greedy right-to-left fixpoint stripping
                    //    and mark `used_greedy_fallback = true` for downstream manual review.
                    // 3. 预算耗尽：回退到从右向左贪心不动点剥离，并标记 `used_greedy_fallback = true` 供后续人工复核。
                    self.set_all_fvs(true);
                    self.strip_redundant_fvs_greedy();
                    let unicode = render_slots(&self.slots, self.has_chachlag);
                    let fvs_count = self.slots.iter().filter(|s| s.kept_fvs.is_some()).count();
                    return self.finish_solution(unicode, fvs_count, true);
                }
            }
        }

        self.set_all_fvs(true);
        self.finish_solution(full, total, false)
    }
}

/// Find the minimal-FVS [`Solution`] for a single decomposition path `slots`.
///
/// 对单条确定了 `(字母 -> 子字形)` 分配的路径 `slots` 求解严格最少的 FVS 组合并构造 [`Solution`]。
fn minimize_path_fvs(
    shaper: &Shaper,
    slots: Vec<LetterSlot>,
    has_chachlag: bool,
    target_shape: &[WrittenUnit],
    is_unique_path: bool,
) -> Option<Solution> {
    FvsMinimizer::new(shaper, slots, has_chachlag, target_shape, is_unique_path).solve()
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

        let exact = FvsMinimizer::with_budget(
            shaper,
            path.clone(),
            false,
            &target_shape,
            false,
            EXACT_FVS_SEARCH_MAX_CHECKS,
        )
        .solve()
        .unwrap();
        assert!(!exact.used_greedy_fallback);
        assert_eq!(shaper.shape(&exact.unicode).unwrap(), target_shape);

        let greedy = FvsMinimizer::with_budget(shaper, path, false, &target_shape, false, 1)
            .solve()
            .unwrap();
        assert!(greedy.used_greedy_fallback);
        assert_eq!(shaper.shape(&greedy.unicode).unwrap(), target_shape);
        assert_eq!(greedy.fvs_count, exact.fvs_count);
    }
}
