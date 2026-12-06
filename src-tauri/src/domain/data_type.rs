//! DataType の構造定義（NodeSet2.xml の `Definition` / `Field` 要素）

use serde::{Deserialize, Serialize};

use super::{defaults, LocalizedText, XmlExtras};

/// 構造体・列挙型・OptionSet の定義（`Definition` 要素）
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DataTypeDefinition {
    /// 定義名（QualifiedName 表記のまま保持）
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbolic_name: Option<String>,
    #[serde(default)]
    pub is_union: bool,
    #[serde(default)]
    pub is_option_set: bool,
    #[serde(default)]
    pub fields: Vec<DataTypeField>,
    /// 未対応の属性（廃止された `BaseType` など）・子要素
    #[serde(default, skip_serializing_if = "XmlExtras::is_empty")]
    pub extras: XmlExtras,
}

impl DataTypeDefinition {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            symbolic_name: None,
            is_union: false,
            is_option_set: false,
            fields: Vec::new(),
            extras: XmlExtras::default(),
        }
    }
}

/// 構造体のフィールド、または列挙型・OptionSet の値（`Field` 要素）
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DataTypeField {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbolic_name: Option<String>,
    /// データ型（Alias 名 または NodeId 文字列）
    pub data_type: String,
    pub value_rank: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub array_dimensions: Option<String>,
    #[serde(default)]
    pub max_string_length: u32,
    /// 列挙値・OptionSet のビット位置（`Value` 属性）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<i32>,
    #[serde(default)]
    pub is_optional: bool,
    #[serde(default)]
    pub allow_sub_types: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub display_names: Vec<LocalizedText>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub descriptions: Vec<LocalizedText>,
    #[serde(default, skip_serializing_if = "XmlExtras::is_empty")]
    pub extras: XmlExtras,
}

impl DataTypeField {
    /// 仕様既定値（DataType=i=24, ValueRank=-1 など）でフィールドを生成する
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            symbolic_name: None,
            data_type: defaults::DATA_TYPE.into(),
            value_rank: defaults::VALUE_RANK,
            array_dimensions: None,
            max_string_length: 0,
            value: None,
            is_optional: false,
            allow_sub_types: false,
            display_names: Vec::new(),
            descriptions: Vec::new(),
            extras: XmlExtras::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_uses_specification_defaults() {
        let field = DataTypeField::new("Speed");
        assert_eq!(field.data_type, "i=24");
        assert_eq!(field.value_rank, -1);
        assert_eq!(field.value, None);
        assert!(!field.is_optional && !field.allow_sub_types);
        let definition = DataTypeDefinition::new("1:Point");
        assert!(definition.fields.is_empty());
        assert!(!definition.is_union && !definition.is_option_set);
    }

    #[test]
    fn serde_round_trips_and_omits_empty_values() {
        let mut definition = DataTypeDefinition::new("1:Point");
        let mut field = DataTypeField::new("X");
        field.value = Some(3);
        definition.fields.push(field);
        let json = serde_json::to_value(&definition).unwrap();
        assert_eq!(json["fields"][0]["dataType"], "i=24");
        assert_eq!(json["fields"][0]["value"], 3);
        assert!(json.get("extras").is_none());
        assert!(json["fields"][0].get("displayNames").is_none());
        let back: DataTypeDefinition = serde_json::from_value(json).unwrap();
        assert_eq!(back, definition);
    }
}
