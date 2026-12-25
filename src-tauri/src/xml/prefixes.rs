//! XML の断片が使う、断片の中で宣言されていない名前空間接頭辞

use std::collections::BTreeSet;

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

/// `raw`（要素の並び）が使う接頭辞のうち、断片の中で宣言されていないもの。
/// 要素名・属性名の接頭辞と、`xsi:type` の値の接頭辞を見る。XML として読めなくなったところまでを返す
pub fn undeclared_prefixes(raw: &str) -> BTreeSet<String> {
    let mut reader = Reader::from_str(raw);
    let mut found = BTreeSet::new();
    // 開いている要素ごとの、その要素で宣言された接頭辞
    let mut declared: Vec<Vec<String>> = Vec::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) => {
                let prefixes = Prefixes::of(&element);
                declared.push(prefixes.declared);
                add_undeclared(&mut found, prefixes.used, &declared);
            }
            Ok(Event::Empty(element)) => {
                let prefixes = Prefixes::of(&element);
                declared.push(prefixes.declared);
                add_undeclared(&mut found, prefixes.used, &declared);
                declared.pop();
            }
            Ok(Event::End(_)) => {
                declared.pop();
            }
            Ok(Event::Eof) | Err(_) => return found,
            Ok(_) => {}
        }
    }
}

fn add_undeclared(found: &mut BTreeSet<String>, used: Vec<String>, declared: &[Vec<String>]) {
    found.extend(
        used.into_iter()
            .filter(|prefix| !declared.iter().flatten().any(|d| d == prefix)),
    );
}

/// 属性名の接頭辞（名前空間の宣言と、宣言の要らない `xml:` は除く）
pub fn attribute_prefix(name: &str) -> Option<&str> {
    name.split_once(':')
        .map(|(prefix, _)| prefix)
        .filter(|prefix| !matches!(*prefix, "xmlns" | "xml"))
}

/// 1 つの開始タグが宣言する接頭辞と、使う接頭辞
#[derive(Default)]
struct Prefixes {
    declared: Vec<String>,
    used: Vec<String>,
}

impl Prefixes {
    fn of(element: &BytesStart<'_>) -> Self {
        let mut prefixes = Self::default();
        if let Some(prefix) = element.name().prefix() {
            prefixes
                .used
                .push(String::from_utf8_lossy(prefix.as_ref()).into_owned());
        }
        for attribute in element.attributes().flatten() {
            let name = String::from_utf8_lossy(attribute.key.as_ref());
            if let Some(prefix) = name.strip_prefix("xmlns:") {
                prefixes.declared.push(prefix.to_string());
            }
            let Some(prefix) = attribute_prefix(&name) else {
                continue;
            };
            prefixes.used.push(prefix.to_string());
            // xsi:type の値は接頭辞付きの型名
            if name.ends_with(":type") {
                let value = String::from_utf8_lossy(&attribute.value);
                if let Some((prefix, _)) = value.trim().split_once(':') {
                    prefixes.used.push(prefix.to_string());
                }
            }
        }
        prefixes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_prefixes_a_fragment_does_not_declare() {
        for (raw, expected) in [
            ("<String>uax:hi</String>", vec![]),
            ("<uax:String>hi</uax:String>", vec!["uax"]),
            ("<a:X/><b:Y c:z=\"1\"/>", vec!["a", "b", "c"]),
            (r#"<X xsi:type="uax:Point"/>"#, vec!["uax", "xsi"]),
            // 接頭辞の無い type や、ほかの属性の値は接頭辞として扱わない
            (r#"<X type="uax:Point" name="b:c"/>"#, vec![]),
            (r#"<X xsi:type="Point"/>"#, vec!["xsi"]),
            (r#"<X xml:lang="ja"/>"#, vec![]),
            // 断片の中の宣言は、その要素と子孫だけで有効
            (r#"<a:X xmlns:a="urn:a"><a:Y/></a:X>"#, vec![]),
            (r#"<a:X xmlns:a="urn:a"/><a:Y/>"#, vec!["a"]),
            (r#"<X><Y xmlns:a="urn:a"><a:Z/></Y><a:Z/></X>"#, vec!["a"]),
            ("", vec![]),
            ("<a:X></b:X>", vec!["a"]),
        ] {
            let found: Vec<String> = undeclared_prefixes(raw).into_iter().collect();
            assert_eq!(found, expected, "{raw}");
        }
    }
}
