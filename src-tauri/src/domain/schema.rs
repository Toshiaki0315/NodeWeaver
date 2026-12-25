//! DataType の定義（構造体・共用体・列挙型・OptionSet）から、XML Schema（XSD）と JSON Schema を書き出す

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;

use quick_xml::escape::escape;
use serde_json::{json, Map, Value};

use super::csv_nodes::own_namespace;
use super::definition::{definition_kind, parent_definitions, DefinitionKind};
use super::instantiate::{supertype, Types};
use super::references::ReferenceLibrary;
use super::standard_ids::ns0;
use super::value::xml_namespace;
use super::{DataTypeField, Identifier, NodeId, NodeSet, UADataType, UANode};
use crate::xml::variant::TYPES_NAMESPACE;

/// 組み込み型（ns=0 の数値 NodeId, 型名）。Structure は ExtensionObject、BaseDataType は Variant で表す
const BUILT_IN_TYPES: [(u32, &str); 25] = [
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
    (14, "Guid"),
    (15, "ByteString"),
    (16, "XmlElement"),
    (17, "NodeId"),
    (18, "ExpandedNodeId"),
    (19, "StatusCode"),
    (20, "QualifiedName"),
    (21, "LocalizedText"),
    (22, "ExtensionObject"),
    (23, "DataValue"),
    (24, "Variant"),
    (25, "DiagnosticInfo"),
];

/// 組み込み型と同じように書く標準の DataType（ns=0 の数値 NodeId, 元の組み込み型の NodeId）
const STANDARD_SUBTYPES: [(u32, u32); 7] = [
    (26, 24),  // Number
    (27, 24),  // Integer
    (28, 24),  // UInteger
    (29, 6),   // Enumeration
    (290, 11), // Duration
    (294, 13), // UtcTime
    (295, 12), // LocaleId
];

/// フィールドの型
#[derive(Debug, Clone, PartialEq)]
enum FieldType<'a> {
    BuiltIn(&'static str),
    /// 書き出す DataType（名前と、要素の中身を持つ型か）
    Local(&'a str, bool),
    /// 型の分からない DataType（その NodeId）
    Unknown(String),
}

/// 書き出す DataType
struct Exported<'a> {
    node: &'a UADataType,
    kind: DefinitionKind,
    /// 整数型のサブタイプの OptionSet なら、その組み込み型
    integer_base: Option<&'static str>,
}

impl Exported<'_> {
    /// XML で null になれる（要素の中身を持つ）型か
    fn is_complex(&self) -> bool {
        match self.kind {
            DefinitionKind::Structure | DefinitionKind::Union => true,
            DefinitionKind::Enumeration => false,
            DefinitionKind::OptionSet => self.integer_base.is_none(),
        }
    }

    fn name(&self) -> &str {
        &self.node.base.browse_name.name
    }

    fn fields(&self) -> &[DataTypeField] {
        self.node
            .definition
            .as_ref()
            .map(|definition| definition.fields.as_slice())
            .unwrap_or_default()
    }
}

/// 構造体の書き方
struct StructureFields {
    /// 拡張する上位の型。無ければ、フィールドをすべて並べて書く
    parent: Option<NodeId>,
    fields: Vec<DataTypeField>,
    /// 先頭に `EncodingMask` を書くか（XML）
    encoding_mask: bool,
}

/// XML Schema での構造体の書き方。上位の型は `xs:extension` で拡張する。
/// ただし、上位の型に無い `EncodingMask` は上位のフィールドより前に置くので、並べて書く
fn xsd_structure(schema: &Schema<'_>, exported: &Exported<'_>) -> StructureFields {
    let own = exported.fields();
    let parents = schema.parents(exported);
    let has_optional = |fields: &[DataTypeField]| fields.iter().any(|field| field.is_optional);
    let inherited_mask = parents.iter().any(|(_, fields)| has_optional(fields));
    let encoding_mask = has_optional(own) && !inherited_mask;
    let refer = parents.last().filter(|(id, _)| {
        let own_namespace = |id: &NodeId| id.namespace_index == schema.namespace;
        let mask_comes_late = encoding_mask
            && parents.iter().any(|(_, fields)| !fields.is_empty())
            // ほかの名前空間の要素は並べて書けない
            && parents.iter().all(|(id, _)| own_namespace(id));
        !mask_comes_late && (schema.exports(id) || !own_namespace(id))
    });
    match refer {
        Some((id, _)) => StructureFields {
            parent: Some(id.clone()),
            fields: own.to_vec(),
            encoding_mask,
        },
        None => {
            let fields = all_fields(&parents, own);
            StructureFields {
                parent: None,
                encoding_mask: has_optional(&fields),
                fields,
            }
        }
    }
}

/// 上位の型のフィールドと、自分のフィールド
fn all_fields(
    parents: &[(NodeId, Vec<DataTypeField>)],
    own: &[DataTypeField],
) -> Vec<DataTypeField> {
    let inherited = parents.iter().flat_map(|(_, fields)| fields);
    inherited.chain(own).cloned().collect()
}

/// 書き出す範囲
struct Schema<'a> {
    set: &'a NodeSet,
    library: &'a ReferenceLibrary,
    namespace: u16,
    types: Vec<Exported<'a>>,
}

impl<'a> Schema<'a> {
    fn new(set: &'a NodeSet, library: &'a ReferenceLibrary) -> Self {
        Self {
            set,
            library,
            namespace: own_namespace(set),
            types: exported_types(set),
        }
    }

    fn types(&self) -> Types<'a> {
        Types {
            local: self.set,
            library: self.library,
        }
    }

    fn exports(&self, id: &NodeId) -> bool {
        self.types.iter().any(|t| t.node.base.node_id == *id)
    }

    /// 構造体の上位の型とそのフィールド（最も上位の型から）。ほかの種類の型なら空
    fn parents(&self, exported: &Exported<'_>) -> Vec<(NodeId, Vec<DataTypeField>)> {
        match exported.kind {
            DefinitionKind::Structure => {
                parent_definitions(&self.types(), &exported.node.base.node_id)
            }
            _ => Vec::new(),
        }
    }
}

/// OPC UA の XML エンコーディングでの、NodeSet 自身の DataType の XML Schema
pub fn xml_schema(set: &NodeSet, library: &ReferenceLibrary) -> String {
    let schema = Schema::new(set, library);
    let types = &schema.types;
    // 拡張した型の、ほかの名前空間（番号, XML 名前空間）
    let mut imported = BTreeMap::new();
    let mut out = String::new();
    for exported in types {
        let name = escape(exported.name()).into_owned();
        match exported.kind {
            DefinitionKind::Enumeration => {
                let _ = writeln!(out, "  <xs:simpleType name=\"{name}\">");
                out.push_str("    <xs:restriction base=\"xs:string\">\n");
                for field in exported.fields() {
                    let _ = writeln!(
                        out,
                        "      <xs:enumeration value=\"{}_{}\" />",
                        escape(&field.name),
                        field.value.unwrap_or_default()
                    );
                }
                out.push_str("    </xs:restriction>\n  </xs:simpleType>\n");
            }
            DefinitionKind::OptionSet => match exported.integer_base {
                Some(base) => {
                    let _ = writeln!(out, "  <xs:simpleType name=\"{name}\">");
                    let _ = writeln!(
                        out,
                        "    <xs:restriction base=\"{}\" />",
                        xsd_built_in(base).0
                    );
                    out.push_str("  </xs:simpleType>\n");
                }
                None => {
                    let _ = writeln!(out, "  <xs:complexType name=\"{name}\">");
                    out.push_str(
                        "    <xs:complexContent mixed=\"false\">\n\
                         \x20     <xs:extension base=\"ua:OptionSet\" />\n\
                         \x20   </xs:complexContent>\n  </xs:complexType>\n",
                    );
                }
            },
            DefinitionKind::Union => {
                let _ = writeln!(out, "  <xs:complexType name=\"{name}\">");
                out.push_str(
                    "    <xs:sequence>\n\
                     \x20     <xs:element name=\"SwitchField\" type=\"xs:unsignedInt\" minOccurs=\"0\" />\n\
                     \x20     <xs:choice>\n",
                );
                for field in exported.fields() {
                    for line in xsd_field(set, types, field).lines() {
                        let _ = writeln!(out, "  {line}");
                    }
                }
                out.push_str("      </xs:choice>\n    </xs:sequence>\n  </xs:complexType>\n");
            }
            DefinitionKind::Structure => {
                let structure = xsd_structure(&schema, exported);
                let mut sequence = String::from("    <xs:sequence>\n");
                if structure.encoding_mask {
                    sequence.push_str(
                        "      <xs:element name=\"EncodingMask\" type=\"xs:unsignedInt\" />\n",
                    );
                }
                for field in &structure.fields {
                    sequence.push_str(&xsd_field(set, types, field));
                }
                sequence.push_str("    </xs:sequence>\n");
                let _ = writeln!(out, "  <xs:complexType name=\"{name}\">");
                match structure.parent {
                    None => out.push_str(&sequence),
                    Some(parent) => {
                        let base = xsd_parent(&schema, &parent, &mut imported);
                        let _ = writeln!(
                            out,
                            "    <xs:complexContent mixed=\"false\">\n      <xs:extension base=\"{}\">",
                            escape(&base)
                        );
                        for line in sequence.lines() {
                            let _ = writeln!(out, "    {line}");
                        }
                        out.push_str("      </xs:extension>\n    </xs:complexContent>\n");
                    }
                }
                out.push_str("  </xs:complexType>\n");
            }
        }
        let item_nillable = if exported.is_complex() {
            " nillable=\"true\""
        } else {
            ""
        };
        let _ = write!(
            out,
            "  <xs:element name=\"{name}\" type=\"tns:{name}\" />\n\
             \x20 <xs:complexType name=\"ListOf{name}\">\n\
             \x20   <xs:sequence>\n\
             \x20     <xs:element name=\"{name}\" type=\"tns:{name}\" minOccurs=\"0\" maxOccurs=\"unbounded\"{item_nillable} />\n\
             \x20   </xs:sequence>\n\
             \x20 </xs:complexType>\n\
             \x20 <xs:element name=\"ListOf{name}\" type=\"tns:ListOf{name}\" nillable=\"true\" />\n"
        );
    }
    let uri = escape(namespace_uri(set)).into_owned();
    let mut namespaces = String::new();
    let mut imports = format!("  <xs:import namespace=\"{TYPES_NAMESPACE}\" />\n");
    for (index, namespace) in &imported {
        let namespace = escape(namespace);
        let _ = write!(namespaces, " xmlns:ns{index}=\"{namespace}\"");
        let _ = writeln!(imports, "  <xs:import namespace=\"{namespace}\" />");
    }
    crate::xml::without_forbidden_chars(format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
         <xs:schema xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:ua=\"{TYPES_NAMESPACE}\" \
         xmlns:tns=\"{uri}\"{namespaces} targetNamespace=\"{uri}\" elementFormDefault=\"qualified\">\n\
         {imports}{out}</xs:schema>\n"
    ))
}

/// 拡張する上位の型の名前。ほかの名前空間の型なら、その XML 名前空間を `imported` に加える
fn xsd_parent(
    schema: &Schema<'_>,
    parent: &NodeId,
    imported: &mut BTreeMap<u16, String>,
) -> String {
    let types = schema.types();
    let Some((source, node)) = types.find(parent) else {
        return "ua:ExtensionObject".into();
    };
    let name = &node.base().browse_name.name;
    match parent.namespace_index {
        0 => format!("ua:{name}"),
        index if index == schema.namespace => format!("tns:{name}"),
        index => {
            let uri = schema.set.namespace_uri_text(index);
            imported.insert(index, xml_namespace(source.set, &uri));
            format!("ns{index}:{name}")
        }
    }
}

/// OPC UA の JSON エンコーディングでの、NodeSet 自身の DataType の JSON Schema
pub fn json_schema(set: &NodeSet, library: &ReferenceLibrary) -> String {
    let schema = Schema::new(set, library);
    let types = &schema.types;
    let mut defs = Map::new();
    for exported in types {
        let definition = match exported.kind {
            DefinitionKind::Enumeration => {
                let values: Vec<Value> = exported
                    .fields()
                    .iter()
                    .map(|field| {
                        let mut value = json!({
                            "const": field.value.unwrap_or_default(),
                            "title": field.name,
                        });
                        add_description(&mut value, field);
                        value
                    })
                    .collect();
                json!({ "type": "integer", "oneOf": values })
            }
            DefinitionKind::OptionSet => match exported.integer_base {
                Some(base) => json_built_in(base),
                None => json!({
                    "type": "object",
                    "properties": {
                        "Value": json_built_in("ByteString"),
                        "ValidBits": json_built_in("ByteString"),
                    }
                }),
            },
            DefinitionKind::Structure | DefinitionKind::Union => {
                let mut properties = Map::new();
                if exported.kind == DefinitionKind::Union {
                    properties.insert(
                        "SwitchField".into(),
                        json!({ "type": "integer", "minimum": 0 }),
                    );
                }
                // 書き出す上位の型は参照し、書き出さない型のフィールドは並べて書く
                let parents = schema.parents(exported);
                let parent = parents
                    .last()
                    .and_then(|(id, _)| types.iter().find(|t| t.node.base.node_id == *id));
                let fields = match parent {
                    Some(_) => exported.fields().to_vec(),
                    None => all_fields(&parents, exported.fields()),
                };
                for field in &fields {
                    properties.insert(field.name.clone(), json_field(set, types, field));
                }
                let mut object = json!({ "type": "object" });
                if let Some(parent) = parent {
                    object["allOf"] = json!([{ "$ref": format!("#/$defs/{}", parent.name()) }]);
                }
                object["properties"] = Value::Object(properties);
                object
            }
        };
        defs.insert(exported.name().to_string(), definition);
    }
    let uri = namespace_uri(set);
    let schema = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": uri,
        "title": uri,
        "$defs": defs,
    });
    serde_json::to_string_pretty(&schema).unwrap_or_default() + "\n"
}

/// NodeSet 自身の名前空間の、定義を持つ DataType（NodeSet の順）
fn exported_types(set: &NodeSet) -> Vec<Exported<'_>> {
    let namespace = own_namespace(set);
    set.nodes
        .iter()
        .filter_map(|node| match node {
            UANode::DataType(data_type)
                if data_type.definition.is_some()
                    && data_type.base.node_id.namespace_index == namespace =>
            {
                definition_kind(set, &data_type.base.node_id).map(|kind| Exported {
                    node: data_type,
                    kind,
                    integer_base: match kind {
                        DefinitionKind::OptionSet => integer_base(set, &data_type.base.node_id),
                        _ => None,
                    },
                })
            }
            _ => None,
        })
        .collect()
}

fn namespace_uri(set: &NodeSet) -> &str {
    set.namespace_uri(own_namespace(set)).unwrap_or_default()
}

/// フィールドの DataType（Alias 名・NodeId・組み込み型の名前）が表す型
fn field_type<'a>(set: &NodeSet, types: &[Exported<'a>], data_type: &str) -> FieldType<'a> {
    let resolved = set.resolve_node_id(data_type).ok().or_else(|| {
        BUILT_IN_TYPES
            .iter()
            .find(|(_, name)| *name == data_type.trim())
            .map(|(id, _)| ns0(*id))
    });
    match resolved {
        Some(id) => type_of(set, types, id),
        None => FieldType::Unknown(data_type.trim().to_string()),
    }
}

/// DataType の NodeId が表す型。定義の無い DataType は上位の型をたどる
fn type_of<'a>(set: &NodeSet, types: &[Exported<'a>], id: NodeId) -> FieldType<'a> {
    let unknown = FieldType::Unknown(id.to_string());
    let mut visited = HashSet::new();
    let mut current = id;
    while visited.insert(current.clone()) {
        if let NodeId {
            namespace_index: 0,
            identifier: Identifier::Numeric(number),
        } = current
        {
            let number = STANDARD_SUBTYPES
                .iter()
                .find(|(subtype, _)| *subtype == number)
                .map_or(number, |(_, base)| *base);
            if let Some((_, name)) = BUILT_IN_TYPES.iter().find(|(id, _)| *id == number) {
                return FieldType::BuiltIn(name);
            }
        }
        if let Some(exported) = types.iter().find(|t| t.node.base.node_id == current) {
            return FieldType::Local(&exported.node.base.browse_name.name, exported.is_complex());
        }
        match supertype(set, &current) {
            Some(parent) => current = parent,
            None => break,
        }
    }
    unknown
}

/// 上位の型をたどって整数の組み込み型に行き着けば、その型
fn integer_base(set: &NodeSet, data_type: &NodeId) -> Option<&'static str> {
    let parent = supertype(set, data_type)?;
    match type_of(set, &[], parent) {
        FieldType::BuiltIn(base) if is_integer(base) => Some(base),
        _ => None,
    }
}

fn is_integer(name: &str) -> bool {
    matches!(
        name,
        "SByte" | "Byte" | "Int16" | "UInt16" | "Int32" | "UInt32" | "Int64" | "UInt64"
    )
}

fn is_array(field: &DataTypeField) -> bool {
    field.value_rank >= 0
}

/// 組み込み型の XML Schema の型と、null になれるか
fn xsd_built_in(name: &str) -> (String, bool) {
    let simple = match name {
        "Boolean" => "xs:boolean",
        "SByte" => "xs:byte",
        "Byte" => "xs:unsignedByte",
        "Int16" => "xs:short",
        "UInt16" => "xs:unsignedShort",
        "Int32" => "xs:int",
        "UInt32" => "xs:unsignedInt",
        "Int64" => "xs:long",
        "UInt64" => "xs:unsignedLong",
        "Float" => "xs:float",
        "Double" => "xs:double",
        "DateTime" => "xs:dateTime",
        "String" => return ("xs:string".into(), true),
        "ByteString" => return ("xs:base64Binary".into(), true),
        _ => return (format!("ua:{name}"), true),
    };
    (simple.into(), false)
}

/// 構造体のフィールドの要素
fn xsd_field(set: &NodeSet, types: &[Exported<'_>], field: &DataTypeField) -> String {
    let name = escape(&field.name);
    let (type_name, nillable) = match (field_type(set, types, &field.data_type), is_array(field)) {
        // Types.xsd に XmlElement という型は無く、任意の XML を持つ要素として書く
        (FieldType::BuiltIn("XmlElement"), false) => {
            return format!(
                "      <xs:element name=\"{name}\" minOccurs=\"0\" nillable=\"true\">\n\
                 \x20       <xs:complexType>\n\
                 \x20         <xs:sequence>\n\
                 \x20           <xs:any minOccurs=\"0\" processContents=\"lax\" />\n\
                 \x20         </xs:sequence>\n\
                 \x20       </xs:complexType>\n\
                 \x20     </xs:element>\n"
            );
        }
        (FieldType::BuiltIn(name), false) => xsd_built_in(name),
        (FieldType::BuiltIn(name), true) => (format!("ua:ListOf{name}"), true),
        (FieldType::Local(name, complex), false) => (format!("tns:{name}"), complex),
        (FieldType::Local(name, _), true) => (format!("tns:ListOf{name}"), true),
        (FieldType::Unknown(_), false) => ("xs:anyType".into(), true),
        (FieldType::Unknown(_), true) => ("ua:ListOfVariant".into(), true),
    };
    format!(
        "      <xs:element name=\"{name}\" type=\"{}\" minOccurs=\"0\"{} />\n",
        escape(&type_name),
        if nillable { " nillable=\"true\"" } else { "" }
    )
}

/// 組み込み型の JSON Schema（64 ビット整数は文字列で書く）
fn json_built_in(name: &str) -> Value {
    let integer = |minimum: i64, maximum: i64| json!({ "type": "integer", "minimum": minimum, "maximum": maximum });
    match name {
        "Boolean" => json!({ "type": "boolean" }),
        "SByte" => integer(i8::MIN.into(), i8::MAX.into()),
        "Byte" => integer(0, u8::MAX.into()),
        "Int16" => integer(i16::MIN.into(), i16::MAX.into()),
        "UInt16" => integer(0, u16::MAX.into()),
        "Int32" => integer(i32::MIN.into(), i32::MAX.into()),
        "UInt32" | "StatusCode" => integer(0, u32::MAX.into()),
        "Int64" => json!({ "type": "string", "pattern": "^-?[0-9]+$" }),
        "UInt64" => json!({ "type": "string", "pattern": "^[0-9]+$" }),
        "Float" | "Double" => json!({ "type": "number" }),
        "DateTime" => json!({ "type": "string", "format": "date-time" }),
        "Guid" => json!({ "type": "string", "format": "uuid" }),
        "ByteString" => json!({ "type": "string", "contentEncoding": "base64" }),
        "String" | "XmlElement" | "NodeId" | "ExpandedNodeId" | "QualifiedName" => {
            json!({ "type": "string" })
        }
        "LocalizedText" => json!({
            "type": "object",
            "properties": {
                "Locale": { "type": "string" },
                "Text": { "type": "string" },
            }
        }),
        "Variant" => json!({}),
        _ => json!({ "type": "object" }),
    }
}

fn json_field(set: &NodeSet, types: &[Exported<'_>], field: &DataTypeField) -> Value {
    let item = match field_type(set, types, &field.data_type) {
        FieldType::BuiltIn(name) => json_built_in(name),
        FieldType::Local(name, _) => json!({ "$ref": format!("#/$defs/{name}") }),
        FieldType::Unknown(id) => json!({ "description": format!("DataType {id}") }),
    };
    let mut schema = if is_array(field) {
        json!({ "type": "array", "items": item })
    } else {
        item
    };
    add_description(&mut schema, field);
    schema
}

/// フィールドの最初の Description を `description` にする
fn add_description(schema: &mut Value, field: &DataTypeField) {
    if let (Some(description), Value::Object(object)) = (field.descriptions.first(), schema) {
        object.insert(
            "description".into(),
            Value::String(description.text.clone()),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ReferenceNodeSet;

    const XML: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:boiler</Uri></NamespaceUris>
  <Aliases><Alias Alias="Double">i=11</Alias><Alias Alias="Mode">ns=1;i=100</Alias></Aliases>
  <UADataType NodeId="ns=1;i=100" BrowseName="1:Mode">
    <DisplayName>Mode</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=29</Reference></References>
    <Definition Name="1:Mode">
      <Field Name="Off" Value="0"/>
      <Field Name="On" Value="1"><Description>Running</Description></Field>
    </Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=110" BrowseName="1:Settings">
    <DisplayName>Settings</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=22</Reference></References>
    <Definition Name="1:Settings">
      <Field Name="Mode" DataType="Mode"/>
      <Field Name="Setpoints" DataType="Double" ValueRank="1"/>
      <Field Name="Label" DataType="i=21" IsOptional="true"/>
      <Field Name="Count" DataType="i=8"/>
      <Field Name="Timeout" DataType="i=290"/>
      <Field Name="Level" DataType="ns=1;i=120"/>
      <Field Name="Modes" DataType="ns=1;i=100" ValueRank="1"/>
      <Field Name="Other" DataType="ns=2;i=5"/>
    </Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=120" BrowseName="1:Level">
    <DisplayName>Level</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=11</Reference></References>
  </UADataType>
  <UADataType NodeId="ns=1;i=130" BrowseName="1:Choice">
    <DisplayName>Choice</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=12756</Reference></References>
    <Definition Name="1:Choice" IsUnion="true">
      <Field Name="Number" DataType="i=6"/>
      <Field Name="Text" DataType="i=12"/>
    </Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=140" BrowseName="1:Flags">
    <DisplayName>Flags</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=7</Reference></References>
    <Definition Name="1:Flags" IsOptionSet="true">
      <Field Name="Heating" Value="0"/>
      <Field Name="Alarm" Value="1"/>
    </Definition>
  </UADataType>
</UANodeSet>"#;

    fn set() -> NodeSet {
        crate::xml::read_nodeset(XML).unwrap()
    }

    #[test]
    fn writes_an_xml_schema_in_the_opc_ua_xml_encoding() {
        let xsd = xml_schema(&set(), &ReferenceLibrary::default());
        assert!(xsd.starts_with(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
             <xs:schema xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" \
             xmlns:ua=\"http://opcfoundation.org/UA/2008/02/Types.xsd\" \
             xmlns:tns=\"urn:boiler\" targetNamespace=\"urn:boiler\" elementFormDefault=\"qualified\">\n\
             \x20 <xs:import namespace=\"http://opcfoundation.org/UA/2008/02/Types.xsd\" />\n"
        ));
        let expected = [
            // 列挙型は「名前_値」の文字列
            "  <xs:simpleType name=\"Mode\">\n\
             \x20   <xs:restriction base=\"xs:string\">\n\
             \x20     <xs:enumeration value=\"Off_0\" />\n\
             \x20     <xs:enumeration value=\"On_1\" />\n\
             \x20   </xs:restriction>\n\
             \x20 </xs:simpleType>\n\
             \x20 <xs:element name=\"Mode\" type=\"tns:Mode\" />\n\
             \x20 <xs:complexType name=\"ListOfMode\">\n\
             \x20   <xs:sequence>\n\
             \x20     <xs:element name=\"Mode\" type=\"tns:Mode\" minOccurs=\"0\" maxOccurs=\"unbounded\" />\n\
             \x20   </xs:sequence>\n\
             \x20 </xs:complexType>\n\
             \x20 <xs:element name=\"ListOfMode\" type=\"tns:ListOfMode\" nillable=\"true\" />\n",
            // 省略できるフィールドがあれば EncodingMask を先に書く
            "  <xs:complexType name=\"Settings\">\n\
             \x20   <xs:sequence>\n\
             \x20     <xs:element name=\"EncodingMask\" type=\"xs:unsignedInt\" />\n\
             \x20     <xs:element name=\"Mode\" type=\"tns:Mode\" minOccurs=\"0\" />\n\
             \x20     <xs:element name=\"Setpoints\" type=\"ua:ListOfDouble\" minOccurs=\"0\" nillable=\"true\" />\n\
             \x20     <xs:element name=\"Label\" type=\"ua:LocalizedText\" minOccurs=\"0\" nillable=\"true\" />\n\
             \x20     <xs:element name=\"Count\" type=\"xs:long\" minOccurs=\"0\" />\n\
             \x20     <xs:element name=\"Timeout\" type=\"xs:double\" minOccurs=\"0\" />\n\
             \x20     <xs:element name=\"Level\" type=\"xs:double\" minOccurs=\"0\" />\n\
             \x20     <xs:element name=\"Modes\" type=\"tns:ListOfMode\" minOccurs=\"0\" nillable=\"true\" />\n\
             \x20     <xs:element name=\"Other\" type=\"xs:anyType\" minOccurs=\"0\" nillable=\"true\" />\n\
             \x20   </xs:sequence>\n\
             \x20 </xs:complexType>\n\
             \x20 <xs:element name=\"Settings\" type=\"tns:Settings\" />\n",
            "  <xs:complexType name=\"Choice\">\n\
             \x20   <xs:sequence>\n\
             \x20     <xs:element name=\"SwitchField\" type=\"xs:unsignedInt\" minOccurs=\"0\" />\n\
             \x20     <xs:choice>\n\
             \x20       <xs:element name=\"Number\" type=\"xs:int\" minOccurs=\"0\" />\n\
             \x20       <xs:element name=\"Text\" type=\"xs:string\" minOccurs=\"0\" nillable=\"true\" />\n\
             \x20     </xs:choice>\n\
             \x20   </xs:sequence>\n\
             \x20 </xs:complexType>\n",
            // 数値の OptionSet は元の整数型
            "  <xs:simpleType name=\"Flags\">\n\
             \x20   <xs:restriction base=\"xs:unsignedInt\" />\n\
             \x20 </xs:simpleType>\n",
        ];
        for part in expected {
            assert!(xsd.contains(part), "missing:\n{part}\nin:\n{xsd}");
        }
        // 定義の無い Level は型を書かない
        assert!(!xsd.contains("name=\"Level\" type=\"tns:Level\""));
        assert!(xsd.ends_with("</xs:schema>\n"));
    }

    #[test]
    fn writes_a_json_schema_in_the_opc_ua_json_encoding() {
        let schema: serde_json::Value =
            serde_json::from_str(&json_schema(&set(), &ReferenceLibrary::default())).unwrap();
        assert_eq!(
            schema["$schema"],
            "https://json-schema.org/draft/2020-12/schema"
        );
        assert_eq!(schema["$id"], "urn:boiler");
        let defs = &schema["$defs"];
        assert_eq!(
            defs.as_object().unwrap().keys().collect::<Vec<_>>(),
            ["Mode", "Settings", "Choice", "Flags"]
        );
        assert_eq!(
            defs["Mode"],
            serde_json::json!({
                "type": "integer",
                "oneOf": [
                    { "const": 0, "title": "Off" },
                    { "const": 1, "title": "On", "description": "Running" }
                ]
            })
        );
        let settings = &defs["Settings"];
        assert_eq!(settings["type"], "object");
        let properties = &settings["properties"];
        assert_eq!(
            properties["Mode"],
            serde_json::json!({ "$ref": "#/$defs/Mode" })
        );
        assert_eq!(
            properties["Setpoints"],
            serde_json::json!({ "type": "array", "items": { "type": "number" } })
        );
        assert_eq!(properties["Label"]["properties"]["Text"]["type"], "string");
        // 64 ビット整数は文字列で書く
        assert_eq!(properties["Count"]["type"], "string");
        assert_eq!(
            properties["Timeout"],
            serde_json::json!({ "type": "number" })
        );
        assert_eq!(properties["Level"], serde_json::json!({ "type": "number" }));
        assert_eq!(
            properties["Modes"]["items"],
            serde_json::json!({ "$ref": "#/$defs/Mode" })
        );
        assert_eq!(
            properties["Other"],
            serde_json::json!({ "description": "DataType ns=2;i=5" })
        );
        let choice = &defs["Choice"]["properties"];
        assert_eq!(choice["SwitchField"]["type"], "integer");
        assert_eq!(choice["Number"]["maximum"], 2147483647);
        assert_eq!(defs["Flags"]["type"], "integer");
        assert_eq!(defs["Flags"]["maximum"], 4294967295u32);
    }

    #[test]
    fn writes_option_set_structures_and_fields_of_unknown_types() {
        let set = crate::xml::read_nodeset(
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:misc</Uri></NamespaceUris>
  <UADataType NodeId="ns=1;i=1" BrowseName="1:Bits">
    <DisplayName>Bits</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=12755</Reference></References>
    <Definition Name="1:Bits" IsOptionSet="true"><Field Name="A" Value="0"/></Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=2" BrowseName="1:Misc">
    <DisplayName>Misc</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=22</Reference></References>
    <Definition Name="1:Misc">
      <Field Name="Raw" DataType="ByteString"/>
      <Field Name="Any" DataType="i=24"/>
      <Field Name="Sample" DataType="i=23"/>
      <Field Name="Bits" DataType="ns=1;i=1"/>
      <Field Name="Many" DataType="ns=2;i=9" ValueRank="1"/>
      <Field Name="Bad" DataType="NotAType"/>
      <Field Name="Orphan" DataType="ns=1;i=3"/>
    </Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=3" BrowseName="1:Orphan"><DisplayName>Orphan</DisplayName></UADataType>
</UANodeSet>"#,
        )
        .unwrap();
        let xsd = xml_schema(&set, &ReferenceLibrary::default());
        for part in [
            // 構造体の OptionSet は ua:OptionSet を拡張する
            "  <xs:complexType name=\"Bits\">\n\
             \x20   <xs:complexContent mixed=\"false\">\n\
             \x20     <xs:extension base=\"ua:OptionSet\" />\n\
             \x20   </xs:complexContent>\n\
             \x20 </xs:complexType>\n",
            "minOccurs=\"0\" maxOccurs=\"unbounded\" nillable=\"true\" />",
            "<xs:element name=\"Raw\" type=\"xs:base64Binary\" minOccurs=\"0\" nillable=\"true\" />",
            "<xs:element name=\"Any\" type=\"ua:Variant\" minOccurs=\"0\" nillable=\"true\" />",
            "<xs:element name=\"Bits\" type=\"tns:Bits\" minOccurs=\"0\" nillable=\"true\" />",
            "<xs:element name=\"Many\" type=\"ua:ListOfVariant\" minOccurs=\"0\" nillable=\"true\" />",
            "<xs:element name=\"Bad\" type=\"xs:anyType\" minOccurs=\"0\" nillable=\"true\" />",
        ] {
            assert!(xsd.contains(part), "missing:\n{part}\nin:\n{xsd}");
        }

        let schema: serde_json::Value =
            serde_json::from_str(&json_schema(&set, &ReferenceLibrary::default())).unwrap();
        let defs = &schema["$defs"];
        assert_eq!(
            defs["Bits"]["properties"]["ValidBits"]["contentEncoding"],
            "base64"
        );
        let properties = &defs["Misc"]["properties"];
        assert_eq!(properties["Raw"]["contentEncoding"], "base64");
        assert_eq!(properties["Any"], serde_json::json!({}));
        assert_eq!(
            properties["Sample"],
            serde_json::json!({ "type": "object" })
        );
        assert_eq!(
            properties["Many"],
            serde_json::json!({ "type": "array", "items": { "description": "DataType ns=2;i=9" } })
        );
        assert_eq!(properties["Bad"]["description"], "DataType NotAType");
        assert_eq!(properties["Orphan"]["description"], "DataType ns=1;i=3");
    }

    #[test]
    fn maps_every_built_in_type_to_json() {
        for (name, expected) in [
            (
                "SByte",
                serde_json::json!({ "type": "integer", "minimum": -128, "maximum": 127 }),
            ),
            (
                "Byte",
                serde_json::json!({ "type": "integer", "minimum": 0, "maximum": 255 }),
            ),
            (
                "Int16",
                serde_json::json!({ "type": "integer", "minimum": -32768, "maximum": 32767 }),
            ),
            (
                "UInt16",
                serde_json::json!({ "type": "integer", "minimum": 0, "maximum": 65535 }),
            ),
            (
                "UInt64",
                serde_json::json!({ "type": "string", "pattern": "^[0-9]+$" }),
            ),
            ("Boolean", serde_json::json!({ "type": "boolean" })),
            (
                "DateTime",
                serde_json::json!({ "type": "string", "format": "date-time" }),
            ),
            (
                "Guid",
                serde_json::json!({ "type": "string", "format": "uuid" }),
            ),
            ("NodeId", serde_json::json!({ "type": "string" })),
            ("DiagnosticInfo", serde_json::json!({ "type": "object" })),
        ] {
            assert_eq!(json_built_in(name), expected, "{name}");
        }
        assert_eq!(xsd_built_in("Boolean"), ("xs:boolean".into(), false));
        assert_eq!(xsd_built_in("SByte"), ("xs:byte".into(), false));
        assert_eq!(xsd_built_in("Byte"), ("xs:unsignedByte".into(), false));
        assert_eq!(xsd_built_in("Int16"), ("xs:short".into(), false));
        assert_eq!(xsd_built_in("UInt16"), ("xs:unsignedShort".into(), false));
        assert_eq!(xsd_built_in("UInt64"), ("xs:unsignedLong".into(), false));
        assert_eq!(xsd_built_in("Float"), ("xs:float".into(), false));
        assert_eq!(xsd_built_in("DateTime"), ("xs:dateTime".into(), false));
        assert_eq!(xsd_built_in("Guid"), ("ua:Guid".into(), true));
    }

    #[test]
    fn writes_empty_schemas_without_data_types() {
        let set = crate::xml::read_nodeset(
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd"/>"#,
        )
        .unwrap();
        assert!(xml_schema(&set, &ReferenceLibrary::default()).contains("targetNamespace=\"\""));
        let schema: serde_json::Value =
            serde_json::from_str(&json_schema(&set, &ReferenceLibrary::default())).unwrap();
        assert_eq!(schema["$defs"], serde_json::json!({}));
    }

    /// 派生した構造体と、その上位の型を持つ参照用 NodeSet
    fn derived() -> (NodeSet, ReferenceLibrary) {
        let mut library = ReferenceLibrary::default();
        library.add(ReferenceNodeSet {
            name: "other".into(),
            path: String::new(),
            set: crate::xml::read_nodeset(
                r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:other</Uri></NamespaceUris>
  <Models><Model ModelUri="urn:other" XmlSchemaUri="urn:other:Types.xsd"/></Models>
  <UADataType NodeId="ns=1;i=5" BrowseName="1:Shared">
    <DisplayName>Shared</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=22</Reference></References>
    <Definition Name="1:Shared"><Field Name="A" DataType="i=6"/><Field Name="B" DataType="ns=1;i=5" ValueRank="1"/></Definition>
  </UADataType>
</UANodeSet>"#,
            )
            .unwrap(),
        });
        let data_type = |id: u32, name: &str, parent: &str, fields: &str| {
            format!(
                r#"<UADataType NodeId="ns=1;i={id}" BrowseName="1:{name}">
    <DisplayName>{name}</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">{parent}</Reference></References>
    {fields}
  </UADataType>"#
            )
        };
        let own = |name: &str, field: &str, optional: bool| {
            format!(
                r#"<Definition Name="1:{name}"><Field Name="{field}" DataType="i=7" IsOptional="{optional}"/></Definition>"#
            )
        };
        let types = [
            data_type(1, "Base", "i=22", &own("Base", "Id", false)),
            // 定義の無い中間の型
            data_type(2, "Middle", "ns=1;i=1", ""),
            data_type(3, "Derived", "ns=1;i=2", &own("Derived", "Own", false)),
            data_type(4, "Masked", "ns=1;i=3", &own("Masked", "Extra", true)),
            data_type(5, "More", "ns=1;i=4", &own("More", "Last", true)),
            data_type(6, "Imported", "ns=2;i=5", &own("Imported", "C", false)),
            data_type(7, "Loop", "ns=1;i=8", &own("Loop", "L", false)),
            data_type(8, "Back", "ns=1;i=7", &own("Back", "K", false)),
        ];
        let set = crate::xml::read_nodeset(&format!(
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:own</Uri><Uri>urn:other</Uri></NamespaceUris>
  {}
</UANodeSet>"#,
            types.concat()
        ))
        .unwrap();
        (set, library)
    }

    /// `name` の complexType の中身（空白は除く）
    fn complex_type(xsd: &str, name: &str) -> String {
        let start = format!("  <xs:complexType name=\"{name}\">\n");
        let body = xsd.split(&start).nth(1).expect(name);
        let body = body.split("\n  </xs:complexType>").next().unwrap();
        body.lines().map(str::trim).collect()
    }

    #[test]
    fn extends_the_parent_structure_in_the_xml_schema() {
        let (set, library) = derived();
        let xsd = xml_schema(&set, &library);
        assert_eq!(
            complex_type(&xsd, "Derived"),
            "<xs:complexContent mixed=\"false\"><xs:extension base=\"tns:Base\"><xs:sequence>\
             <xs:element name=\"Own\" type=\"xs:unsignedInt\" minOccurs=\"0\" />\
             </xs:sequence></xs:extension></xs:complexContent>"
        );
        // ほかの名前空間の型は、その型の XML 名前空間を取り込んで拡張する
        assert!(xsd.contains(" xmlns:ns2=\"urn:other:Types.xsd\""), "{xsd}");
        assert!(xsd.contains("  <xs:import namespace=\"urn:other:Types.xsd\" />\n"));
        assert!(complex_type(&xsd, "Imported").contains("<xs:extension base=\"ns2:Shared\">"));
        assert!(!complex_type(&xsd, "Base").contains("xs:extension"));
    }

    #[test]
    fn writes_xml_element_fields_as_any_xml() {
        // Types.xsd に XmlElement という型は無い
        let set = crate::xml::read_nodeset(
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:xml</Uri></NamespaceUris>
  <UADataType NodeId="ns=1;i=1" BrowseName="1:Holder">
    <DisplayName>Holder</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=22</Reference></References>
    <Definition Name="1:Holder"><Field Name="One" DataType="i=16"/><Field Name="Many" DataType="i=16" ValueRank="1"/></Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=2" BrowseName="1:Either">
    <DisplayName>Either</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=12756</Reference></References>
    <Definition Name="1:Either" IsUnion="true"><Field Name="Xml" DataType="i=16"/></Definition>
  </UADataType>
</UANodeSet>"#,
        )
        .unwrap();
        let xsd = xml_schema(&set, &ReferenceLibrary::default());
        for part in [
            "      <xs:element name=\"One\" minOccurs=\"0\" nillable=\"true\">\n\
             \x20       <xs:complexType>\n\
             \x20         <xs:sequence>\n\
             \x20           <xs:any minOccurs=\"0\" processContents=\"lax\" />\n\
             \x20         </xs:sequence>\n\
             \x20       </xs:complexType>\n\
             \x20     </xs:element>\n\
             \x20     <xs:element name=\"Many\" type=\"ua:ListOfXmlElement\" minOccurs=\"0\" nillable=\"true\" />\n",
            // Union の中でも字下げをそろえる
            "        <xs:element name=\"Xml\" minOccurs=\"0\" nillable=\"true\">\n\
             \x20         <xs:complexType>\n",
            "\n        </xs:element>\n      </xs:choice>\n",
        ] {
            assert!(xsd.contains(part), "missing:\n{part}\nin:\n{xsd}");
        }
        assert!(!xsd.contains("ua:XmlElement"), "{xsd}");
    }

    #[test]
    fn keeps_one_encoding_mask_before_the_inherited_fields() {
        let (set, library) = derived();
        let xsd = xml_schema(&set, &library);
        // 拡張では上位のフィールドの後ろになるので、すべてのフィールドを並べる
        assert_eq!(
            complex_type(&xsd, "Masked"),
            "<xs:sequence>\
             <xs:element name=\"EncodingMask\" type=\"xs:unsignedInt\" />\
             <xs:element name=\"Id\" type=\"xs:unsignedInt\" minOccurs=\"0\" />\
             <xs:element name=\"Own\" type=\"xs:unsignedInt\" minOccurs=\"0\" />\
             <xs:element name=\"Extra\" type=\"xs:unsignedInt\" minOccurs=\"0\" />\
             </xs:sequence>"
        );
        // 上位の型に EncodingMask があれば、もう書かない
        let more = complex_type(&xsd, "More");
        assert!(
            more.contains("<xs:extension base=\"tns:Masked\">"),
            "{more}"
        );
        assert!(!more.contains("EncodingMask"), "{more}");
    }

    #[test]
    fn refers_to_the_parent_structure_in_the_json_schema() {
        let (set, library) = derived();
        let schema: Value = serde_json::from_str(&json_schema(&set, &library)).unwrap();
        let defs = &schema["$defs"];
        assert_eq!(
            defs["Derived"]["allOf"],
            json!([{ "$ref": "#/$defs/Base" }])
        );
        let keys = |name: &str| {
            let properties = defs[name]["properties"].as_object().unwrap();
            properties.keys().cloned().collect::<Vec<_>>()
        };
        assert_eq!(keys("Derived"), ["Own"]);
        assert!(defs["Base"].get("allOf").is_none());
        // 書き出さない上位の型のフィールドは、並べて書く
        assert!(defs["Imported"].get("allOf").is_none());
        assert_eq!(keys("Imported"), ["A", "B", "C"]);
        let shared = &defs["Imported"]["properties"];
        assert_eq!(shared["A"]["maximum"], 2147483647);
        // DataType の名前空間番号は、編集中の NodeSet のもの
        assert_eq!(
            shared["B"]["items"],
            json!({ "description": "DataType ns=2;i=5" })
        );
    }

    #[test]
    fn does_not_extend_structures_that_derive_from_themselves() {
        let (set, library) = derived();
        let xsd = xml_schema(&set, &library);
        assert!(!complex_type(&xsd, "Loop").contains("xs:extension"));
        assert!(!complex_type(&xsd, "Back").contains("xs:extension"));
        let schema: Value = serde_json::from_str(&json_schema(&set, &library)).unwrap();
        assert!(schema["$defs"]["Loop"].get("allOf").is_none());
    }
}
