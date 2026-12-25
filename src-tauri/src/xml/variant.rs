//! `Value` 要素に入る Variant の XML 表現のうち、組み込み型のスカラー値と配列の読み書き

use quick_xml::events::Event;
use quick_xml::Reader;
use thiserror::Error;

use super::element::cdata_text;

/// OPC UA の型の XML 名前空間（Variant の要素はこの名前空間に属する）
pub(crate) const TYPES_NAMESPACE: &str = "http://opcfoundation.org/UA/2008/02/Types.xsd";

/// 編集できる組み込みスカラー型（ns=0 の数値 NodeId, 型名 = XML の要素名）
pub const SCALAR_TYPES: [(u32, &str); 13] = [
    (1, "Boolean"),
    (2, "SByte"),
    (3, "Byte"),
    (4, "Int16"),
    (5, "UInt16"),
    (6, "Int32"),
    (7, "UInt32"),
    (8, "Int64"),
    (9, "UInt64"),
    (10, "Float"),
    (11, "Double"),
    (12, "String"),
    (13, "DateTime"),
];

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum VariantError {
    #[error("{value} is not a valid {type_name} value")]
    InvalidValue { type_name: String, value: String },
    #[error("Values of type {0} cannot be edited")]
    UnsupportedType(String),
}

/// 組み込みスカラー型の名前なら、その型名
pub(crate) fn scalar_type(name: &str) -> Option<&'static str> {
    SCALAR_TYPES
        .iter()
        .find(|(_, scalar)| *scalar == name)
        .map(|(_, scalar)| *scalar)
}

/// 組み込みスカラー型の値なら、その文字列表現を返す（配列・構造体・未知の型は `None`）
pub fn scalar_value_text(raw: &str) -> Option<String> {
    let mut reader = Reader::from_str(raw.trim());
    let (name, text) = match reader.read_event().ok()? {
        Event::Empty(element) => (local_name(element.local_name().as_ref())?, String::new()),
        Event::Start(element) => {
            let name = local_name(element.local_name().as_ref())?;
            let text = element_text(&mut reader, &name)?;
            (name, text)
        }
        _ => return None,
    };
    let at_end = matches!(reader.read_event(), Ok(Event::Eof));
    (at_end && scalar_type(&name).is_some()).then_some(text)
}

/// 組み込みスカラー型の配列（`ListOf...`）なら、要素の型名と各要素の文字列表現を返す
pub fn array_value_items(raw: &str) -> Option<(&'static str, Vec<String>)> {
    let mut reader = Reader::from_str(raw.trim());
    let (list_name, empty) = match reader.read_event().ok()? {
        Event::Start(element) => (local_name(element.local_name().as_ref())?, false),
        Event::Empty(element) => (local_name(element.local_name().as_ref())?, true),
        _ => return None,
    };
    let type_name = scalar_type(list_name.strip_prefix("ListOf")?)?;
    let mut items = Vec::new();
    if !empty {
        loop {
            match reader.read_event().ok()? {
                Event::Start(item) if local_name(item.local_name().as_ref())? == type_name => {
                    items.push(element_text(&mut reader, type_name)?);
                }
                Event::Empty(item) if local_name(item.local_name().as_ref())? == type_name => {
                    items.push(String::new());
                }
                Event::Text(text) if text.unescape().ok()?.trim().is_empty() => {}
                Event::End(_) => break,
                _ => return None,
            }
        }
    }
    matches!(reader.read_event(), Ok(Event::Eof)).then_some((type_name, items))
}

/// 開始タグを読んだ後の、終了タグまでのテキスト（子要素があれば `None`）
fn element_text(reader: &mut Reader<&[u8]>, name: &str) -> Option<String> {
    let mut text = String::new();
    loop {
        match reader.read_event().ok()? {
            Event::Text(t) => text.push_str(&t.unescape().ok()?),
            Event::CData(data) => text.push_str(&cdata_text(data)?),
            Event::End(end) if local_name(end.local_name().as_ref())? == name => return Some(text),
            _ => return None,
        }
    }
}

fn local_name(bytes: &[u8]) -> Option<String> {
    std::str::from_utf8(bytes).ok().map(str::to_string)
}

/// 型名と文字列から Variant の XML を作る。値が型に合わなければエラー
pub fn scalar_value_xml(type_name: &str, text: &str) -> Result<String, VariantError> {
    let content = scalar_content(type_name, text)?;
    Ok(format!(
        "<{type_name} xmlns=\"{TYPES_NAMESPACE}\">{content}</{type_name}>"
    ))
}

/// 要素の型名と各要素の文字列から `ListOf...` の XML を作る。値が型に合わなければエラー
pub fn array_value_xml(type_name: &str, items: &[String]) -> Result<String, VariantError> {
    if scalar_type(type_name).is_none() {
        return Err(VariantError::UnsupportedType(type_name.into()));
    }
    let items = items
        .iter()
        .map(|text| {
            scalar_content(type_name, text).map(|c| format!("<{type_name}>{c}</{type_name}>"))
        })
        .collect::<Result<String, _>>()?;
    Ok(list_xml(&format!("ListOf{type_name}"), items))
}

/// 組み込みスカラー型の値の要素の中身（検証・正規化・エスケープ済み）
pub(crate) fn scalar_content(type_name: &str, text: &str) -> Result<String, VariantError> {
    if scalar_type(type_name).is_none() {
        return Err(VariantError::UnsupportedType(type_name.into()));
    }
    let invalid = || VariantError::InvalidValue {
        type_name: type_name.into(),
        value: text.into(),
    };
    let value = text.trim();
    let content = match type_name {
        "Boolean" => match value.to_ascii_lowercase().as_str() {
            "true" | "1" => "true".to_string(),
            "false" | "0" => "false".to_string(),
            _ => return Err(invalid()),
        },
        "SByte" => integer::<i8>(value).ok_or_else(invalid)?,
        "Byte" => integer::<u8>(value).ok_or_else(invalid)?,
        "Int16" => integer::<i16>(value).ok_or_else(invalid)?,
        "UInt16" => integer::<u16>(value).ok_or_else(invalid)?,
        "Int32" => integer::<i32>(value).ok_or_else(invalid)?,
        "UInt32" => integer::<u32>(value).ok_or_else(invalid)?,
        "Int64" => integer::<i64>(value).ok_or_else(invalid)?,
        "UInt64" => integer::<u64>(value).ok_or_else(invalid)?,
        "Float" | "Double" => floating(value).ok_or_else(invalid)?,
        "DateTime" => is_date_time(value)
            .then(|| value.to_string())
            .ok_or_else(invalid)?,
        // String は前後の空白も値の一部として残す
        _ => escape(text),
    };
    Ok(content)
}

fn integer<T: std::str::FromStr + ToString>(value: &str) -> Option<String> {
    value.parse::<T>().ok().map(|n| n.to_string())
}

/// xs:float / xs:double（INF, -INF, NaN を含む）
fn floating(value: &str) -> Option<String> {
    let special = matches!(value, "INF" | "-INF" | "NaN");
    let numeric = value
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | 'e' | 'E'))
        && value.parse::<f64>().is_ok();
    (special || numeric).then(|| value.to_string())
}

/// xs:dateTime（`YYYY-MM-DDThh:mm:ss[.fff][Z|±hh:mm]`）
fn is_date_time(value: &str) -> bool {
    let bytes = value.as_bytes();
    let digits = |range: std::ops::Range<usize>| {
        bytes
            .get(range)
            .is_some_and(|b| b.iter().all(u8::is_ascii_digit))
    };
    let at = |i: usize, c: u8| bytes.get(i) == Some(&c);
    let date_time = digits(0..4)
        && at(4, b'-')
        && digits(5..7)
        && at(7, b'-')
        && digits(8..10)
        && at(10, b'T')
        && digits(11..13)
        && at(13, b':')
        && digits(14..16)
        && at(16, b':')
        && digits(17..19);
    if !date_time {
        return false;
    }
    let mut rest = &value[19..];
    if let Some(fraction) = rest.strip_prefix('.') {
        let length = fraction.bytes().take_while(u8::is_ascii_digit).count();
        if length == 0 {
            return false;
        }
        rest = &fraction[length..];
    }
    match rest.as_bytes() {
        [] | [b'Z'] => true,
        [sign, h1, h2, b':', m1, m2] => {
            matches!(sign, b'+' | b'-') && [h1, h2, m1, m2].iter().all(|b| b.is_ascii_digit())
        }
        _ => false,
    }
}

/// `LocalizedText` 型の要素の中身（`<Locale>` と `<Text>`）
pub(crate) fn localized_text_content(text: &crate::domain::LocalizedText) -> String {
    let locale = text
        .locale
        .as_ref()
        .map(|locale| format!("<Locale>{}</Locale>", escape(locale)))
        .unwrap_or_default();
    format!("{locale}<Text>{}</Text>", escape(&text.text))
}

/// `ListOf...` 配列要素（中身が空なら自己終了タグ）
pub(crate) fn list_xml(name: &str, items: String) -> String {
    if items.is_empty() {
        format!("<{name} xmlns=\"{TYPES_NAMESPACE}\"/>")
    } else {
        format!("<{name} xmlns=\"{TYPES_NAMESPACE}\">{items}</{name}>")
    }
}

/// 要素の中身としてのエスケープ。XML に書けない文字は除く
pub(crate) fn escape(text: &str) -> String {
    super::without_forbidden_chars(
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn xml(name: &str, text: &str) -> String {
        format!("<{name} xmlns=\"http://opcfoundation.org/UA/2008/02/Types.xsd\">{text}</{name}>")
    }

    #[test]
    fn lists_the_built_in_scalar_types() {
        let names: Vec<_> = SCALAR_TYPES.iter().map(|(_, name)| *name).collect();
        assert_eq!(
            names,
            [
                "Boolean", "SByte", "Byte", "Int16", "UInt16", "Int32", "UInt32", "Int64",
                "UInt64", "Float", "Double", "String", "DateTime"
            ]
        );
        assert_eq!(SCALAR_TYPES[0].0, 1);
        assert_eq!(SCALAR_TYPES[12].0, 13);
    }

    #[test]
    fn writes_valid_scalars_in_the_types_namespace() {
        let cases = [
            ("Boolean", " TRUE ", "true"),
            ("Boolean", "0", "false"),
            ("SByte", "-128", "-128"),
            ("Byte", "255", "255"),
            ("Int16", "-32768", "-32768"),
            ("UInt16", "65535", "65535"),
            ("Int32", " 42 ", "42"),
            ("UInt32", "4294967295", "4294967295"),
            ("Int64", "-9223372036854775808", "-9223372036854775808"),
            ("UInt64", "18446744073709551615", "18446744073709551615"),
            ("Float", "1.5", "1.5"),
            ("Double", "-2.5e3", "-2.5e3"),
            ("Double", "INF", "INF"),
            ("Double", "NaN", "NaN"),
            ("DateTime", "2026-12-06T10:00:00Z", "2026-12-06T10:00:00Z"),
            (
                "DateTime",
                "2026-12-06T10:00:00.123+09:00",
                "2026-12-06T10:00:00.123+09:00",
            ),
            ("String", " a < b & c ", " a &lt; b &amp; c "),
        ];
        for (type_name, input, expected) in cases {
            assert_eq!(
                scalar_value_xml(type_name, input),
                Ok(xml(type_name, expected)),
                "{type_name} {input:?}"
            );
        }
    }

    #[test]
    fn rejects_values_that_do_not_fit_the_type() {
        let cases = [
            ("Boolean", "yes"),
            ("SByte", "128"),
            ("Byte", "-1"),
            ("UInt16", "65536"),
            ("Int32", "1.0"),
            ("UInt64", ""),
            ("Float", "abc"),
            ("Double", "inf"),
            ("Double", "1e"),
            ("DateTime", "2026-12-06"),
            ("DateTime", "2026-12-06T10:00"),
            ("DateTime", "2026-12-06T10:00:00X"),
        ];
        for (type_name, input) in cases {
            assert_eq!(
                scalar_value_xml(type_name, input),
                Err(VariantError::InvalidValue {
                    type_name: type_name.into(),
                    value: input.into(),
                }),
                "{type_name} {input:?}"
            );
        }
        assert_eq!(
            scalar_value_xml("Guid", "x"),
            Err(VariantError::UnsupportedType("Guid".into()))
        );
    }

    #[test]
    fn reads_scalars_with_any_prefix() {
        let cases = [
            (xml("Double", "1.5"), Some("1.5")),
            ("<uax:Int32>7</uax:Int32>".to_string(), Some("7")),
            ("<String>a &lt; b</String>".to_string(), Some("a < b")),
            ("<uax:String/>".to_string(), Some("")),
            ("<Boolean>true</Boolean>".to_string(), Some("true")),
        ];
        for (raw, expected) in cases {
            assert_eq!(scalar_value_text(&raw).as_deref(), expected, "{raw}");
        }
    }

    #[test]
    fn does_not_read_arrays_structures_or_unknown_types() {
        for raw in [
            "<ListOfInt32><Int32>1</Int32></ListOfInt32>",
            "<LocalizedText><Text>a</Text></LocalizedText>",
            "<Guid><String>x</String></Guid>",
            "<Int32>1</Int32><Int32>2</Int32>",
            "plain text",
            "<Int32>1",
            "",
        ] {
            assert_eq!(scalar_value_text(raw), None, "{raw}");
        }
    }

    #[test]
    fn round_trips_written_values() {
        let written = scalar_value_xml("String", "x & y").unwrap();
        assert_eq!(scalar_value_text(&written).as_deref(), Some("x & y"));
    }

    #[test]
    fn writes_arrays_of_built_in_types() {
        assert_eq!(
            array_value_xml("Int32", &[" 1 ".into(), "-2".into()]),
            Ok(xml("ListOfInt32", "<Int32>1</Int32><Int32>-2</Int32>"))
        );
        assert_eq!(
            array_value_xml("String", &["a & b".into()]),
            Ok(xml("ListOfString", "<String>a &amp; b</String>"))
        );
        assert_eq!(
            array_value_xml("Double", &[]),
            Ok("<ListOfDouble xmlns=\"http://opcfoundation.org/UA/2008/02/Types.xsd\"/>".into())
        );
        assert_eq!(
            array_value_xml("Byte", &["1".into(), "256".into()]),
            Err(VariantError::InvalidValue {
                type_name: "Byte".into(),
                value: "256".into(),
            })
        );
        assert_eq!(
            array_value_xml("Guid", &[]),
            Err(VariantError::UnsupportedType("Guid".into()))
        );
    }

    #[test]
    fn reads_arrays_of_built_in_types() {
        let cases = [
            (
                xml("ListOfDouble", "<Double>1.5</Double>\n  <Double>2</Double>"),
                Some(("Double", vec!["1.5", "2"])),
            ),
            (
                "<uax:ListOfString><uax:String>a &lt; b</uax:String><uax:String/></uax:ListOfString>"
                    .to_string(),
                Some(("String", vec!["a < b", ""])),
            ),
            ("<ListOfInt32/>".to_string(), Some(("Int32", vec![]))),
            ("<ListOfInt32><Double>1</Double></ListOfInt32>".to_string(), None),
            ("<ListOfGuid><Guid/></ListOfGuid>".to_string(), None),
            ("<ListOfInt32>1</ListOfInt32>".to_string(), None),
            ("<Int32>1</Int32>".to_string(), None),
        ];
        for (raw, expected) in cases {
            let expected = expected.map(|(name, items): (&str, Vec<&str>)| {
                (
                    name,
                    items.into_iter().map(String::from).collect::<Vec<_>>(),
                )
            });
            assert_eq!(
                array_value_items(&raw)
                    .as_ref()
                    .map(|(name, items)| (*name, items.clone())),
                expected,
                "{raw}"
            );
        }
        let written = array_value_xml("String", &[" x ".into()]).unwrap();
        assert_eq!(
            array_value_items(&written),
            Some(("String", vec![" x ".to_string()]))
        );
    }

    #[test]
    fn errors_have_messages() {
        assert_eq!(
            VariantError::InvalidValue {
                type_name: "Int32".into(),
                value: "x".into()
            }
            .to_string(),
            "x is not a valid Int32 value"
        );
        assert_eq!(
            VariantError::UnsupportedType("Guid".into()).to_string(),
            "Values of type Guid cannot be edited"
        );
    }

    #[test]
    fn reads_values_written_as_cdata() {
        assert_eq!(
            scalar_value_text("<String>a<![CDATA[ <b> &amp; ]]></String>").as_deref(),
            Some("a <b> &amp; ")
        );
        assert_eq!(
            array_value_items(
                "<ListOfString><String><![CDATA[x]]></String><String>y</String></ListOfString>"
            ),
            Some(("String", vec!["x".to_string(), "y".to_string()]))
        );
    }
}
