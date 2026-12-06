//! 列挙型の EnumValues（`EnumValueType` の配列）・EnumStrings（`LocalizedText` の配列）プロパティの値の書き出し

use super::variant::{list_xml, localized_text_content};
use crate::domain::LocalizedText;

/// `EnumValueType` の XML エンコーディングの NodeId（`TypeId` に書く）
const ENUM_VALUE_TYPE_ENCODING_ID: &str = "i=7616";

/// EnumValues の 1 要素
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumValue {
    pub value: i64,
    pub display_name: LocalizedText,
    pub description: Option<LocalizedText>,
}

/// EnumValues プロパティの値の XML
pub fn enum_values_xml(values: &[EnumValue]) -> String {
    let items = values
        .iter()
        .map(|value| {
            let description = match &value.description {
                Some(text) => format!("<Description>{}</Description>", localized_text_content(text)),
                None => "<Description/>".to_string(),
            };
            format!(
                "<ExtensionObject><TypeId><Identifier>{ENUM_VALUE_TYPE_ENCODING_ID}</Identifier></TypeId>\
                 <Body><EnumValueType><Value>{}</Value><DisplayName>{}</DisplayName>{description}\
                 </EnumValueType></Body></ExtensionObject>",
                value.value,
                localized_text_content(&value.display_name),
            )
        })
        .collect();
    list_xml("ListOfExtensionObject", items)
}

/// EnumStrings プロパティの値の XML
pub fn enum_strings_xml(strings: &[LocalizedText]) -> String {
    let items = strings
        .iter()
        .map(|text| {
            format!(
                "<LocalizedText>{}</LocalizedText>",
                localized_text_content(text)
            )
        })
        .collect();
    list_xml("ListOfLocalizedText", items)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST_OF_EXTENSION_OBJECT: &str =
        r#"<ListOfExtensionObject xmlns="http://opcfoundation.org/UA/2008/02/Types.xsd">"#;

    #[test]
    fn writes_enum_values() {
        let values = [
            EnumValue {
                value: 1,
                display_name: LocalizedText::new("On & Off"),
                description: None,
            },
            EnumValue {
                value: -2,
                display_name: LocalizedText {
                    locale: Some("en".into()),
                    text: "Broken".into(),
                },
                description: Some(LocalizedText::new("Needs <repair>")),
            },
        ];
        assert_eq!(
            enum_values_xml(&values),
            [
                LIST_OF_EXTENSION_OBJECT,
                "<ExtensionObject><TypeId><Identifier>i=7616</Identifier></TypeId><Body><EnumValueType>",
                "<Value>1</Value><DisplayName><Text>On &amp; Off</Text></DisplayName><Description/>",
                "</EnumValueType></Body></ExtensionObject>",
                "<ExtensionObject><TypeId><Identifier>i=7616</Identifier></TypeId><Body><EnumValueType>",
                "<Value>-2</Value><DisplayName><Locale>en</Locale><Text>Broken</Text></DisplayName>",
                "<Description><Text>Needs &lt;repair&gt;</Text></Description>",
                "</EnumValueType></Body></ExtensionObject>",
                "</ListOfExtensionObject>",
            ]
            .concat()
        );
        assert_eq!(
            enum_values_xml(&[]),
            r#"<ListOfExtensionObject xmlns="http://opcfoundation.org/UA/2008/02/Types.xsd"/>"#
        );
    }

    #[test]
    fn writes_enum_strings() {
        let strings = [
            LocalizedText::new("NORMAL"),
            LocalizedText {
                locale: Some("de".into()),
                text: "Fehler".into(),
            },
        ];
        assert_eq!(
            enum_strings_xml(&strings),
            concat!(
                r#"<ListOfLocalizedText xmlns="http://opcfoundation.org/UA/2008/02/Types.xsd">"#,
                "<LocalizedText><Text>NORMAL</Text></LocalizedText>",
                "<LocalizedText><Locale>de</Locale><Text>Fehler</Text></LocalizedText>",
                "</ListOfLocalizedText>"
            )
        );
        assert_eq!(
            enum_strings_xml(&[]),
            r#"<ListOfLocalizedText xmlns="http://opcfoundation.org/UA/2008/02/Types.xsd"/>"#
        );
    }
}
