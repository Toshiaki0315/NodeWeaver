pub mod argument;
pub(crate) mod element;
pub mod enum_values;
pub mod eu;
pub mod model_design;
pub mod prefixes;
pub mod reader;
pub mod typed_value;
pub mod value_ids;
pub mod variant;
pub mod writer;

use thiserror::Error;

use crate::domain::DomainError;

pub use reader::{read_nodeset, read_nodeset_with_report, ReadReport};
pub use writer::write_nodeset;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum XmlError {
    #[error("Empty XML content")]
    EmptyContent,
    #[error("Malformed XML: {0}")]
    Malformed(String),
    #[error("Root element must be UANodeSet, found {0}")]
    UnexpectedRoot(String),
    #[error("Root element must be ModelDesign, found {0}")]
    NotModelDesign(String),
    #[error("<{element}> is missing required attribute {attribute}")]
    MissingAttribute { element: String, attribute: String },
    #[error("<{element}> has invalid {attribute}: {value}")]
    InvalidAttribute {
        element: String,
        attribute: String,
        value: String,
    },
    #[error(transparent)]
    Domain(#[from] DomainError),
}

/// 書き出す `UANodeSet` に必ず付ける名前空間宣言
pub(crate) const ROOT_ATTRIBUTES: [(&str, &str); 3] = [
    ("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance"),
    ("xmlns:xsd", "http://www.w3.org/2001/XMLSchema"),
    ("xmlns", "http://opcfoundation.org/UA/2011/03/UANodeSet.xsd"),
];

/// XML 1.0 の文書に（文字参照としても）書けない制御文字などを除く。
/// 1 文字でも残すと、ファイル全体がほかのツールで読めなくなる
pub(crate) fn without_forbidden_chars(text: String) -> String {
    let forbidden = |c: char| {
        (c < ' ' && !matches!(c, '\t' | '\n' | '\r')) || matches!(c, '\u{fffe}' | '\u{ffff}')
    };
    if text.contains(forbidden) {
        text.replace(forbidden, "")
    } else {
        text
    }
}

pub fn validate_non_empty_xml(xml: &str) -> Result<(), XmlError> {
    if xml.trim().is_empty() {
        return Err(XmlError::EmptyContent);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_non_empty_xml() {
        assert!(validate_non_empty_xml("<UANodeSet />").is_ok());
        assert_eq!(validate_non_empty_xml("   "), Err(XmlError::EmptyContent));
    }

    #[test]
    fn errors_have_readable_messages() {
        let err = XmlError::MissingAttribute {
            element: "UAObject".into(),
            attribute: "NodeId".into(),
        };
        assert_eq!(
            err.to_string(),
            "<UAObject> is missing required attribute NodeId"
        );
        let err = XmlError::InvalidAttribute {
            element: "UAVariable".into(),
            attribute: "ValueRank".into(),
            value: "abc".into(),
        };
        assert_eq!(err.to_string(), "<UAVariable> has invalid ValueRank: abc");
        let err: XmlError = DomainError::InvalidNodeId("x".into()).into();
        assert_eq!(err.to_string(), "Invalid NodeId format: x");
    }
}
