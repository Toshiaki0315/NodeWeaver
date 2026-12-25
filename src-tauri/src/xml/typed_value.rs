//! DataType の定義に沿った値の XML の読み書き。
//! 組み込みスカラー型・列挙型・Structure（省略できるフィールド・入れ子を含む）と、
//! それらの 1 次元配列、組み込み型と列挙型の多次元配列（`Matrix`）を扱う

use serde::{Deserialize, Serialize};

use super::element::{parse_element, XmlElement};
use super::variant::{escape, scalar_content, VariantError, TYPES_NAMESPACE};

/// 値の型（DataType の定義から作る）
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum TypeLayout {
    /// 組み込みスカラー型
    Scalar {
        type_name: &'static str,
    },
    Enum(EnumLayout),
    Structure(StructureLayout),
}

/// 列挙型
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnumLayout {
    /// 列挙型の名前（配列の要素名にも使う）
    pub name: String,
    /// 配列の要素を書く XML 名前空間
    #[serde(skip)]
    pub namespace: String,
    pub choices: Vec<EnumChoice>,
}

/// 列挙型の値 1 つ
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EnumChoice {
    pub name: String,
    pub value: i32,
}

/// Structure の値の書き方
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StructureLayout {
    /// `TypeId` に書く NodeId（DataType の XML エンコーディング。無ければ DataType）
    #[serde(skip)]
    pub type_id: String,
    /// 要素名（DataType の名前）
    pub name: String,
    /// フィールドの要素を書く XML 名前空間
    #[serde(skip)]
    pub namespace: String,
    pub fields: Vec<FieldLayout>,
}

/// フィールド 1 つの型
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldLayout {
    pub name: String,
    /// 省略できるフィールドか
    pub optional: bool,
    /// 1 次元配列か
    pub is_array: bool,
    /// 要素を書く XML 名前空間（別の名前空間の上位の型から継承したフィールド。無ければ Structure の名前空間）
    #[serde(skip)]
    pub namespace: Option<String>,
    pub layout: TypeLayout,
}

/// 値（列挙型の値は数値の文字列）
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Value {
    Scalar {
        text: String,
    },
    Array {
        items: Vec<Value>,
    },
    /// フィールドの値（定義の順。省略したフィールドは `None`）
    Structure {
        fields: Vec<Option<Value>>,
    },
    /// 多次元配列（要素は最後の次元が最も速く変わる順）
    Matrix {
        dimensions: Vec<u32>,
        items: Vec<Value>,
    },
}

/// 値の次元
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Rank {
    Scalar,
    Array,
    Matrix,
}

impl TypeLayout {
    /// エラーに出す型の名前
    fn name(&self) -> &str {
        match self {
            TypeLayout::Scalar { type_name } => type_name,
            TypeLayout::Enum(layout) => &layout.name,
            TypeLayout::Structure(layout) => &layout.name,
        }
    }

    /// Variant に入れるときの組み込み型（列挙型は Int32。Structure は ExtensionObject なので無し）
    fn variant_type(&self) -> Option<&'static str> {
        match self {
            TypeLayout::Scalar { type_name } => Some(type_name),
            TypeLayout::Enum(_) => Some("Int32"),
            TypeLayout::Structure(_) => None,
        }
    }

    /// 配列の要素の名前と XML 名前空間
    fn item_element(&self) -> (&str, &str) {
        match self {
            TypeLayout::Scalar { type_name } => (type_name, TYPES_NAMESPACE),
            TypeLayout::Enum(layout) => (&layout.name, &layout.namespace),
            TypeLayout::Structure(layout) => (&layout.name, &layout.namespace),
        }
    }

    fn unsupported(&self) -> VariantError {
        VariantError::UnsupportedType(self.name().to_string())
    }
}

impl EnumLayout {
    /// 数値の文字列（Structure の中では `名前_数値` も）を、列挙型にある値として読む
    fn parse(&self, text: &str) -> Option<i32> {
        let text = text.trim();
        let number = text.rsplit_once('_').map_or(text, |(_, number)| number);
        let value = number.parse().ok()?;
        self.choices
            .iter()
            .any(|choice| choice.value == value)
            .then_some(value)
    }

    /// 列挙型にある値の数値。無ければ `InvalidValue`
    fn value(&self, text: &str) -> Result<i32, VariantError> {
        text.trim()
            .parse()
            .ok()
            .and_then(|value: i32| self.parse(&value.to_string()))
            .ok_or_else(|| VariantError::InvalidValue {
                type_name: self.name.clone(),
                value: text.into(),
            })
    }

    /// Structure の中での書き方（`名前_数値`）
    fn symbol(&self, value: i32) -> String {
        let name = self
            .choices
            .iter()
            .find(|choice| choice.value == value)
            .map_or("", |choice| choice.name.as_str());
        format!("{name}_{value}")
    }
}

/// Variant の値の XML を `layout` の値として読む。読めない内容を含むなら `None`
pub fn read_value(raw: &str, layout: &TypeLayout) -> Option<(Rank, Value)> {
    let root = parse_element(raw)?;
    match (layout, root.name.as_str()) {
        (TypeLayout::Structure(structure), "ExtensionObject") => {
            Some((Rank::Scalar, read_extension_object(&root, structure)?))
        }
        (TypeLayout::Structure(structure), "ListOfExtensionObject") if root.text.is_empty() => {
            let items = root
                .children
                .iter()
                .map(|item| {
                    (item.name == "ExtensionObject")
                        .then(|| read_extension_object(item, structure))
                        .flatten()
                })
                .collect::<Option<Vec<_>>>()?;
            Some((Rank::Array, Value::Array { items }))
        }
        (_, "Matrix") => read_matrix(&root, layout).map(|value| (Rank::Matrix, value)),
        (_, name) => {
            let variant = layout.variant_type()?;
            if name == variant {
                return Some((Rank::Scalar, read_variant(&root, layout)?));
            }
            if name.strip_prefix("ListOf") != Some(variant) || !root.text.is_empty() {
                return None;
            }
            let items = root
                .children
                .iter()
                .map(|item| read_variant(item, layout))
                .collect::<Option<Vec<_>>>()?;
            Some((Rank::Array, Value::Array { items }))
        }
    }
}

/// Variant に入った組み込み型（列挙型は Int32）の要素 1 つ
fn read_variant(element: &XmlElement, layout: &TypeLayout) -> Option<Value> {
    if Some(element.name.as_str()) != layout.variant_type() || !element.children.is_empty() {
        return None;
    }
    let text = match layout {
        TypeLayout::Enum(choices) => choices.parse(&element.text)?.to_string(),
        _ => element.text.clone(),
    };
    Some(Value::Scalar { text })
}

/// `Matrix`（`Dimensions` と、平らに並べた `Elements`）
fn read_matrix(root: &XmlElement, layout: &TypeLayout) -> Option<Value> {
    let [dimensions, elements] = root.children.as_slice() else {
        return None;
    };
    if dimensions.name != "Dimensions" || elements.name != "Elements" {
        return None;
    }
    let dimensions = dimensions
        .children
        .iter()
        .map(|d| (d.name == "Int32").then(|| d.text.parse().ok()).flatten())
        .collect::<Option<Vec<u32>>>()?;
    let items = elements
        .children
        .iter()
        .map(|item| read_variant(item, layout))
        .collect::<Option<Vec<_>>>()?;
    fits(&dimensions, items.len()).then_some(Value::Matrix { dimensions, items })
}

/// 次元の長さの積が要素の数と同じか
fn fits(dimensions: &[u32], count: usize) -> bool {
    !dimensions.is_empty()
        && dimensions
            .iter()
            .try_fold(1usize, |n, d| n.checked_mul(usize::try_from(*d).ok()?))
            == Some(count)
}

/// `ExtensionObject`（`TypeId` と、Structure 1 つを入れた `Body`）
fn read_extension_object(root: &XmlElement, layout: &StructureLayout) -> Option<Value> {
    if !root.text.is_empty() {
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
    read_structure(object, layout)
}

/// Structure のフィールドを子要素として持つ要素。無いフィールドは省略（省略できなければ初期値）
fn read_structure(element: &XmlElement, layout: &StructureLayout) -> Option<Value> {
    if !element.text.is_empty() {
        return None;
    }
    for child in &element.children {
        let known = if child.name == "EncodingMask" {
            child.text.parse::<u32>().is_ok() && child.children.is_empty()
        } else {
            layout.fields.iter().any(|f| f.name == child.name)
        };
        if !known {
            return None;
        }
    }
    let fields = layout
        .fields
        .iter()
        .map(|field| {
            let mut found = element.children.iter().filter(|c| c.name == field.name);
            let value = match (found.next(), field.optional) {
                (None, true) => None,
                (None, false) => Some(default_value(field)),
                (Some(child), _) => Some(read_field(child, field)?),
            };
            found.next().is_none().then_some(value)
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Value::Structure { fields })
}

/// フィールドの要素の値
fn read_field(element: &XmlElement, field: &FieldLayout) -> Option<Value> {
    if !field.is_array {
        return read_single(element, &field.layout);
    }
    if !element.text.is_empty() {
        return None;
    }
    let (name, _) = field.layout.item_element();
    let items = element
        .children
        .iter()
        .map(|item| {
            (item.name == name)
                .then(|| read_single(item, &field.layout))
                .flatten()
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Value::Array { items })
}

/// Structure の中の、型が `layout` の値 1 つ（列挙型は `名前_数値`）
fn read_single(element: &XmlElement, layout: &TypeLayout) -> Option<Value> {
    match layout {
        TypeLayout::Structure(structure) => read_structure(element, structure),
        _ if !element.children.is_empty() => None,
        TypeLayout::Enum(choices) => Some(Value::Scalar {
            text: choices.parse(&element.text)?.to_string(),
        }),
        TypeLayout::Scalar { .. } => Some(Value::Scalar {
            text: element.text.clone(),
        }),
    }
}

/// `layout` の値として Variant の XML を作る。
/// 値の形が型と合わなければ `UnsupportedType`、値が型に合わなければ `InvalidValue`
pub fn write_value(layout: &TypeLayout, value: &Value) -> Result<String, VariantError> {
    let mut out = String::new();
    match (layout, value) {
        (TypeLayout::Structure(structure), Value::Structure { .. }) => {
            write_extension_object(&mut out, structure, value, "")?;
        }
        (TypeLayout::Structure(structure), Value::Array { items }) => {
            element(
                &mut out,
                "ListOfExtensionObject",
                TYPES_NAMESPACE,
                "",
                |out, ns| {
                    items
                        .iter()
                        .try_for_each(|item| write_extension_object(out, structure, item, ns))
                },
            )?;
        }
        (TypeLayout::Structure(_), _) => return Err(layout.unsupported()),
        (_, Value::Scalar { text }) => {
            let variant = layout.variant_type().ok_or_else(|| layout.unsupported())?;
            element(&mut out, variant, TYPES_NAMESPACE, "", |out, _| {
                out.push_str(&variant_content(layout, text)?);
                Ok(())
            })?;
        }
        (_, Value::Array { items }) => {
            let variant = layout.variant_type().ok_or_else(|| layout.unsupported())?;
            let name = format!("ListOf{variant}");
            element(&mut out, &name, TYPES_NAMESPACE, "", |out, ns| {
                write_variants(out, layout, variant, items, ns)
            })?;
        }
        (_, Value::Matrix { dimensions, items }) => {
            let variant = layout.variant_type().ok_or_else(|| layout.unsupported())?;
            if !fits(dimensions, items.len()) {
                return Err(layout.unsupported());
            }
            element(&mut out, "Matrix", TYPES_NAMESPACE, "", |out, ns| {
                element(out, "Dimensions", ns, ns, |out, _| {
                    for d in dimensions {
                        out.push_str(&format!("<Int32>{d}</Int32>"));
                    }
                    Ok(())
                })?;
                element(out, "Elements", ns, ns, |out, ns| {
                    write_variants(out, layout, variant, items, ns)
                })
            })?;
        }
        (_, Value::Structure { .. }) => return Err(layout.unsupported()),
    }
    Ok(out)
}

/// 組み込み型（列挙型は Int32）の要素の並び
fn write_variants(
    out: &mut String,
    layout: &TypeLayout,
    variant: &str,
    items: &[Value],
    ns: &str,
) -> Result<(), VariantError> {
    items.iter().try_for_each(|item| {
        let Value::Scalar { text } = item else {
            return Err(layout.unsupported());
        };
        let content = variant_content(layout, text)?;
        element(out, variant, ns, ns, |out, _| {
            out.push_str(&content);
            Ok(())
        })
    })
}

/// Variant に入れる組み込み型の要素の中身（列挙型は数値）
fn variant_content(layout: &TypeLayout, text: &str) -> Result<String, VariantError> {
    match layout {
        TypeLayout::Enum(choices) => Ok(choices.value(text)?.to_string()),
        _ => scalar_content(layout.variant_type().unwrap_or_default(), text),
    }
}

fn write_extension_object(
    out: &mut String,
    layout: &StructureLayout,
    value: &Value,
    context: &str,
) -> Result<(), VariantError> {
    element(
        out,
        "ExtensionObject",
        TYPES_NAMESPACE,
        context,
        |out, ns| {
            out.push_str(&format!(
                "<TypeId><Identifier>{}</Identifier></TypeId>",
                escape(&layout.type_id)
            ));
            element(out, "Body", ns, ns, |out, ns| {
                element(out, &layout.name, &layout.namespace, ns, |out, ns| {
                    write_fields(out, layout, value, ns)
                })
            })
        },
    )
}

/// Structure のフィールドの要素（省略できるフィールドがあれば、先頭に `EncodingMask`）
fn write_fields(
    out: &mut String,
    layout: &StructureLayout,
    value: &Value,
    context: &str,
) -> Result<(), VariantError> {
    let unsupported = || VariantError::UnsupportedType(layout.name.clone());
    let Value::Structure { fields } = value else {
        return Err(unsupported());
    };
    if fields.len() != layout.fields.len() {
        return Err(unsupported());
    }
    let ns = layout.namespace.as_str();
    if layout.fields.iter().any(|f| f.optional) {
        let mask = layout
            .fields
            .iter()
            .zip(fields)
            .filter(|(field, _)| field.optional)
            .enumerate()
            .filter(|(_, (_, value))| value.is_some())
            .fold(0u32, |mask, (bit, _)| {
                mask | 1u32.checked_shl(bit as u32).unwrap_or(0)
            });
        element(out, "EncodingMask", ns, context, |out, _| {
            out.push_str(&mask.to_string());
            Ok(())
        })?;
    }
    for (field, value) in layout.fields.iter().zip(fields) {
        match value {
            None if field.optional => {}
            None => return Err(unsupported()),
            Some(value) => {
                let ns = field.namespace.as_deref().unwrap_or(ns);
                element(out, &field.name, ns, context, |out, ns| {
                    write_field(out, field, value, ns)
                })?;
            }
        }
    }
    Ok(())
}

/// フィールドの要素の中身
fn write_field(
    out: &mut String,
    field: &FieldLayout,
    value: &Value,
    context: &str,
) -> Result<(), VariantError> {
    if !field.is_array {
        return write_single(out, &field.layout, value, context);
    }
    let Value::Array { items } = value else {
        return Err(field.layout.unsupported());
    };
    let (name, ns) = field.layout.item_element();
    items.iter().try_for_each(|item| {
        element(out, name, ns, context, |out, ns| {
            write_single(out, &field.layout, item, ns)
        })
    })
}

/// Structure の中の、型が `layout` の値 1 つの中身
fn write_single(
    out: &mut String,
    layout: &TypeLayout,
    value: &Value,
    context: &str,
) -> Result<(), VariantError> {
    match (layout, value) {
        (TypeLayout::Structure(structure), _) => write_fields(out, structure, value, context),
        (TypeLayout::Enum(choices), Value::Scalar { text }) => {
            out.push_str(&escape(&choices.symbol(choices.value(text)?)));
            Ok(())
        }
        (TypeLayout::Scalar { type_name }, Value::Scalar { text }) => {
            out.push_str(&scalar_content(type_name, text)?);
            Ok(())
        }
        _ => Err(layout.unsupported()),
    }
}

/// 要素を書く。名前空間 `ns` がまわりの既定の名前空間 `context` と違えば `xmlns` を付ける。
/// 中身は `ns` を既定の名前空間として書く。中身が無ければ空要素にする
fn element(
    out: &mut String,
    name: &str,
    ns: &str,
    context: &str,
    content: impl FnOnce(&mut String, &str) -> Result<(), VariantError>,
) -> Result<(), VariantError> {
    out.push('<');
    out.push_str(name);
    if ns != context {
        out.push_str(&format!(" xmlns=\"{}\"", escape(ns)));
    }
    let open = out.len();
    out.push('>');
    content(out, ns)?;
    if out.len() == open + 1 {
        out.truncate(open);
        out.push_str("/>");
    } else {
        out.push_str(&format!("</{name}>"));
    }
    Ok(())
}

/// フィールドの初期値（配列は空、列挙型は最初の値、Structure は省略できないフィールドの初期値）
pub fn default_value(field: &FieldLayout) -> Value {
    if field.is_array {
        return Value::Array { items: Vec::new() };
    }
    match &field.layout {
        TypeLayout::Scalar { .. } => Value::Scalar {
            text: String::new(),
        },
        TypeLayout::Enum(choices) => Value::Scalar {
            text: choices
                .choices
                .first()
                .map(|choice| choice.value.to_string())
                .unwrap_or_default(),
        },
        TypeLayout::Structure(structure) => Value::Structure {
            fields: structure
                .fields
                .iter()
                .map(|f| (!f.optional).then(|| default_value(f)))
                .collect(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: &str = TYPES_NAMESPACE;

    fn scalar(type_name: &'static str) -> TypeLayout {
        TypeLayout::Scalar { type_name }
    }

    fn mode() -> TypeLayout {
        TypeLayout::Enum(EnumLayout {
            name: "Mode".into(),
            namespace: "urn:a".into(),
            choices: vec![
                EnumChoice {
                    name: "Manual".into(),
                    value: 0,
                },
                EnumChoice {
                    name: "Auto".into(),
                    value: 1,
                },
            ],
        })
    }

    fn field(name: &str, layout: TypeLayout) -> FieldLayout {
        FieldLayout {
            name: name.into(),
            optional: false,
            is_array: false,
            namespace: None,
            layout,
        }
    }

    fn inner() -> StructureLayout {
        StructureLayout {
            type_id: "ns=2;i=5".into(),
            name: "Inner".into(),
            namespace: "urn:b".into(),
            fields: vec![field("A", scalar("Int32")), field("B", scalar("String"))],
        }
    }

    fn outer() -> StructureLayout {
        StructureLayout {
            type_id: "ns=1;i=7".into(),
            name: "Outer".into(),
            namespace: "urn:a".into(),
            fields: vec![
                field("Inner", TypeLayout::Structure(inner())),
                FieldLayout {
                    optional: true,
                    ..field("Note", scalar("String"))
                },
                FieldLayout {
                    optional: true,
                    is_array: true,
                    ..field("Tags", scalar("Int32"))
                },
                FieldLayout {
                    is_array: true,
                    ..field("Modes", mode())
                },
            ],
        }
    }

    fn text(text: &str) -> Value {
        Value::Scalar { text: text.into() }
    }

    fn array(items: Vec<Value>) -> Value {
        Value::Array { items }
    }

    fn structure(fields: Vec<Option<Value>>) -> Value {
        Value::Structure { fields }
    }

    fn inner_value(a: &str, b: &str) -> Value {
        structure(vec![Some(text(a)), Some(text(b))])
    }

    fn outer_value() -> Value {
        structure(vec![
            Some(inner_value("1", "x")),
            Some(text("hi")),
            None,
            Some(array(vec![text("1"), text("0")])),
        ])
    }

    fn extension_object(type_id: &str, body: &str) -> String {
        format!(
            "<ExtensionObject xmlns=\"{T}\"><TypeId><Identifier>{type_id}</Identifier></TypeId>\
             <Body>{body}</Body></ExtensionObject>"
        )
    }

    const OUTER_XML: &str = "<Outer xmlns=\"urn:a\"><EncodingMask>1</EncodingMask>\
         <Inner><A xmlns=\"urn:b\">1</A><B xmlns=\"urn:b\">x</B></Inner><Note>hi</Note>\
         <Modes><Mode>Auto_1</Mode><Mode>Manual_0</Mode></Modes></Outer>";

    #[test]
    fn writes_nested_structures_with_their_namespaces_and_an_encoding_mask() {
        let layout = TypeLayout::Structure(outer());
        assert_eq!(
            write_value(&layout, &outer_value()).unwrap(),
            extension_object("ns=1;i=7", OUTER_XML)
        );
        // 省略できるフィールドを含めると、その順番のビットが立つ
        let mut value = outer_value();
        let Value::Structure { fields } = &mut value else {
            unreachable!()
        };
        fields[2] = Some(array(vec![text("3")]));
        let xml = write_value(&layout, &value).unwrap();
        assert!(xml.contains("<EncodingMask>3</EncodingMask>"), "{xml}");
        assert!(
            xml.contains(&format!("<Tags><Int32 xmlns=\"{T}\">3</Int32></Tags>")),
            "{xml}"
        );
    }

    #[test]
    fn reads_nested_structures_optional_fields_and_enum_names() {
        let layout = TypeLayout::Structure(outer());
        let raw = extension_object("ns=1;i=7", OUTER_XML);
        assert_eq!(
            read_value(&raw, &layout),
            Some((Rank::Scalar, outer_value()))
        );
        // 列挙型は数値だけでも読む。EncodingMask が無くても、ある要素から読む
        let raw = extension_object(
            "ns=1;i=7",
            "<Outer><Inner><A>2</A><B>y</B></Inner><Modes><Mode>1</Mode></Modes></Outer>",
        );
        assert_eq!(
            read_value(&raw, &layout),
            Some((
                Rank::Scalar,
                structure(vec![
                    Some(inner_value("2", "y")),
                    None,
                    None,
                    Some(array(vec![text("1")])),
                ])
            ))
        );
    }

    #[test]
    fn does_not_read_what_does_not_fit_the_layout() {
        let layout = TypeLayout::Structure(outer());
        for body in [
            // 列挙型に無い値
            "<Outer><Inner><A>1</A><B>x</B></Inner><Modes><Mode>Off_9</Mode></Modes></Outer>",
            // 未知のフィールド
            "<Outer><Inner><A>1</A><B>x</B></Inner><Other>1</Other></Outer>",
            // 同じフィールドが 2 つ
            "<Outer><Note>a</Note><Note>b</Note></Outer>",
            // スカラーのフィールドに子要素
            "<Outer><Note><X>1</X></Note></Outer>",
            // 読めない EncodingMask
            "<Outer><EncodingMask>x</EncodingMask></Outer>",
        ] {
            assert_eq!(
                read_value(&extension_object("ns=1;i=7", body), &layout),
                None,
                "{body}"
            );
        }
        assert_eq!(read_value("<Int32>1</Int32>", &layout), None);
        assert_eq!(read_value("<Broken>", &layout), None);
    }

    #[test]
    fn fills_in_missing_fields_that_cannot_be_omitted() {
        let layout = TypeLayout::Structure(outer());
        let raw = extension_object("ns=1;i=7", "<Outer/>");
        assert_eq!(
            read_value(&raw, &layout),
            Some((
                Rank::Scalar,
                structure(vec![
                    Some(inner_value("", "")),
                    None,
                    None,
                    Some(array(vec![])),
                ])
            ))
        );
        assert_eq!(
            default_value(&field("Outer", TypeLayout::Structure(outer()))),
            structure(vec![
                Some(inner_value("", "")),
                None,
                None,
                Some(array(vec![]))
            ])
        );
        assert_eq!(default_value(&field("M", mode())), text("0"));
        assert_eq!(
            default_value(&FieldLayout {
                is_array: true,
                ..field("M", mode())
            }),
            array(vec![])
        );
    }

    #[test]
    fn reads_and_writes_arrays_of_structures() {
        let layout = TypeLayout::Structure(inner());
        let value = array(vec![inner_value("1", "x"), inner_value("2", "y")]);
        let item = |a: &str, b: &str| {
            format!(
                "<ExtensionObject><TypeId><Identifier>ns=2;i=5</Identifier></TypeId>\
                 <Body><Inner xmlns=\"urn:b\"><A>{a}</A><B>{b}</B></Inner></Body></ExtensionObject>"
            )
        };
        let xml = format!(
            "<ListOfExtensionObject xmlns=\"{T}\">{}{}</ListOfExtensionObject>",
            item("1", "x"),
            item("2", "y")
        );
        assert_eq!(write_value(&layout, &value).unwrap(), xml);
        assert_eq!(read_value(&xml, &layout), Some((Rank::Array, value)));
        assert_eq!(
            write_value(&layout, &array(vec![])).unwrap(),
            format!("<ListOfExtensionObject xmlns=\"{T}\"/>")
        );
    }

    #[test]
    fn writes_enums_as_int32_outside_structures() {
        assert_eq!(
            write_value(&mode(), &text("1")).unwrap(),
            format!("<Int32 xmlns=\"{T}\">1</Int32>")
        );
        assert_eq!(
            write_value(&mode(), &array(vec![text("0"), text("1")])).unwrap(),
            format!("<ListOfInt32 xmlns=\"{T}\"><Int32>0</Int32><Int32>1</Int32></ListOfInt32>")
        );
        assert_eq!(
            read_value("<Int32>1</Int32>", &mode()),
            Some((Rank::Scalar, text("1")))
        );
        assert_eq!(
            read_value("<ListOfInt32><Int32>0</Int32></ListOfInt32>", &mode()),
            Some((Rank::Array, array(vec![text("0")])))
        );
        assert_eq!(read_value("<Int32>9</Int32>", &mode()), None);
    }

    #[test]
    fn reads_and_writes_matrices() {
        let value = Value::Matrix {
            dimensions: vec![2, 2],
            items: ["1", "2", "3", "4"].map(text).to_vec(),
        };
        let xml = format!(
            "<Matrix xmlns=\"{T}\"><Dimensions><Int32>2</Int32><Int32>2</Int32></Dimensions>\
             <Elements><Int32>1</Int32><Int32>2</Int32><Int32>3</Int32><Int32>4</Int32></Elements>\
             </Matrix>"
        );
        assert_eq!(write_value(&scalar("Int32"), &value).unwrap(), xml);
        assert_eq!(
            read_value(&xml, &scalar("Int32")),
            Some((Rank::Matrix, value))
        );
        // 列挙型の多次元配列は Int32 の要素で書く
        let modes = Value::Matrix {
            dimensions: vec![1, 2],
            items: vec![text("1"), text("0")],
        };
        let raw = write_value(&mode(), &modes).unwrap();
        assert_eq!(read_value(&raw, &mode()), Some((Rank::Matrix, modes)));
        // 要素の数が次元と合わない
        let broken = xml.replace("<Int32>4</Int32>", "");
        assert_eq!(read_value(&broken, &scalar("Int32")), None);
        let wrong = Value::Matrix {
            dimensions: vec![3, 2],
            items: vec![text("1")],
        };
        assert_eq!(
            write_value(&scalar("Int32"), &wrong),
            Err(VariantError::UnsupportedType("Int32".into()))
        );
    }

    #[test]
    fn rejects_values_that_do_not_fit() {
        let layout = TypeLayout::Structure(outer());
        let unsupported = Err(VariantError::UnsupportedType("Outer".into()));
        // 省略できないフィールドが無い
        let mut missing = outer_value();
        let Value::Structure { fields } = &mut missing else {
            unreachable!()
        };
        fields[0] = None;
        assert_eq!(write_value(&layout, &missing), unsupported);
        // フィールドの数が合わない・形が違う
        assert_eq!(write_value(&layout, &structure(vec![])), unsupported);
        assert_eq!(write_value(&layout, &text("1")), unsupported);
        assert_eq!(
            write_value(&scalar("Int32"), &structure(vec![])),
            Err(VariantError::UnsupportedType("Int32".into()))
        );
        // 列挙型に無い値・型に合わない値
        assert_eq!(
            write_value(&mode(), &text("7")),
            Err(VariantError::InvalidValue {
                type_name: "Mode".into(),
                value: "7".into()
            })
        );
        let mut bad = outer_value();
        let Value::Structure { fields } = &mut bad else {
            unreachable!()
        };
        fields[0] = Some(inner_value("x", "y"));
        assert_eq!(
            write_value(&layout, &bad),
            Err(VariantError::InvalidValue {
                type_name: "Int32".into(),
                value: "x".into()
            })
        );
    }

    #[test]
    fn serializes_for_the_frontend() {
        let json = serde_json::to_value(TypeLayout::Structure(outer())).unwrap();
        assert_eq!(json["kind"], "structure");
        assert_eq!(json["name"], "Outer");
        assert!(json.get("typeId").is_none() && json.get("namespace").is_none());
        assert_eq!(
            json["fields"][1],
            serde_json::json!({
                "name": "Note",
                "optional": true,
                "isArray": false,
                "layout": {"kind": "scalar", "typeName": "String"}
            })
        );
        assert_eq!(
            json["fields"][3]["layout"],
            serde_json::json!({
                "kind": "enum",
                "name": "Mode",
                "choices": [{"name": "Manual", "value": 0}, {"name": "Auto", "value": 1}]
            })
        );
        let value: Value = serde_json::from_value(serde_json::json!({
            "kind": "structure",
            "fields": [{"kind": "matrix", "dimensions": [1], "items": [{"kind": "scalar", "text": "1"}]}, null]
        }))
        .unwrap();
        assert_eq!(
            value,
            structure(vec![
                Some(Value::Matrix {
                    dimensions: vec![1],
                    items: vec![text("1")]
                }),
                None
            ])
        );
        assert_eq!(serde_json::to_value(Rank::Matrix).unwrap(), "matrix");
    }
}
