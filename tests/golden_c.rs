//! Paridad con el C original: reproduce los casos grabados de `MiFutbolC/utils.c`
//! (`tests/fixtures/c_golden/cases.jsonl`, regenerado con `scripts/c_golden/regen.sh`)
//! contra las funciones equivalentes del port.

use mifutbol_rs::domain::dates;
use mifutbol_rs::util::text::escape_html;
use serde_json::Value;

/// Diferencias deliberadas con el C: `(función C, entrada, salida Rust)`.
/// Cada una debe seguir ocurriendo; si el port pasa a coincidir, se borra de aquí.
const KNOWN_DIFFS: &[(&str, &str, &str)] = &[
    // La UI muestra siempre `DD/MM/YYYY HH:MM` (dates::display_datetime); el C copia los segundos.
    (
        "format_date_for_display",
        "2024-02-29 09:05:00",
        "29/02/2024 09:05",
    ),
    // La BD guarda siempre ISO con segundos (dates::to_iso_datetime); el C conserva `HH:MM`.
    (
        "convert_display_date_to_storage",
        "31/12/2024 18:30",
        "2024-12-31 18:30:00",
    ),
];

fn rust_equivalent(func: &str, input: &str) -> Option<String> {
    let has_time = input.len() > 10;
    match func {
        "html_escape_a" => Some(escape_html(input)),
        "format_date_for_display" if has_time => {
            dates::parse_datetime(input).map(dates::display_datetime)
        }
        "format_date_for_display" => dates::parse_date(input).map(dates::display_date),
        "convert_display_date_to_storage" if has_time => {
            dates::parse_datetime(input).map(dates::to_iso_datetime)
        }
        "convert_display_date_to_storage" => dates::parse_date(input).map(dates::to_iso_date),
        _ => None,
    }
}

#[test]
fn port_matches_recorded_c_cases() {
    let mut cases = 0;
    let mut mismatches = Vec::new();
    let mut seen_diffs = Vec::new();

    for line in include_str!("fixtures/c_golden/cases.jsonl").lines() {
        let case: Value = serde_json::from_str(line).expect("línea JSONL válida");
        if case.get("meta").is_some() {
            continue;
        }
        let (func, input, expected) = (
            case["fn"].as_str().expect("fn"),
            case["input"].as_str().expect("input"),
            case["output"].as_str().expect("output"),
        );
        cases += 1;
        let actual = rust_equivalent(func, input)
            .unwrap_or_else(|| panic!("sin equivalente Rust para {func}({input:?})"));
        if actual == expected {
            continue;
        }
        if KNOWN_DIFFS.contains(&(func, input, actual.as_str())) {
            seen_diffs.push(format!("{func}({input:?})"));
            continue;
        }
        mismatches.push(format!("{func}({input:?}): C={expected:?} Rust={actual:?}"));
    }

    assert!(cases > 0, "no hay casos grabados");
    assert!(
        mismatches.is_empty(),
        "difiere del C:\n{}",
        mismatches.join("\n")
    );
    for (func, input, _) in KNOWN_DIFFS {
        assert!(
            seen_diffs.contains(&format!("{func}({input:?})")),
            "KNOWN_DIFFS obsoleto: {func}({input:?}) ya coincide o ya no se graba"
        );
    }
}
