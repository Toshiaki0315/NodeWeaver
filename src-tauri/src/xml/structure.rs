//! Structure の値（`ExtensionObject` の `Body` に入った構造体）の読み書き。
//! フィールドが組み込みスカラー型（またはその 1 次元配列）だけの構造体を扱う

use serde::{Deserialize, Serialize};

use super::element::{parse_element, XmlElement};
use super::variant::{escape, scalar_content, VariantError, TYPES_NAMESPACE};

/// Structure の値の書き方（DataType の定義から作る）
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructureLayout {
    /// `TypeId` に書く NodeId（DataType の XML エンコーディング。無ければ DataType）
    pub type_id: String,
    /// `Body` の中の要素名
    pub element: String,
    /// `Body` の中の要素の XML 名前空間
    pub namespace: String,
    pub fields: Vec<FieldLayout>,
}

/// フィールド 1 つの型
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldLayout {
    pub name: String,
    /// 組み込みスカラー型の名前
    pub type_name: &'static str,
    /// 1 次元配列か
    pub is_array: bool,
}

/// フィールド 1 つの値（スカラーなら `text`、配列なら `items`）
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldValue {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<Vec<String>>,
}

impl FieldValue {
    pub fn scalar(name: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            text: Some(text.into()),
            items: None,
        }
    }

    pub fn array(name: impl Into<String>, items: Vec<String>) -> Self {
        Self {
            name: name.into(),
            text: None,
            items: Some(items),
        }
    }
}

/// 値の XML を `layout` のフィールドの値として読む（無いフィールドは空）。
/// 読めない内容（未知の要素・入れ子）を含むなら `None`。テキストの前後の空白は除く
pub fn structure_fields(raw: &str, layout: &StructureLayout) -> Option<Vec<FieldValue>> {
    let root = parse_element(raw)?;
    if root.name != "ExtensionObject" || !root.text.is_empty() {
        return None;
    }
    let mut body = None;
    for child in &root.children {
        match child.name.as_str() {
            "TypeId" => {}
            "Body" if body.is_none() => body = Some(child),
            _ => return None,
        }
    }
    let [object] = body?.children.as_slice() else {
        return None;
    };
    let known = |child: &XmlElement| layout.fields.iter().any(|f| f.name == child.name);
    if !object.text.is_empty() || !object.children.iter().all(known) {
        return None;
    }
    layout
        .fields
        .iter()
        .map(|field| {
            let mut found = object.children.iter().filter(|c| c.name == field.name);
            let element = found.next();
            if found.next().is_some() {
                return None;
            }
            if field.is_array {
                let items = match element {
                    None => Vec::new(),
                    Some(element) if element.text.is_empty() => element
                        .children
                        .iter()
                        .map(|item| {
                            (item.name == field.type_name && item.children.is_empty())
                                .then(|| item.text.clone())
                        })
                        .collect::<Option<Vec<_>>>()?,
                    Some(_) => return None,
                };
                Some(FieldValue::array(field.name.clone(), items))
            } else {
                let text = match element {
                    None => String::new(),
                    Some(element) if element.children.is_empty() => element.text.clone(),
                    Some(_) => return None,
                };
                Some(FieldValue::scalar(field.name.clone(), text))
            }
        })
        .collect()
}

/// フィールドの値から `ExtensionObject` の XML を作る。
/// フィールドが `layout` と合わなければ `UnsupportedType`、値が型に合わなければ `InvalidValue`
pub fn structure_xml(
    layout: &StructureLayout,
    fields: &[FieldValue],
) -> Result<String, VariantError> {
    let unsupported = || VariantError::UnsupportedType(layout.element.clone());
    if fields.len() != layout.fields.len() {
        return Err(unsupported());
    }
    let mut content = String::new();
    for (field, value) in layout.fields.iter().zip(fields) {
        if value.name != field.name {
            return Err(unsupported());
        }
        let name = &field.name;
        match (field.is_array, &value.text, &value.items) {
            (false, Some(text), None) => {
                let text = scalar_content(field.type_name, text)?;
                content.push_str(&format!("<{name}>{text}</{name}>"));
            }
            (true, None, Some(items)) if items.is_empty() => {
                content.push_str(&format!("<{name}/>"));
            }
            (true, None, Some(items)) => {
                let type_name = field.type_name;
                content.push_str(&format!("<{name}>"));
                for item in items {
                    let item = scalar_content(type_name, item)?;
                    content.push_str(&format!("<{type_name}>{item}</{type_name}>"));
                }
                content.push_str(&format!("</{name}>"));
            }
            _ => return Err(unsupported()),
        }
    }
    let element = &layout.element;
    Ok(format!(
        "<ExtensionObject xmlns=\"{TYPES_NAMESPACE}\">\
         <TypeId><Identifier>{}</Identifier></TypeId>\
         <Body><{element} xmlns=\"{}\">{content}</{element}></Body>\
         </ExtensionObject>",
        escape(&layout.type_id),
        escape(&layout.namespace),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout() -> StructureLayout {
        StructureLayout {
            type_id: "ns=1;i=5005".into(),
            element: "Setpoint".into(),
            namespace: "urn:boiler".into(),
            fields: vec![
                FieldLayout {
                    name: "Target".into(),
                    type_name: "Double",
                    is_array: false,
                },
                FieldLayout {
                    name: "Label".into(),
                    type_name: "String",
                    is_array: false,
                },
                FieldLayout {
                    name: "Steps".into(),
                    type_name: "Int32",
                    is_array: true,
                },
            ],
        }
    }

    const WRITTEN: &str = concat!(
        r#"<ExtensionObject xmlns="http://opcfoundation.org/UA/2008/02/Types.xsd">"#,
        "<TypeId><Identifier>ns=1;i=5005</Identifier></TypeId>",
        r#"<Body><Setpoint xmlns="urn:boiler">"#,
        "<Target>21.5</Target><Label>Hot &amp; dry</Label>",
        "<Steps><Int32>1</Int32><Int32>2</Int32></Steps>",
        "</Setpoint></Body></ExtensionObject>"
    );

    fn values() -> Vec<FieldValue> {
        vec![
            FieldValue::scalar("Target", " 21.5 "),
            FieldValue::scalar("Label", "Hot & dry"),
            FieldValue::array("Steps", vec!["1".into(), "2".into()]),
        ]
    }

    #[test]
    fn writes_an_extension_object() {
        assert_eq!(structure_xml(&layout(), &values()), Ok(WRITTEN.into()));
    }

    #[test]
    fn writes_empty_arrays_as_empty_elements() {
        let mut fields = values();
        fields[2] = FieldValue::array("Steps", vec![]);
        let xml = structure_xml(&layout(), &fields).unwrap();
        assert!(xml.contains("<Steps/>"), "{xml}");
    }

    #[test]
    fn refuses_fields_that_do_not_fit() {
        let invalid = structure_xml(
            &layout(),
            &[
                FieldValue::scalar("Target", "warm"),
                FieldValue::scalar("Label", ""),
                FieldValue::array("Steps", vec![]),
            ],
        );
        assert_eq!(
            invalid,
            Err(VariantError::InvalidValue {
                type_name: "Double".into(),
                value: "warm".into(),
            })
        );
        let unsupported = Err(VariantError::UnsupportedType("Setpoint".into()));
        // 足りない・余分・型の違うフィールド
        assert_eq!(structure_xml(&layout(), &values()[..2]), unsupported);
        let mut extra = values();
        extra.push(FieldValue::scalar("Other", "1"));
        assert_eq!(structure_xml(&layout(), &extra), unsupported);
        let mut swapped = values();
        swapped[0] = FieldValue::array("Target", vec![]);
        assert_eq!(structure_xml(&layout(), &swapped), unsupported);
    }

    #[test]
    fn reads_what_it_writes_and_other_notations() {
        assert_eq!(
            structure_fields(WRITTEN, &layout()),
            Some(vec![
                FieldValue::scalar("Target", "21.5"),
                FieldValue::scalar("Label", "Hot & dry"),
                FieldValue::array("Steps", vec!["1".into(), "2".into()]),
            ])
        );
        let prefixed = r#"<uax:ExtensionObject xmlns:uax="http://opcfoundation.org/UA/2008/02/Types.xsd">
  <uax:TypeId><uax:Identifier>ns=1;i=5005</uax:Identifier></uax:TypeId>
  <uax:Body>
    <Setpoint xmlns="urn:boiler">
      <Label/>
    </Setpoint>
  </uax:Body>
</uax:ExtensionObject>"#;
        // 書かれていないフィールドは空にする
        assert_eq!(
            structure_fields(prefixed, &layout()),
            Some(vec![
                FieldValue::scalar("Target", ""),
                FieldValue::scalar("Label", ""),
                FieldValue::array("Steps", vec![]),
            ])
        );
    }

    #[test]
    fn does_not_read_unknown_content() {
        for raw in [
            "<Double>1</Double>",
            "<ExtensionObject><Body/></ExtensionObject>",
            "<ExtensionObject><Body><Setpoint><Other>1</Other></Setpoint></Body></ExtensionObject>",
            "<ExtensionObject><Body><Setpoint><Target><Double>1</Double></Target></Setpoint></Body></ExtensionObject>",
            "<ExtensionObject><Body><Setpoint><Steps><Double>1</Double></Steps></Setpoint></Body></ExtensionObject>",
            "<ExtensionObject><Body><Setpoint><Target>1</Target><Target>2</Target></Setpoint></Body></ExtensionObject>",
            "<ExtensionObject><Extra/><Body><Setpoint/></Body></ExtensionObject>",
            "<ExtensionObject><Body><Setpoint/><Setpoint/></Body></ExtensionObject>",
        ] {
            assert_eq!(structure_fields(raw, &layout()), None, "{raw}");
        }
    }

    #[test]
    fn serializes_field_values_for_the_frontend() {
        assert_eq!(
            serde_json::to_value(values()).unwrap(),
            serde_json::json!([
                { "name": "Target", "text": " 21.5 " },
                { "name": "Label", "text": "Hot & dry" },
                { "name": "Steps", "items": ["1", "2"] },
            ])
        );
        let back: FieldValue =
            serde_json::from_value(serde_json::json!({ "name": "Target", "text": "1" })).unwrap();
        assert_eq!(back, FieldValue::scalar("Target", "1"));
    }
}
