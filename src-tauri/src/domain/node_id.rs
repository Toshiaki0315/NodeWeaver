//! OPC UA NodeId（Part 6 §5.3.1.10 の文字列表現）

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::DomainError;

/// NodeId の識別子部分
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Identifier {
    /// `i=<UInt32>`
    Numeric(u32),
    /// `s=<String>`
    String(String),
    /// `g=<Guid>`（小文字正規化済み `xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx`）
    Guid(String),
    /// `b=<Base64>`
    Opaque(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId {
    pub namespace_index: u16,
    pub identifier: Identifier,
}

impl NodeId {
    pub fn numeric(namespace_index: u16, value: u32) -> Self {
        Self {
            namespace_index,
            identifier: Identifier::Numeric(value),
        }
    }

    pub fn string(namespace_index: u16, value: impl Into<String>) -> Self {
        Self {
            namespace_index,
            identifier: Identifier::String(value.into()),
        }
    }

    /// `[ns=<u16>;]<i|s|g|b>=<value>` 形式の文字列をパースする。
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let invalid = || DomainError::InvalidNodeId(raw.to_string());
        let text = raw.trim();

        let (namespace_index, body) = match text.strip_prefix("ns=") {
            Some(after_ns) => {
                let (ns, body) = after_ns.split_once(';').ok_or_else(invalid)?;
                (parse_decimal::<u16>(ns).ok_or_else(invalid)?, body)
            }
            None => (0, text),
        };

        let (kind, value) = body.split_once('=').ok_or_else(invalid)?;
        let identifier = match kind {
            "i" => Identifier::Numeric(parse_decimal::<u32>(value).ok_or_else(invalid)?),
            "s" => Identifier::String(value.to_string()),
            "g" => Identifier::Guid(normalize_guid(value).ok_or_else(invalid)?),
            "b" if is_base64(value) => Identifier::Opaque(value.to_string()),
            _ => return Err(invalid()),
        };

        Ok(Self {
            namespace_index,
            identifier,
        })
    }
}

/// 符号・空白を許さない 10 進数のパース
fn parse_decimal<T: FromStr>(text: &str) -> Option<T> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// `xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx` を検証し小文字に正規化する
fn normalize_guid(text: &str) -> Option<String> {
    const HYPHENS: [usize; 4] = [8, 13, 18, 23];
    let valid = text.len() == 36
        && text.bytes().enumerate().all(|(i, b)| {
            if HYPHENS.contains(&i) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        });
    valid.then(|| text.to_ascii_lowercase())
}

/// パディング付き標準 Base64 (RFC 4648) か判定する
fn is_base64(text: &str) -> bool {
    let data = text.trim_end_matches('=');
    let padding = text.len() - data.len();
    !data.is_empty()
        && text.len().is_multiple_of(4)
        && padding <= 2
        && data
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/')
}

impl FromStr for NodeId {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.namespace_index != 0 {
            write!(f, "ns={};", self.namespace_index)?;
        }
        match &self.identifier {
            Identifier::Numeric(v) => write!(f, "i={v}"),
            Identifier::String(v) => write!(f, "s={v}"),
            Identifier::Guid(v) => write!(f, "g={v}"),
            Identifier::Opaque(v) => write!(f, "b={v}"),
        }
    }
}

impl Serialize for NodeId {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for NodeId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Self::parse(&raw).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn invalid(raw: &str) -> Result<NodeId, DomainError> {
        Err(DomainError::InvalidNodeId(raw.to_string()))
    }

    #[test]
    fn parses_numeric_with_namespace() {
        let id = NodeId::parse("ns=2;i=1001").unwrap();
        assert_eq!(id, NodeId::numeric(2, 1001));
        assert_eq!(id.namespace_index, 2);
        assert_eq!(id.identifier, Identifier::Numeric(1001));
    }

    #[test]
    fn parses_numeric_default_namespace() {
        assert_eq!(NodeId::parse("i=85").unwrap(), NodeId::numeric(0, 85));
    }

    #[test]
    fn parses_string_identifier_containing_separators() {
        let id = NodeId::parse("ns=1;s=Line;1=Motor").unwrap();
        assert_eq!(id, NodeId::string(1, "Line;1=Motor"));
    }

    #[test]
    fn parses_empty_string_identifier() {
        assert_eq!(NodeId::parse("s=").unwrap(), NodeId::string(0, ""));
    }

    #[test]
    fn parses_guid_and_normalizes_to_lowercase() {
        let id = NodeId::parse("ns=3;g=09087E75-8E5E-499B-954F-F2A9603DB28A").unwrap();
        assert_eq!(id.namespace_index, 3);
        assert_eq!(
            id.identifier,
            Identifier::Guid("09087e75-8e5e-499b-954f-f2a9603db28a".to_string())
        );
    }

    #[test]
    fn parses_opaque_base64() {
        let id = NodeId::parse("ns=1;b=M/RbKBsRVkePCePcx24oRA==").unwrap();
        assert_eq!(
            id.identifier,
            Identifier::Opaque("M/RbKBsRVkePCePcx24oRA==".to_string())
        );
    }

    #[test]
    fn trims_surrounding_whitespace() {
        assert_eq!(
            NodeId::parse("  ns=1;i=5\n").unwrap(),
            NodeId::numeric(1, 5)
        );
    }

    #[test]
    fn rejects_invalid_formats() {
        for raw in [
            "",
            "invalid",
            "ns=1",
            "ns=1;",
            "ns=abc;i=1",
            "ns=70000;i=1",
            "i=",
            "i=-1",
            "i=4294967296",
            "i=12a",
            "x=1",
            "g=not-a-guid",
            "g=09087e75-8e5e-499b-954f-f2a9603db28",
            "g=09087e75x8e5e-499b-954f-f2a9603db28a",
            "g=g9087e75-8e5e-499b-954f-f2a9603db28a",
            "b=",
            "b=abc",
            "b=ab$=",
            "b=a===",
            "b=ab=c",
            "ns=1;ns=2;i=1",
        ] {
            assert_eq!(NodeId::parse(raw), invalid(raw), "input: {raw:?}");
        }
    }

    #[test]
    fn formats_omitting_namespace_zero() {
        assert_eq!(NodeId::numeric(0, 85).to_string(), "i=85");
        assert_eq!(NodeId::numeric(1, 1001).to_string(), "ns=1;i=1001");
        assert_eq!(NodeId::string(2, "A;B").to_string(), "ns=2;s=A;B");
    }

    #[test]
    fn round_trips_all_identifier_kinds() {
        for raw in [
            "i=85",
            "ns=1;i=1001",
            "ns=1;s=Line;1=Motor",
            "ns=3;g=09087e75-8e5e-499b-954f-f2a9603db28a",
            "ns=1;b=M/RbKBsRVkePCePcx24oRA==",
            "b=QUJD",
        ] {
            assert_eq!(NodeId::parse(raw).unwrap().to_string(), raw);
        }
    }

    #[test]
    fn from_str_delegates_to_parse() {
        let id: NodeId = "ns=4;i=7".parse().unwrap();
        assert_eq!(id, NodeId::numeric(4, 7));
    }

    #[test]
    fn serde_uses_string_representation() {
        let id = NodeId::string(1, "Pump");
        let json = serde_json::to_string(&id).unwrap();
        assert_eq!(json, "\"ns=1;s=Pump\"");
        let back: NodeId = serde_json::from_str(&json).unwrap();
        assert_eq!(back, id);

        let err = serde_json::from_str::<NodeId>("\"bogus\"").unwrap_err();
        assert!(err.to_string().contains("Invalid NodeId format: bogus"));
        assert!(serde_json::from_str::<NodeId>("42").is_err());
    }
}
