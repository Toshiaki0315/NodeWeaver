//! EngineeringUnits（EUInformation）と EURange・InstrumentRange（Range）プロパティの値の読み書き

use super::element::{parse_element, XmlElement};
use super::variant::{escape, localized_text_content, TYPES_NAMESPACE};
use crate::domain::{EuInformation, LocalizedText, Range};

/// `EUInformation` / `Range` の XML エンコーディングの NodeId（`TypeId` に書く）
const EU_INFORMATION_ENCODING_ID: &str = "i=888";
const RANGE_ENCODING_ID: &str = "i=885";

/// `ExtensionObject` の本体が `name` の要素なら、その要素
fn body<'a>(object: &'a XmlElement, name: &str) -> Option<&'a XmlElement> {
    if object.name != "ExtensionObject" {
        return None;
    }
    let mut body = None;
    for child in &object.children {
        match child.name.as_str() {
            "TypeId" => {}
            "Body" if body.is_none() => body = Some(child),
            _ => return None,
        }
    }
    match body?.children.as_slice() {
        [element] if element.name == name => Some(element),
        _ => None,
    }
}

fn localized_text(element: &XmlElement) -> Option<LocalizedText> {
    let mut text = LocalizedText::default();
    for child in &element.children {
        match child.name.as_str() {
            "Locale" => text.locale = Some(child.text.clone()).filter(|l| !l.is_empty()),
            "Text" => text.text = child.text.clone(),
            _ => return None,
        }
    }
    Some(text)
}

/// 値の XML から EUInformation を読む。読めなければ `None`
pub fn eu_information_from_value(raw: &str) -> Option<EuInformation> {
    let root = parse_element(raw)?;
    let element = body(&root, "EUInformation")?;
    let mut info = EuInformation {
        namespace_uri: String::new(),
        unit_id: 0,
        display_name: LocalizedText::default(),
        description: LocalizedText::default(),
    };
    for child in &element.children {
        match child.name.as_str() {
            "NamespaceUri" => info.namespace_uri = child.text.clone(),
            "UnitId" => info.unit_id = child.text.parse().ok()?,
            "DisplayName" => info.display_name = localized_text(child)?,
            "Description" => info.description = localized_text(child)?,
            _ => return None,
        }
    }
    Some(info)
}

/// EUInformation を値の XML（`ExtensionObject`）にする
pub fn eu_information_value_xml(info: &EuInformation) -> String {
    format!(
        "<ExtensionObject xmlns=\"{TYPES_NAMESPACE}\"><TypeId><Identifier>{EU_INFORMATION_ENCODING_ID}</Identifier></TypeId>\
         <Body><EUInformation><NamespaceUri>{}</NamespaceUri><UnitId>{}</UnitId>\
         <DisplayName>{}</DisplayName><Description>{}</Description></EUInformation></Body></ExtensionObject>",
        escape(&info.namespace_uri),
        info.unit_id,
        localized_text_content(&info.display_name),
        localized_text_content(&info.description),
    )
}

/// 値の XML から Range を読む。読めなければ `None`
pub fn range_from_value(raw: &str) -> Option<Range> {
    let root = parse_element(raw)?;
    let element = body(&root, "Range")?;
    let mut range = Range {
        low: 0.0,
        high: 0.0,
    };
    for child in &element.children {
        let value: f64 = child.text.parse().ok().filter(|v: &f64| v.is_finite())?;
        match child.name.as_str() {
            "Low" => range.low = value,
            "High" => range.high = value,
            _ => return None,
        }
    }
    Some(range)
}

/// Range を値の XML（`ExtensionObject`）にする
pub fn range_value_xml(range: &Range) -> String {
    format!(
        "<ExtensionObject xmlns=\"{TYPES_NAMESPACE}\"><TypeId><Identifier>{RANGE_ENCODING_ID}</Identifier></TypeId>\
         <Body><Range><Low>{}</Low><High>{}</High></Range></Body></ExtensionObject>",
        range.low, range.high,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn celsius() -> EuInformation {
        EuInformation {
            namespace_uri: "http://www.opcfoundation.org/UA/units/un/cefact".into(),
            unit_id: 4408652,
            display_name: LocalizedText {
                locale: Some("en".into()),
                text: "°C".into(),
            },
            description: LocalizedText::new("degree Celsius"),
        }
    }

    #[test]
    fn writes_and_reads_eu_information() {
        let xml = eu_information_value_xml(&celsius());
        assert!(xml.contains("<TypeId><Identifier>i=888</Identifier></TypeId>"));
        assert!(xml.contains("<UnitId>4408652</UnitId>"));
        assert_eq!(eu_information_from_value(&xml), Some(celsius()));
    }

    #[test]
    fn reads_eu_information_written_by_other_tools() {
        let raw = r#"<uax:ExtensionObject>
  <uax:TypeId><uax:Identifier>i=888</uax:Identifier></uax:TypeId>
  <uax:Body>
    <uax:EUInformation>
      <uax:NamespaceUri>http://www.opcfoundation.org/UA/units/un/cefact</uax:NamespaceUri>
      <uax:UnitId>4408652</uax:UnitId>
      <uax:DisplayName><uax:Locale>en</uax:Locale><uax:Text>°C</uax:Text></uax:DisplayName>
      <uax:Description><uax:Locale></uax:Locale><uax:Text>degree Celsius</uax:Text></uax:Description>
    </uax:EUInformation>
  </uax:Body>
</uax:ExtensionObject>"#;
        assert_eq!(eu_information_from_value(raw), Some(celsius()));
    }

    #[test]
    fn rejects_values_that_are_not_eu_information() {
        for raw in [
            "<Double>1</Double>",
            "<ExtensionObject><Body><Range><Low>0</Low></Range></Body></ExtensionObject>",
            "<ExtensionObject><Body><EUInformation><Other/></EUInformation></Body></ExtensionObject>",
            "<ExtensionObject><Body><EUInformation><UnitId>x</UnitId></EUInformation></Body></ExtensionObject>",
            "<ExtensionObject><Body><EUInformation><DisplayName><Bad/></DisplayName></EUInformation></Body></ExtensionObject>",
            "<ExtensionObject><Other/><Body><EUInformation/></Body></ExtensionObject>",
            "<ExtensionObject><Body/><Body/></ExtensionObject>",
        ] {
            assert_eq!(eu_information_from_value(raw), None, "{raw}");
        }
    }

    #[test]
    fn writes_and_reads_ranges() {
        let range = Range {
            low: -20.0,
            high: 120.5,
        };
        let xml = range_value_xml(&range);
        assert!(xml.contains("<TypeId><Identifier>i=885</Identifier></TypeId>"));
        assert!(xml.contains("<Low>-20</Low><High>120.5</High>"));
        assert_eq!(range_from_value(&xml), Some(range));
        for raw in [
            "<ExtensionObject><Body><Range><Low>a</Low></Range></Body></ExtensionObject>",
            "<ExtensionObject><Body><Range><Mid>1</Mid></Range></Body></ExtensionObject>",
            "<ExtensionObject><Body><Range><Low>NaN</Low></Range></Body></ExtensionObject>",
            "<Range/>",
        ] {
            assert_eq!(range_from_value(raw), None, "{raw}");
        }
    }
}
