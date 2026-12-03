//! Integration tests for exhaustive UTN #57 shape + pure Unicode Mongolian letter (`U+1820..=U+1842`) multi-solution FVS resolution.
//!
//! UTN #57 字形 + 纯蒙古文 Unicode 基础字母串（`U+1820..=U+1842`）全解枚举与最少 FVS 求解的集成测试。

use menk_to_utn57::mongol_norm::{Locale, Shaper};
use menk_to_utn57::{
    get_standard_latin, get_standard_letters, get_standard_letters_with_k, is_mongolian_letter,
    latin_to_mongolian_letter, menk_char_latin, menk_char_letter, menk_word_and_latin_to_unicode,
    menk_word_and_latin_to_unicode_with_k, menk_word_to_utn57, minimize_unicode_fvs,
    utn57_letter_variants, written_units_and_letters_to_unicode, Fvs, KLetter, MenkShapeError,
    Position, PositionedWrittenUnit, ResolveError, ResolvedLetter, Solution, UnitPosition,
    WrittenUnit,
};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

fn unicodes(solutions: &[Solution]) -> Vec<&str> {
    solutions.iter().map(|s| s.unicode.as_str()).collect()
}

#[test]
fn utn57_variant_table_matches_mongol_norm_shaper() {
    // Verify all 35 letters (`U+1820..=U+1842`) and 216 raw variants match `mongol_norm::Shaper::trace` verbatim.
    // 校验全部 35 个蒙古文 Unicode 字母（`U+1820..=U+1842`）及 216 条原始变体与 `mongol_norm::Shaper::trace` 完全一致。
    let shaper = Shaper::new(Locale::Mng);
    let mut total_variants = 0usize;

    for cp in 0x1820u32..=0x1842 {
        let ch = char::from_u32(cp).unwrap();
        assert!(is_mongolian_letter(ch));
        for pos in Position::ALL {
            let variants = utn57_letter_variants(ch, pos);
            assert!(
                !variants.is_empty(),
                "missing variants for U+{cp:04X} at {pos:?}"
            );
            assert_eq!(
                variants.iter().filter(|v| v.default).count(),
                1,
                "U+{cp:04X} at {pos:?} must have exactly one default"
            );

            for var in variants {
                total_variants += 1;
                let sample_with_idx = if let Some(fvs) = var.fvs {
                    let fvs_ch = fvs.as_char();
                    Some(match pos {
                        Position::Isol => (format!("{ch}{fvs_ch}"), 0),
                        Position::Init => (format!("{ch}{fvs_ch}\u{200D}"), 0),
                        Position::Medi => (format!("\u{200D}{ch}{fvs_ch}\u{200D}"), 1),
                        Position::Fina => (format!("\u{200D}{ch}{fvs_ch}"), 1),
                    })
                } else if var.default {
                    Some(match pos {
                        Position::Isol => (format!("{ch}"), 0),
                        Position::Init => (format!("{ch}\u{200D}"), 0),
                        Position::Medi => (format!("\u{200D}{ch}\u{200D}"), 1),
                        Position::Fina => (format!("\u{200D}{ch}"), 1),
                    })
                } else {
                    None
                };

                if let Some((sample, tok_idx)) = sample_with_idx {
                    let trace = shaper.trace(&sample).unwrap();
                    assert_eq!(
                        trace.written_by_token[tok_idx], var.written,
                        "raw written mismatch for U+{cp:04X} {pos:?} {:?}",
                        var.fvs
                    );
                }
            }
        }
    }

    assert_eq!(total_variants, 216);
}

#[test]
fn standard_letters_helper_covers_all_menk_and_unicode_letters() {
    // Every Menk code point in `U+E264..=U+E34F` maps to a pure Mongolian letter (`U+1820..=U+1842`),
    // and all 35 Unicode Mongolian letters are covered across `KLetter::Ka` (`ᠺ`) + `KLetter::Kha` (`ᠻ`).
    // `U+E264..=U+E34F` 内的全部 236 个孟克字符均返回纯蒙古文基础字母（`U+1820..=U+1842`），且完整覆盖全部 35 个蒙古文字母。
    let mut covered_letters = BTreeSet::new();
    for cp in 0xE264u32..=0xE34F {
        let ch = char::from_u32(cp).unwrap();
        let ka = menk_char_letter(ch, KLetter::Ka).unwrap();
        let kha = menk_char_letter(ch, KLetter::Kha).unwrap();
        assert!(is_mongolian_letter(ka));
        assert!(is_mongolian_letter(kha));
        assert_eq!(
            get_standard_letters(&ch.to_string()).unwrap(),
            ka.to_string()
        );
        assert_eq!(
            get_standard_letters_with_k(&ch.to_string(), KLetter::Kha).unwrap(),
            kha.to_string()
        );
        covered_letters.insert(ka);
        covered_letters.insert(kha);
    }
    let expected: BTreeSet<char> = (0x1820u32..=0x1842)
        .map(|cp| char::from_u32(cp).unwrap())
        .collect();
    assert_eq!(covered_letters, expected);

    assert!(menk_char_letter('a', KLetter::Ka).is_none());
    assert!(get_standard_letters("abc").is_err());
}

#[test]
fn resolves_unique_zero_fvs_and_fvs_words() {
    // 1. Chachlag words `ᠪᠠᠢᠨᠠ` (`ᠪᠠᠢᠨ᠎ᠠ`), `ᠰᠠᠷᠠ` (`ᠰᠠᠷ᠎ᠠ`), and standalone `[Aa:isol]` (`᠎ᠠ`).
    // 1. 分写字尾词 `ᠪᠠᠢᠨᠠ`、`ᠰᠠᠷᠠ` 与独立字尾 `[Aa:isol]`。
    let baina_units = menk_word_to_utn57("\u{E2C1}\u{E26C}\u{E281}\u{E2B6}\u{E26A}").unwrap();
    let baina_sols = written_units_and_letters_to_unicode(&baina_units, "ᠪᠠᠢᠨᠠ").unwrap();
    assert_eq!(
        baina_sols,
        vec![Solution {
            unicode: "ᠪᠠᠢᠨ᠎ᠠ".to_string(),
            fvs_count: 0,
            letters: vec![
                ResolvedLetter {
                    letter: 'ᠪ',
                    position: Position::Init,
                    written: vec![WrittenUnit::B],
                    fvs: None,
                },
                ResolvedLetter {
                    letter: 'ᠠ',
                    position: Position::Medi,
                    written: vec![WrittenUnit::A],
                    fvs: None,
                },
                ResolvedLetter {
                    letter: 'ᠢ',
                    position: Position::Medi,
                    written: vec![WrittenUnit::I, WrittenUnit::I],
                    fvs: None,
                },
                ResolvedLetter {
                    letter: 'ᠨ',
                    position: Position::Fina,
                    written: vec![WrittenUnit::N],
                    fvs: None,
                },
                ResolvedLetter {
                    letter: 'ᠠ',
                    position: Position::Isol,
                    written: vec![WrittenUnit::Aa],
                    fvs: None,
                },
            ],
            used_greedy_fallback: false,
        }]
    );

    let sara_units = menk_word_to_utn57("\u{E2FD}\u{E26C}\u{E325}\u{E26A}").unwrap();
    assert_eq!(
        unicodes(&written_units_and_letters_to_unicode(&sara_units, "ᠰᠠᠷᠠ").unwrap()),
        vec!["ᠰᠠᠷ᠎ᠠ"]
    );

    let standalone_aa = [PositionedWrittenUnit::new(
        WrittenUnit::Aa,
        UnitPosition::Isol,
    )];
    assert_eq!(
        unicodes(&written_units_and_letters_to_unicode(&standalone_aa, "ᠠ").unwrap()),
        vec!["᠎ᠠ"]
    );

    // 2. Unique-decomposition FVS words (`ᠶᠢᠨ`, `ᠢᠶᠡᠨ`, `ᠢᠶᠡᠷ`, `ᠳᠦ`).
    // 2. 需加 FVS 且字形切分唯一的词（`ᠶᠢᠨ`、`ᠢᠶᠡᠨ`、`ᠢᠶᠡᠷ`、`ᠳᠦ`）。
    let yin_units = menk_word_to_utn57("\u{E281}\u{E2B5}").unwrap();
    assert_eq!(
        unicodes(&written_units_and_letters_to_unicode(&yin_units, "ᠶᠢᠨ").unwrap()),
        vec!["ᠶ᠋ᠢᠨ"]
    );
    let iyen_units = menk_word_to_utn57("\u{E281}\u{E276}\u{E2B5}").unwrap();
    assert_eq!(
        unicodes(&written_units_and_letters_to_unicode(&iyen_units, "ᠢᠶᠡᠨ").unwrap()),
        vec!["ᠢ᠋ᠶ᠋ᠡᠨ"]
    );
    let iyer_units = menk_word_to_utn57("\u{E281}\u{E276}\u{E325}").unwrap();
    assert_eq!(
        unicodes(&written_units_and_letters_to_unicode(&iyer_units, "ᠢᠶᠡᠷ").unwrap()),
        vec!["ᠢ᠋ᠶ᠋ᠡᠷ"]
    );

    assert_eq!(
        unicodes(
            &written_units_and_letters_to_unicode(
                &menk_word_to_utn57("\u{E310}\u{E268}").unwrap(),
                "ᠳᠠ"
            )
            .unwrap()
        ),
        vec!["ᠳᠠ"]
    );
    assert_eq!(
        unicodes(
            &written_units_and_letters_to_unicode(
                &menk_word_to_utn57("\u{E310}\u{E2A5}").unwrap(),
                "ᠳᠦ"
            )
            .unwrap()
        ),
        vec!["ᠳᠦ"]
    );
    assert_eq!(
        unicodes(
            &written_units_and_letters_to_unicode(
                &menk_word_to_utn57("\u{E310}\u{E2A3}").unwrap(),
                "ᠳᠦ"
            )
            .unwrap()
        ),
        vec!["ᠳ᠋ᠦ"]
    );
    assert_eq!(
        unicodes(
            &written_units_and_letters_to_unicode(
                &menk_word_to_utn57("\u{E310}\u{E2A7}").unwrap(),
                "ᠳᠦ"
            )
            .unwrap()
        ),
        vec!["ᠳ᠋ᠦ᠌"]
    );
}

#[test]
fn enumerates_all_matching_solutions_without_zero_fvs_pruning() {
    // 1. `[N, A, A, A, L]` with `"ᠨᠠᠠᠯ"` -> returns BOTH minimal-FVS decompositions with full per-letter details!
    // 1. 目标字形 `[N, A, A, A, L]` + `"ᠨᠠᠠᠯ"` -> 完整返回两条切分解法及各自的逐字母子字形与 FVS 明细！
    let naal_units = [
        PositionedWrittenUnit::new(WrittenUnit::N, UnitPosition::Init),
        PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::L, UnitPosition::Fina),
    ];

    let naal_solutions = written_units_and_letters_to_unicode(&naal_units, "ᠨᠠᠠᠯ").unwrap();
    assert_eq!(
        naal_solutions,
        vec![
            Solution {
                unicode: "ᠨᠠᠠ᠋ᠯ".to_string(),
                fvs_count: 1,
                letters: vec![
                    ResolvedLetter {
                        letter: 'ᠨ',
                        position: Position::Init,
                        written: vec![WrittenUnit::N],
                        fvs: None,
                    },
                    ResolvedLetter {
                        letter: 'ᠠ',
                        position: Position::Medi,
                        written: vec![WrittenUnit::A],
                        fvs: None,
                    },
                    ResolvedLetter {
                        letter: 'ᠠ',
                        position: Position::Medi,
                        written: vec![WrittenUnit::A, WrittenUnit::A],
                        fvs: Some(Fvs::Fvs1),
                    },
                    ResolvedLetter {
                        letter: 'ᠯ',
                        position: Position::Fina,
                        written: vec![WrittenUnit::L],
                        fvs: None,
                    },
                ],
                used_greedy_fallback: false,
            },
            Solution {
                unicode: "ᠨᠠ᠋ᠠᠯ".to_string(),
                fvs_count: 1,
                letters: vec![
                    ResolvedLetter {
                        letter: 'ᠨ',
                        position: Position::Init,
                        written: vec![WrittenUnit::N],
                        fvs: None,
                    },
                    ResolvedLetter {
                        letter: 'ᠠ',
                        position: Position::Medi,
                        written: vec![WrittenUnit::A, WrittenUnit::A],
                        fvs: Some(Fvs::Fvs1),
                    },
                    ResolvedLetter {
                        letter: 'ᠠ',
                        position: Position::Medi,
                        written: vec![WrittenUnit::A],
                        fvs: None,
                    },
                    ResolvedLetter {
                        letter: 'ᠯ',
                        position: Position::Fina,
                        written: vec![WrittenUnit::L],
                        fvs: None,
                    },
                ],
                used_greedy_fallback: false,
            },
        ]
    );

    // 2. Two independent ambiguous spans (`"ᠨᠠᠠᠯᠨᠠᠠᠯ"` on `[N, A, A, A, L, N, A, A, A, L]`) -> 2 * 2 = 4 solutions!
    // 2. 两段独立歧义区间（`"ᠨᠠᠠᠯᠨᠠᠠᠯ"`）返回全部 2 * 2 = 4 种解法！
    let double_units = [
        PositionedWrittenUnit::new(WrittenUnit::N, UnitPosition::Init),
        PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::L, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::N, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::L, UnitPosition::Fina),
    ];
    let double_sols = written_units_and_letters_to_unicode(&double_units, "ᠨᠠᠠᠯᠨᠠᠠᠯ").unwrap();
    assert_eq!(
        unicodes(&double_sols),
        vec![
            "ᠨᠠᠠ\u{180B}ᠯᠨᠠᠠ\u{180B}ᠯ",
            "ᠨᠠᠠ\u{180B}ᠯᠨᠠ\u{180B}ᠠᠯ",
            "ᠨᠠ\u{180B}ᠠᠯᠨᠠᠠ\u{180B}ᠯ",
            "ᠨᠠ\u{180B}ᠠᠯᠨᠠ\u{180B}ᠠᠯ",
        ]
    );

    // 3. No 0-FVS pruning: when both a 0-FVS decomposition and a >0-FVS decomposition exist, BOTH are returned
    //    sorted by `fvs_count` ascending!
    // 3. 不做 0-FVS 剪枝：当 0-FVS 切分与附加 FVS 的切分同时满足目标字形时，按 `fvs_count` 升序全部返回！
    let fruil_units = [
        PositionedWrittenUnit::new(WrittenUnit::F, UnitPosition::Init),
        PositionedWrittenUnit::new(WrittenUnit::R, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::O, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::I, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::I, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::L, UnitPosition::Fina),
    ];
    let fruil_sols = written_units_and_letters_to_unicode(&fruil_units, "ᠹᠷᠦᠢᠯ").unwrap();
    assert_eq!(fruil_sols.len(), 2);
    assert_eq!(fruil_sols[0].unicode, "ᠹᠷᠦᠢᠯ");
    assert_eq!(fruil_sols[0].fvs_count, 0);
    assert_eq!(
        fruil_sols[0].letters[2].written,
        &[WrittenUnit::O, WrittenUnit::I]
    );
    assert_eq!(fruil_sols[0].letters[3].written, &[WrittenUnit::I]);
    assert_eq!(fruil_sols[1].unicode, "ᠹᠷᠦ\u{180D}ᠢᠯ");
    assert_eq!(fruil_sols[1].fvs_count, 1);
    assert_eq!(fruil_sols[1].letters[2].written, &[WrittenUnit::O]);
    assert_eq!(fruil_sols[1].letters[2].fvs, Some(Fvs::Fvs3));
    assert_eq!(
        fruil_sols[1].letters[3].written,
        &[WrittenUnit::I, WrittenUnit::I]
    );
    assert_eq!(fruil_sols[1].letters[3].fvs, None);

    let fruid_units = menk_word_to_utn57("\u{E330}\u{E326}\u{E2AA}\u{E27E}\u{E312}").unwrap();
    let fruid_sols = written_units_and_letters_to_unicode(&fruid_units, "ᠹᠷᠦᠢᠳ").unwrap();
    assert_eq!(
        unicodes(&fruid_sols),
        vec!["ᠹᠷᠦᠢᠳ\u{180B}", "ᠹᠷᠦ\u{180D}ᠢᠳ\u{180B}"]
    );

    // 4. `[S, A, A, I, A]` + `"ᠰᠠᠢᠨ"` -> returns `"ᠰᠠᠢ᠋ᠨ"` (`fvs_count: 1`) and `"ᠰᠠ᠋ᠢ᠍ᠨ"` (`fvs_count: 2`).
    // 4. `[S, A, A, I, A]` + `"ᠰᠠᠢᠨ"` -> 按 FVS 数量升序返回 `"ᠰᠠᠢ᠋ᠨ"`（1 个 FVS）与 `"ᠰᠠ᠋ᠢ᠍ᠨ"`（2 个 FVS）。
    let sain_odd_units = [
        PositionedWrittenUnit::new(WrittenUnit::S, UnitPosition::Init),
        PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::I, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Fina),
    ];
    let sain_sols = written_units_and_letters_to_unicode(&sain_odd_units, "ᠰᠠᠢᠨ").unwrap();
    assert_eq!(
        unicodes(&sain_sols),
        vec!["ᠰᠠᠢ\u{180B}ᠨ", "ᠰᠠ\u{180B}ᠢ\u{180D}ᠨ"]
    );
    assert_eq!(sain_sols[0].fvs_count, 1);
    assert_eq!(sain_sols[1].fvs_count, 2);
}

#[test]
fn ka_and_kha_letters_both_align_directly_with_k_glyphs() {
    // Passing `'ᠺ'` (`U+183A`, Inner Mongolia) or `'ᠻ'` (`U+183B`, Mongolia) directly in `letters`
    // works seamlessly without extra solver options!
    // 在 `letters` 中直接传入内蒙古标准 `'ᠺ'`（`U+183A`）或蒙古国标准 `'ᠻ'`（`U+183B`）均可直接求解，无需额外配置项！
    let kino_menk = "\u{E333}\u{E27F}\u{E2B9}\u{E286}";
    let kino_units = menk_word_to_utn57(kino_menk).unwrap();

    assert_eq!(get_standard_letters(kino_menk).unwrap(), "ᠺᠢᠨᠣ");
    assert_eq!(
        get_standard_letters_with_k(kino_menk, KLetter::Kha).unwrap(),
        "ᠻᠢᠨᠣ"
    );

    assert_eq!(
        unicodes(&written_units_and_letters_to_unicode(&kino_units, "ᠺᠢᠨᠣ").unwrap()),
        vec!["ᠺᠢᠨᠣ\u{180B}"]
    );
    assert_eq!(
        unicodes(&written_units_and_letters_to_unicode(&kino_units, "ᠻᠢᠨᠣ").unwrap()),
        vec!["ᠻᠢᠨᠣ\u{180B}"]
    );
}

#[test]
fn distinct_unicode_letters_and_chachlag_mvs_rules_work() {
    let shaper = Shaper::new(Locale::Mng);

    // 1. `'ᠩ'` (`U+1829`) vs `'ᠨ'` + `'ᠭ'` (`U+1828` + `U+182D`) are distinct Unicode letters directly!
    // 1. `'ᠩ'`（`U+1829`）与 `'ᠨ'` + `'ᠭ'`（`U+1828` + `U+182D`）在 Unicode 字母串中天然无歧义区分！
    let monggol_units =
        menk_word_to_utn57("\u{E2F2}\u{E289}\u{E2BC}\u{E2EA}\u{E289}\u{E2F9}").unwrap();
    assert_eq!(
        unicodes(&written_units_and_letters_to_unicode(&monggol_units, "ᠮᠣᠩᠭᠣᠯ").unwrap()),
        vec!["ᠮᠣᠩᠭᠣᠯ"]
    );

    let zegungar_units =
        menk_word_to_utn57("\u{E319}\u{E276}\u{E2ED}\u{E2AC}\u{E2B8}\u{E2EA}\u{E26C}\u{E325}")
            .unwrap();
    assert_eq!(
        unicodes(&written_units_and_letters_to_unicode(&zegungar_units, "ᠵᠡᠭᠦᠨᠭᠠᠷ").unwrap()),
        vec!["ᠵᠡᠭᠦᠨᠭᠠᠷ"]
    );

    let fem_fina_units = [
        PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Init),
        PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::G, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Fina),
    ];
    let enge_ang =
        &written_units_and_letters_to_unicode(&fem_fina_units, "ᠡᠩᠡ").unwrap()[0].unicode;
    let enge_ng =
        &written_units_and_letters_to_unicode(&fem_fina_units, "ᠡᠨᠭᠡ").unwrap()[0].unicode;
    assert_eq!(enge_ang, "ᠡᠩᠡ");
    assert_eq!(enge_ng, "ᠡᠨᠭᠡ᠌");
    assert!(shaper.same_shape(enge_ang, enge_ng).unwrap());

    // 2. Foreign/Galig Unicode letters: `ᠧ` (`U+1827`), `ᠾ` (`U+183E`), `ᠿ` (`U+183F`), `ᡀ` (`U+1840`), `ᡁ` (`U+1841`), `ᡂ` (`U+1842`)
    // 2. 外来音与嘎礼克字母直接校验：`ᠧ`、`ᠾ`、`ᠿ`、`ᡀ`、`ᡁ`、`ᡂ`
    for (menk_word, expected_letters) in [
        ("\u{E2AD}", "ᠧ"),
        ("\u{E2AE}\u{E325}", "ᠧᠷ"),
        ("\u{E345}\u{E268}", "ᠾᠠ"),
        ("\u{E348}\u{E268}", "ᠿᠠ"),
        ("\u{E34B}\u{E268}", "ᡀᠠ"),
        ("\u{E34E}\u{E27F}\u{E2B5}", "ᡁᠢᠨ"),
        ("\u{E34F}\u{E27F}\u{E2B5}", "ᡂᠢᠨ"),
    ] {
        assert_eq!(get_standard_letters(menk_word).unwrap(), expected_letters);
        let units = menk_word_to_utn57(menk_word).unwrap();
        assert_eq!(
            unicodes(&written_units_and_letters_to_unicode(&units, expected_letters).unwrap()),
            vec![expected_letters]
        );
    }

    // 3. Non-Chachlag suffix MVS (`Mvs:control` + non-`Aa` like `U:isol`) is not a single word and is rejected.
    // 3. 格助词前的 MVS（`Mvs:control` + 非 `Aa` 如 `U:isol`）不属于单词内部 Chachlag，直接返回 `ShapeMismatch`。
    let eguden_mvs_units = [
        PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Init),
        PositionedWrittenUnit::new(WrittenUnit::G, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::O, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::D, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Fina),
        PositionedWrittenUnit::new(WrittenUnit::Mvs, UnitPosition::Control),
        PositionedWrittenUnit::new(WrittenUnit::U, UnitPosition::Isol),
    ];
    assert_eq!(
        written_units_and_letters_to_unicode(&eguden_mvs_units, "ᠡᠭᠦᠳᠡᠨᠦ"),
        Err(ResolveError::ShapeMismatch)
    );
}

#[test]
fn error_variants_report_invalid_inputs_cleanly() {
    let sa_units = menk_word_to_utn57("\u{E2FD}\u{E268}").unwrap();
    assert_eq!(
        written_units_and_letters_to_unicode(&[], "").unwrap(),
        vec![Solution {
            unicode: String::new(),
            fvs_count: 0,
            letters: Vec::new(),
            used_greedy_fallback: false,
        }]
    );
    // Latin, punctuation, MVS (`U+180E`), and FVS (`U+180B`) are rejected in `letters` (`U+1820..=U+1842` only).
    // 拉丁字符、标点、MVS（`U+180E`）与 FVS（`U+180B`）在纯字母输入中均返回 `InvalidLetter`。
    assert_eq!(
        written_units_and_letters_to_unicode(&sa_units, "sa"),
        Err(ResolveError::InvalidLetter {
            index: 0,
            character: 's'
        })
    );
    assert_eq!(
        written_units_and_letters_to_unicode(&sa_units, "ᠰ\u{180E}ᠠ"),
        Err(ResolveError::InvalidLetter {
            index: 1,
            character: '\u{180E}'
        })
    );
    assert_eq!(
        written_units_and_letters_to_unicode(&sa_units, "ᠰᠠ\u{180B}"),
        Err(ResolveError::InvalidLetter {
            index: 2,
            character: '\u{180B}'
        })
    );
    assert_eq!(
        written_units_and_letters_to_unicode(&sa_units, "ᠪᠠ"),
        Err(ResolveError::ShapeMismatch)
    );

    // Chachlag (`MVS + Aa`) only permits `'ᠠ'` (`U+1820`) or `'ᠡ'` (`U+1821`).
    // 词尾分写 `Chachlag`（`MVS + Aa`）仅允许 `'ᠠ'` 或 `'ᠡ'`。
    let baina_units = menk_word_to_utn57("\u{E2C1}\u{E26C}\u{E281}\u{E2B6}\u{E26A}").unwrap();
    assert_eq!(
        written_units_and_letters_to_unicode(&baina_units, "ᠪᠠᠢᠨᠣ"),
        Err(ResolveError::ShapeMismatch)
    );

    // Incomplete glyph fragments requiring ZWJ or non-word breaks requiring ZWNJ are rejected.
    // 含 ZWJ 的残缺片段或含 ZWNJ 的非单词断口直接返回 `ShapeMismatch`。
    assert_eq!(
        written_units_and_letters_to_unicode(
            &[PositionedWrittenUnit::new(
                WrittenUnit::A,
                UnitPosition::Init
            )],
            "ᠠ",
        ),
        Err(ResolveError::ShapeMismatch)
    );
    assert_eq!(
        written_units_and_letters_to_unicode(
            &[
                PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Isol),
                PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Isol),
            ],
            "ᠠᠠ",
        ),
        Err(ResolveError::ShapeMismatch)
    );
    assert!(matches!(
        written_units_and_letters_to_unicode(
            &[PositionedWrittenUnit::new(
                WrittenUnit::Aa,
                UnitPosition::Init
            )],
            "ᠠ",
        ),
        Err(ResolveError::TargetNormalization(_))
    ));
}

#[test]
fn optional_local_word_corpus_enumerates_and_verifies_all_solutions() {
    // When `word.txt` (gitignored, 65,148 entries) is present locally, verify that every solvable word
    // returns >= 1 valid `Solution`s sorted by `fvs_count`, and EVERY returned `Solution` matches both
    // `expected_norm` and its per-letter `ResolvedLetter` breakdown!
    // 本地存在 `word.txt`（65,148 条）时，验证所有可匹配词均返回非空且按 `fvs_count` 排序的 `Vec<Solution>`，
    // 且每一条 `Solution` 的整词字形与逐字母 `ResolvedLetter` 明细均与 `Shaper` 完全一致。
    let word_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("word.txt");
    if !word_path.exists() {
        return;
    }

    let word_txt = fs::read_to_string(word_path).expect("read word.txt");
    let shaper = Shaper::new(Locale::Mng);
    let mut solved_words = 0usize;
    let mut multi_solution_words = 0usize;
    let mut mismatch_count = 0usize;

    for (line_idx, line) in word_txt.lines().enumerate() {
        let word = line.trim();
        if word.is_empty() {
            continue;
        }
        let letters = get_standard_letters(word).unwrap();
        let units = menk_word_to_utn57(word).unwrap();
        let expected_units: Vec<PositionedWrittenUnit> = units
            .iter()
            .map(|u| {
                if u.unit == WrittenUnit::K {
                    PositionedWrittenUnit::new(WrittenUnit::K2, u.position)
                } else {
                    *u
                }
            })
            .collect();
        let expected_norm = shaper
            .normalize_positioned_written_units(&expected_units)
            .unwrap();

        match written_units_and_letters_to_unicode(&units, &letters) {
            Ok(solutions) => {
                assert!(!solutions.is_empty());
                solved_words += 1;
                if solutions.len() >= 2 {
                    multi_solution_words += 1;
                }

                let mut prev_fvs = 0usize;
                for sol in &solutions {
                    assert!(sol.fvs_count >= prev_fvs);
                    prev_fvs = sol.fvs_count;
                    assert!(!sol.used_greedy_fallback);
                    assert!(!sol.unicode.contains('\u{200C}') && !sol.unicode.contains('\u{200D}'));
                    assert!(
                        shaper.same_shape(&sol.unicode, &expected_norm).unwrap(),
                        "line {} shape mismatch: unicode={:?}, expected_norm={expected_norm:?}",
                        line_idx + 1,
                        sol.unicode
                    );

                    // Verify per-letter `ResolvedLetter` details match `Shaper::shape_detailed` directly,
                    // and verify `minimize_unicode_fvs(&sol.unicode)` reproduces `sol` with identical per-letter split.
                    let minimized = minimize_unicode_fvs(&sol.unicode).unwrap();
                    assert!(
                        minimized.contains(sol),
                        "line {} minimize_unicode_fvs missing sol={:?}: got={:?}",
                        line_idx + 1,
                        sol.unicode,
                        unicodes(&minimized)
                    );
                    for m in &minimized {
                        assert_eq!(m.fvs_count, sol.fvs_count);
                        assert_eq!(m.letters.len(), sol.letters.len());
                        for (ml, rl) in m.letters.iter().zip(sol.letters.iter()) {
                            assert_eq!(ml.letter, rl.letter);
                            assert_eq!(ml.position, rl.position);
                            assert_eq!(ml.written, rl.written);
                        }
                    }
                    let details = shaper.shape_detailed(&sol.unicode).unwrap();
                    let actual_letters: Vec<(Position, Vec<WrittenUnit>)> = details
                        .into_iter()
                        .filter(|tok| tok.alias.is_some())
                        .map(|tok| (tok.position, tok.written))
                        .collect();
                    assert_eq!(actual_letters.len(), sol.letters.len());
                    for (rl, (pos, exp_w)) in sol.letters.iter().zip(actual_letters.iter()) {
                        assert_eq!(rl.position, *pos);
                        assert_eq!(rl.written, exp_w.as_slice());
                    }
                }
            }
            Err(_) => {
                mismatch_count += 1;
            }
        }
    }

    assert!(
        solved_words >= 65_000 && multi_solution_words >= 16 && mismatch_count <= 135,
        "unexpected corpus stats: solved_words={solved_words}, multi_solution_words={multi_solution_words}, mismatch={mismatch_count}"
    );
}

#[test]
fn long_word_budget_exact_and_greedy_fallback_work() {
    let shaper = Shaper::new(Locale::Mng);

    // 1. Long word with > 16 FVS-capable slots (18 medial `ᠨ` + 1 medial `ᠠ` requiring `FVS1`),
    //    needing only `k = 1` FVS: finishes well within the 65,536-check exact budget (`used_greedy_fallback == false`).
    // 1. 超过 16 个可加 FVS 槽位但实际只需 1 个 FVS 的长词：在 65,536 次精确预算内完成，`used_greedy_fallback == false`。
    let mut exact_units = vec![PositionedWrittenUnit::new(
        WrittenUnit::B,
        UnitPosition::Init,
    )];
    let mut exact_letters = String::from("ᠪ");
    for i in 0..18 {
        exact_units.push(PositionedWrittenUnit::new(
            WrittenUnit::N,
            UnitPosition::Medi,
        ));
        exact_units.push(PositionedWrittenUnit::new(
            WrittenUnit::A,
            UnitPosition::Medi,
        ));
        if i == 17 {
            exact_units.push(PositionedWrittenUnit::new(
                WrittenUnit::A,
                UnitPosition::Medi,
            ));
        }
        exact_letters.push_str("ᠨᠠ");
    }
    exact_units.push(PositionedWrittenUnit::new(
        WrittenUnit::L,
        UnitPosition::Fina,
    ));
    exact_letters.push('ᠯ');

    let exact_sols = written_units_and_letters_to_unicode(&exact_units, &exact_letters).unwrap();
    assert_eq!(exact_sols.len(), 1);
    assert_eq!(exact_sols[0].fvs_count, 1);
    assert!(!exact_sols[0].used_greedy_fallback);
    assert_eq!(
        shaper.shape(&exact_sols[0].unicode).unwrap(),
        shaper.canonical_positioned_units(&exact_units).unwrap()
    );

    // 2. Extreme word with 17 FVS-capable slots (`ᠨ` before consonant `ᠰ`) where ALL 17 FVS are
    //    required: exhausts the 65,536-check exact budget and falls back to greedy stripping
    //    (`used_greedy_fallback == true`), while still returning the exact valid rendering.
    // 2. 17 个槽位全部必选 FVS 的极端长词：耗尽 65,536 次精确搜索预算后回退至贪心剥离，返回合法解并标记 `used_greedy_fallback == true`。
    let mut greedy_units = vec![PositionedWrittenUnit::new(
        WrittenUnit::B,
        UnitPosition::Init,
    )];
    let mut greedy_letters = String::from("ᠪ");
    for _ in 0..17 {
        greedy_units.push(PositionedWrittenUnit::new(
            WrittenUnit::N,
            UnitPosition::Medi,
        ));
        greedy_units.push(PositionedWrittenUnit::new(
            WrittenUnit::S,
            UnitPosition::Medi,
        ));
        greedy_letters.push_str("ᠨᠰ");
    }
    greedy_units.push(PositionedWrittenUnit::new(
        WrittenUnit::L,
        UnitPosition::Fina,
    ));
    greedy_letters.push('ᠯ');

    let greedy_sols = written_units_and_letters_to_unicode(&greedy_units, &greedy_letters).unwrap();
    assert_eq!(greedy_sols.len(), 1);
    assert_eq!(greedy_sols[0].fvs_count, 17);
    assert!(greedy_sols[0].used_greedy_fallback);
    assert_eq!(
        shaper.shape(&greedy_sols[0].unicode).unwrap(),
        shaper.canonical_positioned_units(&greedy_units).unwrap()
    );
}

#[test]
fn menk_word_and_latin_resolution_and_errors_work() {
    // 1. All 34 single-character Latin letters (+ uppercase & `ö`/`ü` aliases) map to all 35 Unicode Mongolian letters.
    // 1. 全部 34 个单字符拉丁字母（含大小写及 `ö`/`ü` 别名）覆盖全部 35 个蒙古文 Unicode 基础字母。
    let pairs = [
        ('a', 'A', 'ᠠ'),
        ('e', 'E', 'ᠡ'),
        ('i', 'I', 'ᠢ'),
        ('o', 'O', 'ᠣ'),
        ('u', 'U', 'ᠤ'),
        ('ɵ', 'Ɵ', 'ᠥ'),
        ('ö', 'Ö', 'ᠥ'),
        ('ʉ', 'Ʉ', 'ᠦ'),
        ('ü', 'Ü', 'ᠦ'),
        ('ë', 'Ë', 'ᠧ'),
        ('n', 'N', 'ᠨ'),
        ('ŋ', 'Ŋ', 'ᠩ'),
        ('b', 'B', 'ᠪ'),
        ('p', 'P', 'ᠫ'),
        ('h', 'H', 'ᠬ'),
        ('g', 'G', 'ᠭ'),
        ('m', 'M', 'ᠮ'),
        ('l', 'L', 'ᠯ'),
        ('s', 'S', 'ᠰ'),
        ('š', 'Š', 'ᠱ'),
        ('t', 'T', 'ᠲ'),
        ('d', 'D', 'ᠳ'),
        ('c', 'C', 'ᠴ'),
        ('z', 'Z', 'ᠵ'),
        ('y', 'Y', 'ᠶ'),
        ('r', 'R', 'ᠷ'),
        ('w', 'W', 'ᠸ'),
        ('f', 'F', 'ᠹ'),
        ('č', 'Č', 'ᠼ'),
        ('ž', 'Ž', 'ᠽ'),
        ('ħ', 'Ħ', 'ᠾ'),
        ('ř', 'Ř', 'ᠿ'),
        ('ł', 'Ł', 'ᡀ'),
        ('ẑ', 'Ẑ', 'ᡁ'),
        ('ĉ', 'Ĉ', 'ᡂ'),
    ];
    let mut covered = BTreeSet::new();
    for (lo, hi, expected) in pairs {
        assert_eq!(latin_to_mongolian_letter(lo, KLetter::Ka), Some(expected));
        assert_eq!(latin_to_mongolian_letter(hi, KLetter::Ka), Some(expected));
        covered.insert(expected);
    }
    assert_eq!(latin_to_mongolian_letter('k', KLetter::Ka), Some('ᠺ'));
    assert_eq!(latin_to_mongolian_letter('K', KLetter::Ka), Some('ᠺ'));
    assert_eq!(latin_to_mongolian_letter('k', KLetter::Kha), Some('ᠻ'));
    assert_eq!(latin_to_mongolian_letter('K', KLetter::Kha), Some('ᠻ'));
    covered.insert('ᠺ');
    covered.insert('ᠻ');
    assert_eq!(covered.len(), 35);
    assert_eq!(latin_to_mongolian_letter('-', KLetter::Ka), None);
    assert_eq!(latin_to_mongolian_letter('j', KLetter::Ka), None);

    // 2. `get_standard_latin` / `menk_char_latin` cover all 236 Menk code points (`U+E264..=U+E34F`)
    //    and round-trip cleanly into `latin_to_mongolian_letter` == `menk_char_letter`.
    // 2. `get_standard_latin` 与 `menk_char_latin` 完整覆盖全部 236 个蒙科立码位且与 `menk_char_letter` 一致。
    for cp in 0xE264u32..=0xE34F {
        let ch = char::from_u32(cp).unwrap();
        let lat = menk_char_latin(ch).unwrap();
        assert_eq!(
            get_standard_latin(&ch.to_string()).unwrap(),
            lat.to_string()
        );
        assert_eq!(
            latin_to_mongolian_letter(lat, KLetter::Ka),
            menk_char_letter(ch, KLetter::Ka)
        );
        assert_eq!(
            latin_to_mongolian_letter(lat, KLetter::Kha),
            menk_char_letter(ch, KLetter::Kha)
        );
    }
    assert_eq!(menk_char_latin('a'), None);
    assert_eq!(
        get_standard_latin("a"),
        Err(MenkShapeError {
            index: 0,
            character: 'a'
        })
    );

    // 3. End-to-end Menk word + optional Latin resolution: explicit `Some(...)`, default `None`,
    //    Chachlag, FVS, multi-solution, case/alias, and `KLetter`.
    // 3. 端到端蒙科立词串 + 可选拉丁求解：显式 `Some(...)`、默认 `None` 自动转写、分写字尾、FVS、多解、大小写/别名及 `'ᠺ'`/`'ᠻ'` 切换。
    let baina_menk = "\u{E2C1}\u{E26C}\u{E281}\u{E2B6}\u{E26A}";
    assert_eq!(get_standard_latin(baina_menk).unwrap(), "baina");
    let baina = menk_word_and_latin_to_unicode(baina_menk, Some("Baina")).unwrap();
    assert_eq!(unicodes(&baina), vec!["ᠪᠠᠢᠨ\u{180E}ᠠ"]);
    assert_eq!(baina[0].fvs_count, 0);
    assert!(!baina[0].used_greedy_fallback);
    assert_eq!(
        menk_word_and_latin_to_unicode(baina_menk, None).unwrap(),
        baina
    );

    let du_menk = "\u{E310}\u{E2A7}";
    assert_eq!(get_standard_latin(du_menk).unwrap(), "dʉ");
    let du = menk_word_and_latin_to_unicode(du_menk, Some("dʉ")).unwrap();
    assert_eq!(unicodes(&du), vec!["ᠳ\u{180B}ᠦ\u{180C}"]);
    assert_eq!(
        menk_word_and_latin_to_unicode(du_menk, Some("dü")).unwrap(),
        du
    );
    assert_eq!(menk_word_and_latin_to_unicode(du_menk, None).unwrap(), du);

    let zuil_menk = "\u{E318}\u{E2A9}\u{E27E}\u{E2F9}";
    assert_eq!(get_standard_latin(zuil_menk).unwrap(), "zʉil");
    let zuil = menk_word_and_latin_to_unicode(zuil_menk, None).unwrap();
    assert_eq!(unicodes(&zuil), vec!["ᠵᠦᠢᠯ", "ᠵᠦ\u{180D}ᠢᠯ"]);
    assert_eq!(zuil[0].fvs_count, 0);
    assert_eq!(zuil[1].fvs_count, 1);
    assert_eq!(
        menk_word_and_latin_to_unicode(zuil_menk, Some("zʉil")).unwrap(),
        zuil
    );

    let kino_menk = "\u{E333}\u{E27F}\u{E2B9}\u{E286}";
    assert_eq!(get_standard_latin(kino_menk).unwrap(), "kino");
    assert_eq!(
        unicodes(&menk_word_and_latin_to_unicode(kino_menk, None).unwrap()),
        vec!["ᠺᠢᠨᠣ\u{180B}"]
    );
    assert_eq!(
        unicodes(&menk_word_and_latin_to_unicode_with_k(kino_menk, None, KLetter::Kha).unwrap()),
        vec!["ᠻᠢᠨᠣ\u{180B}"]
    );
    assert_eq!(
        unicodes(
            &menk_word_and_latin_to_unicode_with_k(kino_menk, Some("kino"), KLetter::Kha).unwrap()
        ),
        vec!["ᠻᠢᠨᠣ\u{180B}"]
    );

    assert_eq!(
        menk_word_and_latin_to_unicode("", None).unwrap(),
        vec![Solution {
            unicode: String::new(),
            fvs_count: 0,
            letters: Vec::new(),
            used_greedy_fallback: false,
        }]
    );
    assert_eq!(
        menk_word_and_latin_to_unicode("", Some("")).unwrap(),
        menk_word_and_latin_to_unicode("", None).unwrap()
    );

    // 4. Error reporting for invalid Menk char, invalid Latin char, and shape mismatch.
    // 4. 错误变体校验：非法蒙科立字符、非法拉丁字符、字形不匹配。
    assert_eq!(
        menk_word_and_latin_to_unicode("abc", None),
        Err(ResolveError::InvalidMenkChar(MenkShapeError {
            index: 0,
            character: 'a'
        }))
    );
    assert_eq!(
        menk_word_and_latin_to_unicode("abc", Some("abc")),
        Err(ResolveError::InvalidMenkChar(MenkShapeError {
            index: 0,
            character: 'a'
        }))
    );
    assert_eq!(
        menk_word_and_latin_to_unicode("\u{E2FD}\u{E268}", Some("s-a")),
        Err(ResolveError::InvalidLatin {
            index: 1,
            character: '-'
        })
    );
    assert_eq!(
        menk_word_and_latin_to_unicode("\u{E2FD}\u{E268}", Some("ba")),
        Err(ResolveError::ShapeMismatch)
    );
}

#[test]
fn mongol_norm_v05_expansion_rules_align_with_shape_detailed() {
    // Verify pure-expansion rules E6–E9 in `mongol-norm 0.5.0` resolve cleanly and every
    // `ResolvedLetter.written` matches `Shaper::shape_detailed` directly without manual expansion.
    // 校验 `mongol-norm 0.5.0` 的纯展开规则（E6–E9）在求解与多路径校验下均与 `Shaper::shape_detailed` 完全一致。
    let shaper = Shaper::new(Locale::Mng);
    let assert_matches_detailed = |sols: &[Solution]| {
        assert!(!sols.is_empty());
        for sol in sols {
            let actual: Vec<(Position, Vec<WrittenUnit>)> = shaper
                .shape_detailed(&sol.unicode)
                .unwrap()
                .into_iter()
                .filter(|tok| tok.alias.is_some())
                .map(|tok| (tok.position, tok.written))
                .collect();
            assert_eq!(actual.len(), sol.letters.len(), "unicode={:?}", sol.unicode);
            for (rl, (pos, w)) in sol.letters.iter().zip(actual.iter()) {
                assert_eq!(rl.position, *pos, "unicode={:?}", sol.unicode);
                assert_eq!(rl.written, w.as_slice(), "unicode={:?}", sol.unicode);
            }
        }
    };

    // E6: `G:fina -> I + Aa` (both `ᠭ:fina` and `ᠩ:fina` / `ᠩ:isol`)
    let lg_units = [
        PositionedWrittenUnit::new(WrittenUnit::L, UnitPosition::Init),
        PositionedWrittenUnit::new(WrittenUnit::I, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::Aa, UnitPosition::Fina),
    ];
    let lg = written_units_and_letters_to_unicode(&lg_units, "ᠯᠭ").unwrap();
    assert_eq!(unicodes(&lg), vec!["ᠯᠭ"]);
    assert_eq!(lg[0].letters[1].written, &[WrittenUnit::I, WrittenUnit::Aa]);
    assert_matches_detailed(&lg);

    let lie = written_units_and_letters_to_unicode(&lg_units, "ᠯᠢᠡ").unwrap();
    assert_eq!(unicodes(&lie), vec!["ᠯᠢᠡ\u{180B}"]);
    assert_eq!(lie[0].letters[1].written, &[WrittenUnit::I]);
    assert_eq!(lie[0].letters[2].written, &[WrittenUnit::Aa]);
    assert_matches_detailed(&lie);

    let ng_isol_units = [
        PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Init),
        PositionedWrittenUnit::new(WrittenUnit::I, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::Aa, UnitPosition::Fina),
    ];
    let ng_isol = written_units_and_letters_to_unicode(&ng_isol_units, "ᠩ").unwrap();
    assert_eq!(unicodes(&ng_isol), vec!["ᠩ"]);
    assert_eq!(
        ng_isol[0].letters[0].written,
        &[WrittenUnit::A, WrittenUnit::I, WrittenUnit::Aa]
    );
    assert_matches_detailed(&ng_isol);

    let ang_units = [
        PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Init),
        PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::I, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::Aa, UnitPosition::Fina),
    ];
    let ang = written_units_and_letters_to_unicode(&ang_units, "ᠠᠩ").unwrap();
    assert_eq!(unicodes(&ang), vec!["ᠠᠩ"]);
    assert_eq!(
        ang[0].letters[1].written,
        &[WrittenUnit::A, WrittenUnit::I, WrittenUnit::Aa]
    );
    assert_matches_detailed(&ang);

    // E7: `B2 -> O + Aa` (`ᠠ᠋ᠪ᠋` vs `ᠣᠠ᠋`)
    let ab_units = menk_word_to_utn57("\u{E28C}\u{E269}").unwrap();
    let ab = written_units_and_letters_to_unicode(&ab_units, "ᠠᠪ").unwrap();
    assert_eq!(unicodes(&ab), vec!["ᠠ\u{180B}ᠪ\u{180B}"]);
    assert_eq!(ab[0].letters[1].written, &[WrittenUnit::O, WrittenUnit::Aa]);
    assert_matches_detailed(&ab);

    let oa = written_units_and_letters_to_unicode(&ab_units, "ᠣᠠ").unwrap();
    assert_eq!(unicodes(&oa), vec!["ᠣᠠ\u{180B}"]);
    assert_eq!(oa[0].letters[1].written, &[WrittenUnit::Aa]);
    assert_matches_detailed(&oa);

    // E8: `<bowed> + Aa:fina -> <bowed> + A + Aa` across all 7 bowed units + `ᠩ`, plus multi-path and Chachlag
    let bowed_cases: &[(&[PositionedWrittenUnit], &str, &str)] = &[
        (
            &[
                PositionedWrittenUnit::new(WrittenUnit::B, UnitPosition::Init),
                PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Medi),
                PositionedWrittenUnit::new(WrittenUnit::Aa, UnitPosition::Fina),
            ],
            "ᠪᠠ",
            "ᠪᠠ",
        ),
        (
            &[
                PositionedWrittenUnit::new(WrittenUnit::P, UnitPosition::Init),
                PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Medi),
                PositionedWrittenUnit::new(WrittenUnit::Aa, UnitPosition::Fina),
            ],
            "ᠫᠠ",
            "ᠫᠠ",
        ),
        (
            &[
                PositionedWrittenUnit::new(WrittenUnit::F, UnitPosition::Init),
                PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Medi),
                PositionedWrittenUnit::new(WrittenUnit::Aa, UnitPosition::Fina),
            ],
            "ᠹᠠ",
            "ᠹᠠ",
        ),
        (
            &[
                PositionedWrittenUnit::new(WrittenUnit::G, UnitPosition::Init),
                PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Medi),
                PositionedWrittenUnit::new(WrittenUnit::Aa, UnitPosition::Fina),
            ],
            "ᠭᠡ",
            "ᠭᠡ",
        ),
        (
            &[
                PositionedWrittenUnit::new(WrittenUnit::Gx, UnitPosition::Init),
                PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Medi),
                PositionedWrittenUnit::new(WrittenUnit::Aa, UnitPosition::Fina),
            ],
            "ᠬᠠ",
            "ᠬ\u{180F}ᠠ\u{180B}",
        ),
        (
            &[
                PositionedWrittenUnit::new(WrittenUnit::K2, UnitPosition::Init),
                PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Medi),
                PositionedWrittenUnit::new(WrittenUnit::Aa, UnitPosition::Fina),
            ],
            "ᠺᠠ",
            "ᠺᠠ",
        ),
        (
            &[
                PositionedWrittenUnit::new(WrittenUnit::K, UnitPosition::Init),
                PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Medi),
                PositionedWrittenUnit::new(WrittenUnit::Aa, UnitPosition::Fina),
            ],
            "ᠻᠠ",
            "ᠻᠠ",
        ),
        (
            &[
                PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Init),
                PositionedWrittenUnit::new(WrittenUnit::G, UnitPosition::Medi),
                PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Medi),
                PositionedWrittenUnit::new(WrittenUnit::Aa, UnitPosition::Fina),
            ],
            "ᠩᠠ",
            "ᠩᠠ\u{180B}",
        ),
    ];
    for &(units, letters, expected) in bowed_cases {
        let sols = written_units_and_letters_to_unicode(units, letters).unwrap();
        assert_eq!(unicodes(&sols), vec![expected], "letters={letters:?}");
        assert_eq!(
            sols[0].letters.last().unwrap().written,
            &[WrittenUnit::A, WrittenUnit::Aa]
        );
        assert_matches_detailed(&sols);
    }

    // 3-letter `ᠪᠠᠠ` (`B + A + Aa` without E8) vs 2-letter `ᠪᠠ` (`B + [A, Aa]` with E8)
    let ba_units = menk_word_to_utn57("\u{E2C1}\u{E26B}").unwrap();
    let baa = written_units_and_letters_to_unicode(&ba_units, "ᠪᠠᠠ").unwrap();
    assert_eq!(unicodes(&baa), vec!["ᠪᠠᠠ\u{180B}"]);
    assert_eq!(baa[0].letters[1].written, &[WrittenUnit::A]);
    assert_eq!(baa[0].letters[2].written, &[WrittenUnit::Aa]);
    assert_matches_detailed(&baa);

    // Multi-path word ending with E8 (`!is_unique_path` exercises `shape_detailed` check on E8 tail)
    let aaba_units = [
        PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Init),
        PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::B, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::Aa, UnitPosition::Fina),
    ];
    let aaba = written_units_and_letters_to_unicode(&aaba_units, "ᠠᠠᠪᠠ").unwrap();
    assert_eq!(unicodes(&aaba), vec!["ᠠᠠᠪᠠ", "ᠠ\u{180B}ᠠ\u{180B}ᠪᠠ"]);
    for sol in &aaba {
        assert_eq!(sol.letters[3].written, &[WrittenUnit::A, WrittenUnit::Aa]);
    }
    assert_matches_detailed(&aaba);

    // Chachlag stem ending with E8 (`ᠪᠠ᠎ᠠ`)
    let ba_chachlag_units = [
        PositionedWrittenUnit::new(WrittenUnit::B, UnitPosition::Init),
        PositionedWrittenUnit::new(WrittenUnit::A, UnitPosition::Medi),
        PositionedWrittenUnit::new(WrittenUnit::Aa, UnitPosition::Fina),
        PositionedWrittenUnit::new(WrittenUnit::Aa, UnitPosition::Isol),
    ];
    let ba_chachlag = written_units_and_letters_to_unicode(&ba_chachlag_units, "ᠪᠠᠠ").unwrap();
    assert_eq!(unicodes(&ba_chachlag), vec!["ᠪᠠ\u{180E}ᠠ"]);
    assert_eq!(
        ba_chachlag[0].letters[1].written,
        &[WrittenUnit::A, WrittenUnit::Aa]
    );
    assert_eq!(ba_chachlag[0].letters[2].written, &[WrittenUnit::Aa]);
    assert_matches_detailed(&ba_chachlag);

    // E9: `A:isol -> A + Aa` (`ᠡ`, `ᠠ᠋`, `ᠨ᠋` vs 2-letter `ᠡᠠ᠋`)
    let a_isol_units = [PositionedWrittenUnit::new(
        WrittenUnit::A,
        UnitPosition::Isol,
    )];
    let e_isol = written_units_and_letters_to_unicode(&a_isol_units, "ᠡ").unwrap();
    assert_eq!(unicodes(&e_isol), vec!["ᠡ"]);
    assert_eq!(
        e_isol[0].letters[0].written,
        &[WrittenUnit::A, WrittenUnit::Aa]
    );
    assert_matches_detailed(&e_isol);

    let a_isol = written_units_and_letters_to_unicode(&a_isol_units, "ᠠ").unwrap();
    assert_eq!(unicodes(&a_isol), vec!["ᠠ\u{180B}"]);
    assert_eq!(
        a_isol[0].letters[0].written,
        &[WrittenUnit::A, WrittenUnit::Aa]
    );
    assert_matches_detailed(&a_isol);

    let n_isol = written_units_and_letters_to_unicode(&a_isol_units, "ᠨ").unwrap();
    assert_eq!(unicodes(&n_isol), vec!["ᠨ\u{180B}"]);
    assert_eq!(
        n_isol[0].letters[0].written,
        &[WrittenUnit::A, WrittenUnit::Aa]
    );
    assert_matches_detailed(&n_isol);

    let ea = written_units_and_letters_to_unicode(&a_isol_units, "ᠡᠠ").unwrap();
    assert_eq!(unicodes(&ea), vec!["ᠡᠠ\u{180B}"]);
    assert_eq!(ea[0].letters[0].written, &[WrittenUnit::A]);
    assert_eq!(ea[0].letters[1].written, &[WrittenUnit::Aa]);
    assert_matches_detailed(&ea);
}

#[test]
fn minimize_unicode_fvs_preserves_letter_order_and_shape_split() {
    use WrittenUnit::*;

    let shaper = Shaper::new(Locale::Mng);

    // 1. Empty input.
    // 1. 空输入。
    assert_eq!(
        minimize_unicode_fvs("").unwrap(),
        vec![Solution {
            unicode: String::new(),
            fvs_count: 0,
            letters: Vec::new(),
            used_greedy_fallback: false,
        }]
    );

    // 2. Redundant FVS stripping while keeping exact base-letter order and per-letter shapes.
    // 2. 在保持字母顺序和逐字母字形不变的前提下剥离冗余 FVS。
    let baina = minimize_unicode_fvs("ᠪᠠᠢ\u{180C}ᠨ\u{180B}\u{180E}ᠠ\u{180C}").unwrap();
    assert_eq!(unicodes(&baina), vec!["ᠪᠠᠢᠨ\u{180E}ᠠ"]);
    assert_eq!(baina[0].fvs_count, 0);
    assert_eq!(baina[0].letters[2].written, [I, I]);
    assert_eq!(baina[0].letters[3].written, [N]);
    assert_eq!(baina[0].letters[4].written, [Aa]);

    let zuil_0 = minimize_unicode_fvs("ᠵᠦ\u{180B}ᠢ\u{180D}ᠯ").unwrap();
    assert_eq!(unicodes(&zuil_0), vec!["ᠵᠦᠢᠯ"]);
    assert_eq!(zuil_0[0].fvs_count, 0);
    assert_eq!(zuil_0[0].letters[1].written, [O, I]);
    assert_eq!(zuil_0[0].letters[2].written, [I]);

    let fruid = minimize_unicode_fvs("ᠹᠷᠦ\u{180B}ᠢ\u{180D}ᠳ\u{180B}").unwrap();
    assert_eq!(unicodes(&fruid), vec!["ᠹᠷᠦᠢᠳ\u{180B}"]);
    assert_eq!(fruid[0].fvs_count, 1);

    // 3. Fixed per-letter shape split is strictly preserved (never switches to another letter-boundary split).
    // 3. 严格保持输入词的逐字母字形切分，不会切换成另一条切分路径。
    let zuil_1 = minimize_unicode_fvs("ᠵᠦ\u{180D}ᠢᠯ").unwrap();
    assert_eq!(unicodes(&zuil_1), vec!["ᠵᠦ\u{180D}ᠢᠯ"]);
    assert_eq!(zuil_1[0].fvs_count, 1);
    assert_eq!(zuil_1[0].letters[1].written, [O]);
    assert_eq!(zuil_1[0].letters[2].written, [I, I]);
    assert_eq!(
        minimize_unicode_fvs("ᠵᠦ\u{180D}ᠢ\u{180C}ᠯ").unwrap(),
        zuil_1
    );

    let naal_a = minimize_unicode_fvs("ᠨᠠ\u{180B}ᠠᠯ").unwrap();
    assert_eq!(unicodes(&naal_a), vec!["ᠨᠠ\u{180B}ᠠᠯ"]);
    assert_eq!(naal_a[0].letters[1].written, [A, A]);
    assert_eq!(naal_a[0].letters[2].written, [A]);

    let naal_b = minimize_unicode_fvs("ᠨᠠᠠ\u{180B}ᠯ").unwrap();
    assert_eq!(unicodes(&naal_b), vec!["ᠨᠠᠠ\u{180B}ᠯ"]);
    assert_eq!(naal_b[0].letters[1].written, [A]);
    assert_eq!(naal_b[0].letters[2].written, [A, A]);

    let sain = minimize_unicode_fvs("ᠰᠠ\u{180B}ᠢ\u{180D}ᠨ").unwrap();
    assert_eq!(unicodes(&sain), vec!["ᠰᠠ\u{180B}ᠢ\u{180D}ᠨ"]);
    assert_eq!(sain[0].fvs_count, 2);

    // 4. Multi-solution minimal-FVS ties on a single fixed per-letter path (GB.A, chachlag.GB, d.marked.GB, particles):
    //    all valid minimal-FVS placements are returned, ordered so direct FVS placements (changing
    //    their own letter) come first (`#1`) before cross-letter side-effect placements (`#2`).
    //    Unavoidable single-solution cases (`j`, `w` before Chachlag) are also preserved.
    // 4. 单条固定切分路径上的等价最少 FVS 多解（`GB.A`、`chachlag.GB`、`d.marked.GB` 与助词 `ᠤᠤ`/`ᠦᠦ`/`ᠪᠦᠦ`）：
    //    保留全部合法最少 FVS 解，并把直接改变本字母字形的写法排在 `#1`、仅靠跨字母副作用生效的写法排在 `#2`。
    let ho_both = minimize_unicode_fvs("ᠬ\u{180D}ᠣ\u{180C}").unwrap();
    assert_eq!(unicodes(&ho_both), vec!["ᠬᠣ\u{180C}", "ᠬ\u{180D}ᠣ"]);
    assert_eq!(minimize_unicode_fvs("ᠬ\u{180D}ᠣ").unwrap(), ho_both);
    assert_eq!(minimize_unicode_fvs("ᠬᠣ\u{180C}").unwrap(), ho_both);
    assert_eq!(
        unicodes(
            &written_units_and_letters_to_unicode(
                &[
                    PositionedWrittenUnit::new(H, UnitPosition::Init),
                    PositionedWrittenUnit::new(U, UnitPosition::Fina),
                ],
                "ᠬᠣ",
            )
            .unwrap()
        ),
        vec!["ᠬᠣ\u{180C}", "ᠬ\u{180D}ᠣ"]
    );
    for sol in &ho_both {
        assert_eq!(sol.fvs_count, 1);
        assert_eq!(sol.letters[0].letter, 'ᠬ');
        assert_eq!(sol.letters[0].written, [H]);
        assert_eq!(sol.letters[1].letter, 'ᠣ');
        assert_eq!(sol.letters[1].written, [U]);
    }

    // `GB.B` exception: initial `ᠬ` + `FVS2` before final `ᠥ` stays `Marked` (`[G], [Ue]`), so `FVS2` is stripped to bare `"ᠬᠥ"`.
    assert_eq!(
        unicodes(&minimize_unicode_fvs("ᠬ\u{180C}ᠥ").unwrap()),
        vec!["ᠬᠥ"]
    );
    assert_eq!(
        unicodes(&minimize_unicode_fvs("ᠬ\u{180C}ᠥ\u{180D}").unwrap()),
        vec!["ᠬᠥ\u{180D}"]
    );

    let ana_both = minimize_unicode_fvs("ᠠᠨ\u{180C}\u{180E}ᠠ\u{180C}").unwrap();
    assert_eq!(
        unicodes(&ana_both),
        vec!["ᠠᠨ\u{180C}\u{180E}ᠠ", "ᠠᠨ\u{180E}ᠠ\u{180C}"]
    );
    assert_eq!(
        minimize_unicode_fvs("ᠠᠨ\u{180C}\u{180E}ᠠ").unwrap(),
        ana_both
    );
    assert_eq!(
        minimize_unicode_fvs("ᠠᠨ\u{180E}ᠠ\u{180C}").unwrap(),
        ana_both
    );
    for sol in &ana_both {
        assert_eq!(sol.fvs_count, 1);
        assert_eq!(sol.letters[0].written, [A, A]);
        assert_eq!(sol.letters[1].written, [A]);
        assert_eq!(sol.letters[2].written, [Aa]);
    }

    let da_both = minimize_unicode_fvs("ᠳ\u{180C}ᠠ\u{180C}").unwrap();
    assert_eq!(unicodes(&da_both), vec!["ᠳ\u{180C}ᠠ", "ᠳᠠ\u{180C}"]);
    assert_eq!(minimize_unicode_fvs("ᠳ\u{180C}ᠠ").unwrap(), da_both);
    assert_eq!(minimize_unicode_fvs("ᠳᠠ\u{180C}").unwrap(), da_both);
    for sol in &da_both {
        assert_eq!(sol.fvs_count, 1);
        assert_eq!(sol.letters[0].written, [T]);
        assert_eq!(sol.letters[1].written, [A]);
    }

    // Particle cancellation ties: both placements are returned with direct FVS first.
    assert_eq!(
        unicodes(&minimize_unicode_fvs("ᠤᠤ\u{180C}").unwrap()),
        vec!["ᠤ\u{180C}ᠤ", "ᠤᠤ\u{180C}"]
    );
    assert_eq!(
        unicodes(&minimize_unicode_fvs("ᠦᠦ\u{180D}").unwrap()),
        vec!["ᠦ\u{180C}ᠦ", "ᠦᠦ\u{180D}"]
    );
    assert_eq!(
        unicodes(&minimize_unicode_fvs("ᠪᠦᠦ\u{180D}").unwrap()),
        vec!["ᠪᠦ\u{180B}ᠦ", "ᠪᠦᠦ\u{180D}"]
    );
    assert_eq!(
        unicodes(&minimize_unicode_fvs("ᠪᠦ\u{180B}ᠦ\u{180D}").unwrap()),
        vec!["ᠪᠦ\u{180B}ᠦ", "ᠪᠦᠦ\u{180D}"]
    );

    let aja_default_j = minimize_unicode_fvs("ᠠᠵ\u{180E}ᠠ\u{180C}").unwrap();
    assert_eq!(unicodes(&aja_default_j), vec!["ᠠᠵ\u{180E}ᠠ\u{180C}"]);
    assert_eq!(aja_default_j[0].letters[1].written, [J]);
    assert_eq!(aja_default_j[0].letters[2].written, [Aa]);

    let aja_onset = minimize_unicode_fvs("ᠠᠵ\u{180B}\u{180E}ᠠ\u{180C}").unwrap();
    assert_eq!(unicodes(&aja_onset), vec!["ᠠᠵ\u{180E}ᠠ"]);
    assert_eq!(aja_onset[0].fvs_count, 0);
    assert_eq!(aja_onset[0].letters[1].written, [I]);

    let awa_default_w = minimize_unicode_fvs("ᠠᠸ\u{180E}ᠠ\u{180C}").unwrap();
    assert_eq!(unicodes(&awa_default_w), vec!["ᠠᠸ\u{180E}ᠠ\u{180C}"]);
    assert_eq!(awa_default_w[0].letters[1].written, [W]);

    // 5. Invalid/ignored, orphan, and repeated FVS repair.
    // 5. 修复无效/被忽略的 FVS、孤立 FVS 与重复 FVS。
    let repaired_to = minimize_unicode_fvs("ᠲ\u{180B}ᠣ").unwrap();
    assert_eq!(unicodes(&repaired_to), vec!["ᠲᠣ\u{180C}"]);
    assert!(shaper
        .same_shape("ᠲ\u{180B}ᠣ", &repaired_to[0].unicode)
        .unwrap());

    assert_eq!(
        unicodes(&minimize_unicode_fvs("\u{180B}ᠠ").unwrap()),
        vec!["ᠠ"]
    );
    assert_eq!(
        unicodes(&minimize_unicode_fvs("ᠠ\u{180E}\u{180C}ᠠ").unwrap()),
        vec!["ᠠ\u{180E}ᠠ"]
    );
    assert_eq!(
        unicodes(&minimize_unicode_fvs("ᠪᠠ\u{180F}ᠯ").unwrap()),
        vec!["ᠪᠠᠯ"]
    );
    assert_eq!(
        unicodes(&minimize_unicode_fvs("ᠪᠠ\u{180B}\u{180B}ᠯ").unwrap()),
        vec!["ᠪᠠ\u{180B}ᠯ"]
    );

    // 6. `NNBSP` (`U+202F`) and standalone Chachlag normalization to `MVS` (`U+180E`).
    // 6. `NNBSP`（`U+202F`）与独立分写 `Chachlag` 统一规范为 `MVS`（`U+180E`）。
    assert_eq!(
        unicodes(&minimize_unicode_fvs("ᠪᠠᠢᠨ\u{202F}ᠠ").unwrap()),
        vec!["ᠪᠠᠢᠨ\u{180E}ᠠ"]
    );
    assert_eq!(
        unicodes(&minimize_unicode_fvs("ᠰᠠᠷ\u{202F}ᠠ").unwrap()),
        vec!["ᠰᠠᠷ\u{180E}ᠠ"]
    );
    assert_eq!(
        unicodes(&minimize_unicode_fvs("\u{180E}ᠠ\u{180C}").unwrap()),
        vec!["\u{180E}ᠠ"]
    );
    assert_eq!(
        unicodes(&minimize_unicode_fvs("\u{202F}ᠠ").unwrap()),
        vec!["\u{180E}ᠠ"]
    );
    assert_eq!(
        unicodes(&minimize_unicode_fvs("\u{202F}ᠡ\u{180B}").unwrap()),
        vec!["\u{180E}ᠡ"]
    );

    // 7. Base-letter sequence preservation (regional `'ᠺ'` vs `'ᠻ'`, and visually identical spellings).
    // 7. 严格保持输入的基础字母序列（如地区字母 `'ᠺ'`/`'ᠻ'` 以及同形异拼词）。
    assert_eq!(
        unicodes(&minimize_unicode_fvs("ᠺᠢᠨᠣ\u{180B}").unwrap()),
        vec!["ᠺᠢᠨᠣ\u{180B}"]
    );
    assert_eq!(
        unicodes(&minimize_unicode_fvs("ᠻᠢᠨᠣ\u{180B}").unwrap()),
        vec!["ᠻᠢᠨᠣ\u{180B}"]
    );
    assert_eq!(unicodes(&minimize_unicode_fvs("ᠡᠩᠡ").unwrap()), vec!["ᠡᠩᠡ"]);
    assert_eq!(
        unicodes(&minimize_unicode_fvs("ᠡᠨᠭᠡ\u{180C}").unwrap()),
        vec!["ᠡᠨᠭᠡ\u{180C}"]
    );

    // 8. `E1–E9` expansion cases (including E8 `<bowed> + Aa:fina` and E9 `A:isol`).
    // 8. `E1–E9` 展开规则用例（含跨字母 E8 与独立字形 E9）。
    for (input, expected) in [
        ("ᠠᠷᠠᠳ", "ᠠᠷᠠᠳ"),
        ("ᠪᠠᠭᠰᠢ", "ᠪᠠᠭᠰᠢ"),
        ("ᠠᠷᠭᠠᠯ", "ᠠᠷᠭᠠᠯ"),
        ("ᡂ", "ᡂ"),
        ("ᠪᠢᠴᠢᠭ", "ᠪᠢᠴᠢᠭ"),
        ("ᠩ", "ᠩ"),
        ("ᠠ\u{180B}ᠪ\u{180B}", "ᠠ\u{180B}ᠪ\u{180B}"),
        ("ᠪᠠ\u{180B}", "ᠪᠠ"),
        ("ᠪᠠ\u{180B}\u{180E}ᠠ\u{180C}", "ᠪᠠ\u{180E}ᠠ"),
        ("ᠬ\u{180F}ᠠ\u{180B}", "ᠬ\u{180F}ᠠ\u{180B}"),
        ("ᠩᠠ\u{180B}", "ᠩᠠ\u{180B}"),
        ("ᠡ\u{180C}", "ᠡ"),
        ("ᠠ\u{180B}", "ᠠ\u{180B}"),
    ] {
        let sols = minimize_unicode_fvs(input).unwrap();
        assert_eq!(unicodes(&sols), vec![expected], "input={input:?}");
    }
    assert_eq!(
        minimize_unicode_fvs("ᠪᠠ\u{180B}").unwrap()[0].letters[1].written,
        [A, Aa]
    );
    assert_eq!(
        minimize_unicode_fvs("ᠡ\u{180C}").unwrap()[0].letters[0].written,
        [A, Aa]
    );

    // 9. Error reporting for non-Mongolian chars, non-Hudum letters, disallowed controls, and non-Chachlag MVS.
    // 9. 错误变体校验：非蒙古文字符、非传统胡都木字母、禁用控制符以及非 Chachlag 的 MVS/NNBSP。
    assert!(matches!(
        minimize_unicode_fvs("abc"),
        Err(ResolveError::TargetNormalization(_))
    ));
    assert!(matches!(
        minimize_unicode_fvs("ᠰ ᠠ"),
        Err(ResolveError::TargetNormalization(_))
    ));
    assert!(matches!(
        minimize_unicode_fvs("ᠠ᠐"),
        Err(ResolveError::TargetNormalization(_))
    ));
    assert_eq!(
        minimize_unicode_fvs("ᠠ\u{1843}"),
        Err(ResolveError::InvalidLetter {
            index: 1,
            character: '\u{1843}'
        })
    );
    assert_eq!(
        minimize_unicode_fvs("\u{181A}"),
        Err(ResolveError::InvalidLetter {
            index: 0,
            character: '\u{181A}'
        })
    );
    for rejected in [
        "ᠪ\u{200D}ᠠ",
        "ᠪ\u{200C}ᠠ",
        "ᠪ\u{180A}ᠠ",
        "ᠡᠭᠦᠳᠡᠨ\u{180E}ᠦ",
        "ᠪᠢᠴᠢᠭ\u{202F}ᠦᠨ",
        "ᠪᠠ\u{180E}ᠠ\u{180E}ᠠ",
        "ᠪᠠ\u{180E}",
        "\u{180E}",
        "\u{180B}",
        "ᠪᠠ\u{180E}ᠣ",
        "\u{180E}ᠠ\u{180B}",
    ] {
        assert_eq!(
            minimize_unicode_fvs(rejected),
            Err(ResolveError::ShapeMismatch),
            "expected ShapeMismatch for {rejected:?}"
        );
    }
}
