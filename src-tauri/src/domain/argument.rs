//! Method の引数（`Argument` 構造体。InputArguments / OutputArguments プロパティの値の要素）

use serde::{Deserialize, Serialize};

use super::{defaults, LocalizedText};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Argument {
    pub name: String,
    /// データ型（NodeSet から読んだものは NodeId 文字列。編集時は Alias・組み込み型名も受け付ける）
    pub data_type: String,
    pub value_rank: i32,
    /// カンマ区切りの次元の長さ（例: `"3,4"`）。無ければ省略
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub array_dimensions: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<LocalizedText>,
}

impl Argument {
    /// スカラー（ValueRank=-1）で説明のない引数を生成する
    pub fn new(name: impl Into<String>, data_type: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            data_type: data_type.into(),
            value_rank: defaults::VALUE_RANK,
            array_dimensions: None,
            description: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_is_a_scalar_without_description() {
        let argument = Argument::new("Speed", "i=11");
        assert_eq!(argument.value_rank, -1);
        assert_eq!(argument.array_dimensions, None);
        assert_eq!(argument.description, None);
    }

    #[test]
    fn serde_uses_camel_case_and_omits_empty_values() {
        let mut argument = Argument::new("Speed", "i=11");
        let json = serde_json::to_value(&argument).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"name": "Speed", "dataType": "i=11", "valueRank": -1})
        );
        argument.array_dimensions = Some("3".into());
        argument.description = Some(LocalizedText::new("Target speed"));
        let json = serde_json::to_value(&argument).unwrap();
        assert_eq!(json["arrayDimensions"], "3");
        assert_eq!(json["description"]["text"], "Target speed");
        let back: Argument = serde_json::from_value(json).unwrap();
        assert_eq!(back, argument);
    }
}
