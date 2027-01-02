// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{MAX_DEPTH, Value, map, parse};
use alloc::{string::ToString, vec};

#[test]
fn what_is_written_reads_back_the_same() {
    let value = map([
        ("title", "a \"b\" \\ \n\u{7f}\u{1b} é 🦊".into()),
        ("del", "plain\u{7f}tail".into()),
        ("c1", "café\u{85}©".into()),
        ("utf8", "端末 🦊 café".into()),
        ("list", vec![1, -2].into()),
        ("none", Option::<u64>::None.into()),
        ("some", Some(7_u64).into()),
        ("real", 1.0.into()),
        ("yes", true.into()),
        ("empty", Value::List(vec![])),
        ("nothing", map([])),
    ]);
    let line = value.to_string();
    assert!(!line.contains(char::is_control), "one line, whatever the title");
    assert_eq!(parse(&line), Ok(value));
}

#[test]
fn numbers_keep_their_kind() {
    for (text, value) in [
        ("0", Value::Whole(0)),
        ("-12", Value::Whole(-12)),
        ("1.0", Value::Real(1.0)),
        ("2.5E+1", Value::Real(25.0)),
        ("1e-1", Value::Real(0.1)),
        ("9223372036854775808", Value::Real(9_223_372_036_854_775_808.0)),
    ] {
        assert_eq!(parse(text), Ok(value), "{text}");
    }
    assert_eq!(Value::from(1.0).to_string(), "1.0");
    assert_eq!(Value::from(f64::NAN), Value::Null);
    assert_eq!(Value::from(u64::MAX), Value::Whole(i64::MAX));
}

#[test]
fn wrong_text_is_refused() {
    for text in [
        "",
        " ",
        "nul",
        "+1",
        "01",
        "1.",
        ".5",
        "1e",
        "--1",
        "0x1",
        "1e999",
        "NaN",
        "Infinity",
        "[",
        "[1",
        "[1,]",
        "[1 2]",
        "{",
        "{1:2}",
        "{\"a",
        "{\"a\"}",
        "{\"a\":}",
        "{\"a\":1,}",
        "{\"a\":1 \"b\"}",
        "\"",
        "\"\\",
        "\"\\x\"",
        "\"\\u12\"",
        "\"\\u12g4\"",
        "\"\n\"",
        "1 1",
        "[] ]",
        "'a'",
        "\"\\ud800\"",
        "\"\\udc00\"",
        "\"\\ud800x\"",
        "\"\\ud800\\n\"",
        "\"\\ud800\\u0041\"",
        "\"\\ud800\\u12\"",
    ] {
        assert!(parse(text).is_err(), "{text:?}");
    }
}

#[test]
fn escapes_and_white_space_are_read() {
    let text = " { \"a\" : [ true , false , null ] ,\t\"b\":\"\\b\\f\\n\\r\\t\\/\\\\\\\"\\u00e9\\ud83e\\udd8a\"}\r\n";
    let value = parse(text).unwrap();
    assert_eq!(
        value.get("a"),
        Some(&Value::List(vec![true.into(), false.into(), Value::Null]))
    );
    assert_eq!(value.get("b").and_then(Value::text), Some("\u{8}\u{c}\n\r\t/\\\"é🦊"));
}

#[test]
fn a_hostile_depth_is_refused_and_a_fair_one_is_not() {
    let nested = |n: usize| "[".repeat(n) + &"]".repeat(n);
    assert!(parse(&nested(MAX_DEPTH)).is_ok());
    assert_eq!(parse(&nested(MAX_DEPTH + 1)), Err("too deep"));
    assert_eq!(parse(&"[{\"a\":".repeat(10_000)), Err("too deep"));
}

#[test]
fn asking_a_value_for_what_it_is_not_gives_nothing() {
    let value = parse("{\"a\":-1,\"a\":2}").unwrap();
    assert_eq!(value.get("a"), Some(&Value::Whole(-1)), "the first counts");
    assert_eq!(value.get("a").and_then(Value::count), None);
    assert_eq!((value.text(), value.count(), Value::Null.get("a")), (None, None, None));
}
