//! カスタムデータ型（構造体・Union・列挙型・OptionSet）の OPC Binary の型辞書（`.bsd`）の書き出し。
//! open62541 など、`.bsd` から C の型を生成するツールに渡す

use std::collections::BTreeSet;

use super::csv_nodes::own_namespace;
use super::data_type::{DataTypeDefinition, DataTypeField};
use super::definition::{definition_kind, DefinitionKind};
use super::instantiate::{supertype, Types};
use super::method_arguments::data_type_id;
use super::new_nodeset::OPC_UA_NAMESPACE_URI;
use super::references::{defining_namespace, ReferenceLibrary};
use super::standard_ids::ns0;
use super::{Identifier, NodeId, NodeSet, UANode};
use crate::xml::variant::escape;

/// どの型にも決められないフィールドの型
const VARIANT: &str = "ua:Variant";
/// 上位の型をたどる回数の上限（循環した継承で止まらなくならないように）
const MAX_DEPTH: usize = 32;

/// NodeSet 自身の名前空間の、定義を持つ DataType を型辞書にする
pub fn export_binary_schema(set: &NodeSet, library: &ReferenceLibrary) -> String {
    let mut writer = Writer {
        types: Types {
            local: set,
            library,
        },
        own: own_namespace(set),
        imported: BTreeSet::new(),
        body: String::new(),
    };
    for node in &set.nodes {
        let UANode::DataType(data_type) = node else {
            continue;
        };
        let Some(definition) = &data_type.definition else {
            continue;
        };
        if data_type.base.node_id.namespace_index != writer.own {
            continue;
        }
        let name = escape(&data_type.base.browse_name.name);
        match definition_kind(set, &data_type.base.node_id) {
            Some(DefinitionKind::Enumeration) => writer.enumeration(&name, definition, None),
            Some(DefinitionKind::OptionSet) => {
                let bits = writer.option_set_bits(&data_type.base.node_id);
                writer.enumeration(&name, definition, Some(bits));
            }
            Some(DefinitionKind::Structure) => {
                writer.structure(&name, &data_type.base.node_id, definition)
            }
            Some(DefinitionKind::Union) => writer.union(&name, definition),
            None => {}
        }
    }

    let uri = escape(&defining_namespace(set));
    let mut namespaces = String::new();
    let mut imports = format!("  <opc:Import Namespace=\"{OPC_UA_NAMESPACE_URI}\"/>\n");
    for index in &writer.imported {
        let other = escape(&set.namespace_uri_text(*index));
        namespaces.push_str(&format!(" xmlns:ns{index}=\"{other}\""));
        imports.push_str(&format!("  <opc:Import Namespace=\"{other}\"/>\n"));
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
         <opc:TypeDictionary xmlns:opc=\"http://opcfoundation.org/BinarySchema/\" \
         xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" \
         xmlns:ua=\"{OPC_UA_NAMESPACE_URI}\" xmlns:tns=\"{uri}\"{namespaces} \
         DefaultByteOrder=\"LittleEndian\" TargetNamespace=\"{uri}\">\n\
         {imports}{}</opc:TypeDictionary>\n",
        writer.body
    )
}

/// 組み込み型と、値の形が決まっている抽象型の型名
fn builtin(id: u32) -> Option<&'static str> {
    Some(match id {
        1 => "opc:Boolean",
        2 => "opc:SByte",
        3 => "opc:Byte",
        4 => "opc:Int16",
        5 => "opc:UInt16",
        6 => "opc:Int32",
        7 => "opc:UInt32",
        8 => "opc:Int64",
        9 => "opc:UInt64",
        10 => "opc:Float",
        11 => "opc:Double",
        12 => "opc:String",
        13 => "opc:DateTime",
        14 => "opc:Guid",
        15 => "opc:ByteString",
        16 => "ua:XmlElement",
        17 => "ua:NodeId",
        18 => "ua:ExpandedNodeId",
        19 => "ua:StatusCode",
        20 => "ua:QualifiedName",
        21 => "ua:LocalizedText",
        22 => "ua:ExtensionObject",
        23 => "ua:DataValue",
        // BaseDataType・Number・Integer・UInteger は、どの型の値も入る
        24 | 26..=28 => VARIANT,
        25 => "ua:DiagnosticInfo",
        // Enumeration は Int32 で運ぶ
        29 => "opc:Int32",
        _ => return None,
    })
}

fn builtin_of(node_id: &NodeId) -> Option<&'static str> {
    match node_id {
        NodeId {
            namespace_index: 0,
            identifier: Identifier::Numeric(id),
        } => builtin(*id),
        _ => None,
    }
}

struct Writer<'a> {
    types: Types<'a>,
    own: u16,
    /// 型を使った、ほかの名前空間（基本モデル以外）
    imported: BTreeSet<u16>,
    body: String,
}

impl Writer<'_> {
    /// `type_id` の上位の型（編集中の NodeSet の NodeId）
    fn supertype(&self, type_id: &NodeId) -> Option<NodeId> {
        let (source, node) = self.types.find(type_id)?;
        let parent = supertype(source.set, node.node_id())?;
        match source.reference {
            None => Some(parent),
            Some((_, mapping)) => mapping.node_id(&parent),
        }
    }

    /// フィールドの型名。定義を持つ型はその名前、持たない型（String のサブタイプなど）は
    /// 上位の組み込み型にする
    fn type_name(&mut self, data_type: &str) -> String {
        let Ok(mut current) = data_type_id(self.types.local, data_type) else {
            return VARIANT.into();
        };
        for _ in 0..MAX_DEPTH {
            if let Some(name) = builtin_of(&current) {
                return name.into();
            }
            let Some((_, node)) = self.types.find(&current) else {
                break;
            };
            if matches!(node, UANode::DataType(data_type) if data_type.definition.is_some()) {
                let name = escape(&node.base().browse_name.name);
                return match current.namespace_index {
                    0 => format!("ua:{name}"),
                    index if index == self.own => format!("tns:{name}"),
                    index => {
                        self.imported.insert(index);
                        format!("ns{index}:{name}")
                    }
                };
            }
            let Some(parent) = self.supertype(&current) else {
                break;
            };
            current = parent;
        }
        VARIANT.into()
    }

    /// OptionSet のビット数（上位の符号なし整数型から。分からなければ 32）
    fn option_set_bits(&self, type_id: &NodeId) -> u32 {
        let mut current = type_id.clone();
        for _ in 0..MAX_DEPTH {
            let Some(parent) = self.supertype(&current) else {
                break;
            };
            for (id, bits) in [(3, 8), (5, 16), (7, 32), (9, 64)] {
                if parent == ns0(id) {
                    return bits;
                }
            }
            current = parent;
        }
        32
    }

    /// 列挙型。`option_set_bits` があれば OptionSet で、値はビット位置からマスクにする
    fn enumeration(
        &mut self,
        name: &str,
        definition: &DataTypeDefinition,
        option_set_bits: Option<u32>,
    ) {
        let (bits, option_set) = match option_set_bits {
            Some(bits) => (bits, " IsOptionSet=\"true\""),
            None => (32, ""),
        };
        self.body.push_str(&format!(
            "  <opc:EnumeratedType Name=\"{name}\" LengthInBits=\"{bits}\"{option_set}>\n"
        ));
        for (position, field) in definition.fields.iter().enumerate() {
            let value = i64::from(field.value.unwrap_or(position as i32));
            let value = match option_set_bits {
                Some(_) => 1u64.checked_shl(value as u32).unwrap_or(0).to_string(),
                None => value.to_string(),
            };
            self.body.push_str(&format!(
                "    <opc:EnumeratedValue Name=\"{}\" Value=\"{value}\"/>\n",
                escape(&field.name)
            ));
        }
        self.body.push_str("  </opc:EnumeratedType>\n");
    }

    /// 上位の構造体から継承するフィールド（最も上位の型のものから）。DataType は編集中の NodeSet の
    /// NodeId に直し、フィールドを定義する型の名前を添える
    fn inherited_fields(&mut self, type_id: &NodeId) -> Vec<(DataTypeField, String)> {
        let mut levels = Vec::new();
        let mut current = type_id.clone();
        for _ in 0..MAX_DEPTH {
            let Some(parent) = self.supertype(&current) else {
                break;
            };
            if let Some((source, UANode::DataType(node))) = self.types.find(&parent) {
                let fields: Vec<DataTypeField> = node
                    .definition
                    .iter()
                    .flat_map(|definition| &definition.fields)
                    .map(|field| {
                        let mut field = field.clone();
                        if let Some((_, mapping)) = source.reference {
                            // 直せない DataType は、型の決められないフィールドになる
                            field.data_type = data_type_id(source.set, &field.data_type)
                                .ok()
                                .and_then(|id| mapping.node_id(&id))
                                .map(|id| id.to_string())
                                .unwrap_or_default();
                        }
                        field
                    })
                    .collect();
                if !fields.is_empty() {
                    levels.push((fields, self.type_name(&parent.to_string())));
                }
            }
            current = parent;
        }
        levels
            .into_iter()
            .rev()
            .flat_map(|(fields, name)| fields.into_iter().map(move |field| (field, name.clone())))
            .collect()
    }

    /// 構造体。上位の構造体のフィールドを先に書き、省略できるフィールドは、先頭のビットで有無を示す
    fn structure(&mut self, name: &str, type_id: &NodeId, definition: &DataTypeDefinition) {
        let base_type = self
            .supertype(type_id)
            .map(|parent| self.type_name(&parent.to_string()))
            .filter(|base_type| base_type != VARIANT)
            .unwrap_or_else(|| "ua:ExtensionObject".into());
        self.body.push_str(&format!(
            "  <opc:StructuredType Name=\"{name}\" BaseType=\"{base_type}\">\n"
        ));
        let inherited = self.inherited_fields(type_id);
        let fields: Vec<(&DataTypeField, String)> = inherited
            .iter()
            .map(|(field, source)| (field, format!(" SourceType=\"{source}\"")))
            .chain(definition.fields.iter().map(|field| (field, String::new())))
            .collect();
        let optional: Vec<&DataTypeField> = fields
            .iter()
            .map(|(field, _)| *field)
            .filter(|field| field.is_optional)
            .collect();
        for field in &optional {
            self.body.push_str(&format!(
                "    <opc:Field Name=\"{}Specified\" TypeName=\"opc:Bit\"/>\n",
                escape(&field.name)
            ));
        }
        if !optional.is_empty() {
            let reserved = 32usize.saturating_sub(optional.len());
            self.body.push_str(&format!(
                "    <opc:Field Name=\"Reserved1\" TypeName=\"opc:Bit\" Length=\"{reserved}\"/>\n"
            ));
        }
        for (field, source) in fields {
            let switch = match field.is_optional {
                true => format!(" SwitchField=\"{}Specified\"", escape(&field.name)),
                false => String::new(),
            };
            self.field(field, &source, &switch);
        }
        self.body.push_str("  </opc:StructuredType>\n");
    }

    /// Union。SwitchField の値（1 始まり）で、どのフィールドが入っているかを示す
    fn union(&mut self, name: &str, definition: &DataTypeDefinition) {
        self.body.push_str(&format!(
            "  <opc:StructuredType Name=\"{name}\" BaseType=\"ua:Union\">\n    \
             <opc:Field Name=\"SwitchField\" TypeName=\"opc:UInt32\"/>\n"
        ));
        for (position, field) in definition.fields.iter().enumerate() {
            let switch = format!(
                " SwitchField=\"SwitchField\" SwitchValue=\"{}\"",
                position + 1
            );
            self.field(field, "", &switch);
        }
        self.body.push_str("  </opc:StructuredType>\n");
    }

    /// フィールド。配列は、要素数のフィールドを前に置く。`source` は継承元の型の属性
    fn field(&mut self, field: &DataTypeField, source: &str, switch: &str) {
        let name = escape(&field.name);
        let type_name = self.type_name(&field.data_type);
        let length = if field.value_rank >= 1 {
            self.body.push_str(&format!(
                "    <opc:Field Name=\"NoOf{name}\" TypeName=\"opc:Int32\"{source}{switch}/>\n"
            ));
            format!(" LengthField=\"NoOf{name}\"")
        } else {
            String::new()
        };
        self.body.push_str(&format!(
            "    <opc:Field Name=\"{name}\" TypeName=\"{type_name}\"{source}{length}{switch}/>\n"
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::references::ReferenceNodeSet;
    use crate::xml::read_nodeset;

    const BASE: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <UADataType NodeId="i=12" BrowseName="String"><DisplayName>String</DisplayName></UADataType>
  <UADataType NodeId="i=13" BrowseName="DateTime"><DisplayName>DateTime</DisplayName></UADataType>
  <UADataType NodeId="i=294" BrowseName="UtcTime">
    <DisplayName>UtcTime</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=13</Reference></References>
  </UADataType>
  <UADataType NodeId="i=884" BrowseName="Range">
    <DisplayName>Range</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=22</Reference></References>
    <Definition Name="Range"><Field Name="Low" DataType="i=11"/><Field Name="High" DataType="i=11"/></Definition>
  </UADataType>
</UANodeSet>"#;

    const OTHER: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:other</Uri></NamespaceUris>
  <UADataType NodeId="ns=1;i=5" BrowseName="1:Shared">
    <DisplayName>Shared</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=22</Reference></References>
    <Definition Name="1:Shared"><Field Name="A" DataType="i=6"/></Definition>
  </UADataType>
</UANodeSet>"#;

    const MODEL: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:vendor:pump&amp;co</Uri><Uri>urn:other</Uri></NamespaceUris>
  <Aliases>
    <Alias Alias="Double">i=11</Alias>
    <Alias Alias="HasSubtype">i=45</Alias>
  </Aliases>
  <UADataType NodeId="ns=1;i=1" BrowseName="1:Mode">
    <DisplayName>Mode</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=29</Reference></References>
    <Definition Name="1:Mode">
      <Field Name="Off" Value="0"/>
      <Field Name="On &amp; Ready" Value="5"/>
    </Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=2" BrowseName="1:Flags">
    <DisplayName>Flags</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=5</Reference></References>
    <Definition Name="1:Flags" IsOptionSet="true">
      <Field Name="Hot" Value="0"/>
      <Field Name="Wet" Value="3"/>
    </Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=3" BrowseName="1:Sample">
    <DisplayName>Sample</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=22</Reference></References>
    <Definition Name="1:Sample">
      <Field Name="Value" DataType="Double"/>
      <Field Name="Taken" DataType="i=294"/>
      <Field Name="Mode" DataType="ns=1;i=1"/>
      <Field Name="Limits" DataType="i=884"/>
      <Field Name="History" DataType="i=11" ValueRank="1"/>
      <Field Name="Label" DataType="ns=1;i=6"/>
      <Field Name="Shared" DataType="ns=2;i=5"/>
      <Field Name="Anything" DataType="i=24"/>
      <Field Name="Unknown" DataType="ns=1;i=99"/>
      <Field Name="Broken" DataType="no such type"/>
    </Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=4" BrowseName="1:Reading">
    <DisplayName>Reading</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=22</Reference></References>
    <Definition Name="1:Reading">
      <Field Name="Id" DataType="i=7"/>
      <Field Name="Note" DataType="i=12" IsOptional="true"/>
      <Field Name="Samples" DataType="ns=1;i=3" ValueRank="1" IsOptional="true"/>
    </Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=5" BrowseName="1:Either">
    <DisplayName>Either</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=12756</Reference></References>
    <Definition Name="1:Either" IsUnion="true">
      <Field Name="Number" DataType="i=6"/>
      <Field Name="Texts" DataType="i=12" ValueRank="1"/>
    </Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=6" BrowseName="1:LabelText">
    <DisplayName>LabelText</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=12</Reference></References>
  </UADataType>
  <UAObject NodeId="ns=1;i=7" BrowseName="1:Pump"><DisplayName>Pump</DisplayName></UAObject>
</UANodeSet>"#;

    fn library() -> ReferenceLibrary {
        let mut library = ReferenceLibrary::default();
        for (name, xml) in [("base", BASE), ("other", OTHER)] {
            library.add(ReferenceNodeSet {
                name: name.into(),
                path: String::new(),
                set: read_nodeset(xml).unwrap(),
            });
        }
        library
    }

    #[test]
    fn writes_the_data_types_of_the_namespace_as_a_type_dictionary() {
        let set = read_nodeset(MODEL).unwrap();
        assert_eq!(
            export_binary_schema(&set, &library()),
            r#"<?xml version="1.0" encoding="utf-8"?>
<opc:TypeDictionary xmlns:opc="http://opcfoundation.org/BinarySchema/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:ua="http://opcfoundation.org/UA/" xmlns:tns="urn:vendor:pump&amp;co" xmlns:ns2="urn:other" DefaultByteOrder="LittleEndian" TargetNamespace="urn:vendor:pump&amp;co">
  <opc:Import Namespace="http://opcfoundation.org/UA/"/>
  <opc:Import Namespace="urn:other"/>
  <opc:EnumeratedType Name="Mode" LengthInBits="32">
    <opc:EnumeratedValue Name="Off" Value="0"/>
    <opc:EnumeratedValue Name="On &amp; Ready" Value="5"/>
  </opc:EnumeratedType>
  <opc:EnumeratedType Name="Flags" LengthInBits="16" IsOptionSet="true">
    <opc:EnumeratedValue Name="Hot" Value="1"/>
    <opc:EnumeratedValue Name="Wet" Value="8"/>
  </opc:EnumeratedType>
  <opc:StructuredType Name="Sample" BaseType="ua:ExtensionObject">
    <opc:Field Name="Value" TypeName="opc:Double"/>
    <opc:Field Name="Taken" TypeName="opc:DateTime"/>
    <opc:Field Name="Mode" TypeName="tns:Mode"/>
    <opc:Field Name="Limits" TypeName="ua:Range"/>
    <opc:Field Name="NoOfHistory" TypeName="opc:Int32"/>
    <opc:Field Name="History" TypeName="opc:Double" LengthField="NoOfHistory"/>
    <opc:Field Name="Label" TypeName="opc:String"/>
    <opc:Field Name="Shared" TypeName="ns2:Shared"/>
    <opc:Field Name="Anything" TypeName="ua:Variant"/>
    <opc:Field Name="Unknown" TypeName="ua:Variant"/>
    <opc:Field Name="Broken" TypeName="ua:Variant"/>
  </opc:StructuredType>
  <opc:StructuredType Name="Reading" BaseType="ua:ExtensionObject">
    <opc:Field Name="NoteSpecified" TypeName="opc:Bit"/>
    <opc:Field Name="SamplesSpecified" TypeName="opc:Bit"/>
    <opc:Field Name="Reserved1" TypeName="opc:Bit" Length="30"/>
    <opc:Field Name="Id" TypeName="opc:UInt32"/>
    <opc:Field Name="Note" TypeName="opc:String" SwitchField="NoteSpecified"/>
    <opc:Field Name="NoOfSamples" TypeName="opc:Int32" SwitchField="SamplesSpecified"/>
    <opc:Field Name="Samples" TypeName="tns:Sample" LengthField="NoOfSamples" SwitchField="SamplesSpecified"/>
  </opc:StructuredType>
  <opc:StructuredType Name="Either" BaseType="ua:Union">
    <opc:Field Name="SwitchField" TypeName="opc:UInt32"/>
    <opc:Field Name="Number" TypeName="opc:Int32" SwitchField="SwitchField" SwitchValue="1"/>
    <opc:Field Name="NoOfTexts" TypeName="opc:Int32" SwitchField="SwitchField" SwitchValue="2"/>
    <opc:Field Name="Texts" TypeName="opc:String" LengthField="NoOfTexts" SwitchField="SwitchField" SwitchValue="2"/>
  </opc:StructuredType>
</opc:TypeDictionary>
"#
        );
    }

    #[test]
    fn writes_an_empty_dictionary_when_there_are_no_data_types() {
        let set = read_nodeset(
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <UAObject NodeId="i=1" BrowseName="Thing"><DisplayName>Thing</DisplayName></UAObject>
</UANodeSet>"#,
        )
        .unwrap();
        assert_eq!(
            export_binary_schema(&set, &ReferenceLibrary::default()),
            r#"<?xml version="1.0" encoding="utf-8"?>
<opc:TypeDictionary xmlns:opc="http://opcfoundation.org/BinarySchema/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:ua="http://opcfoundation.org/UA/" xmlns:tns="http://opcfoundation.org/UA/" DefaultByteOrder="LittleEndian" TargetNamespace="http://opcfoundation.org/UA/">
  <opc:Import Namespace="http://opcfoundation.org/UA/"/>
</opc:TypeDictionary>
"#
        );
    }

    #[test]
    fn writes_the_fields_of_the_parent_structures_first() {
        let set = read_nodeset(
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:pump</Uri><Uri>urn:other</Uri></NamespaceUris>
  <UADataType NodeId="ns=1;i=1" BrowseName="1:Base">
    <DisplayName>Base</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">ns=2;i=5</Reference></References>
    <Definition Name="1:Base"><Field Name="Note" DataType="i=12" IsOptional="true"/></Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=2" BrowseName="1:Derived">
    <DisplayName>Derived</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">ns=1;i=1</Reference></References>
    <Definition Name="1:Derived"><Field Name="Steps" DataType="i=6" ValueRank="1"/></Definition>
  </UADataType>
</UANodeSet>"#,
        )
        .unwrap();
        let written = export_binary_schema(&set, &library());
        assert!(
            written.contains(
                r#"  <opc:StructuredType Name="Derived" BaseType="tns:Base">
    <opc:Field Name="NoteSpecified" TypeName="opc:Bit"/>
    <opc:Field Name="Reserved1" TypeName="opc:Bit" Length="31"/>
    <opc:Field Name="A" TypeName="opc:Int32" SourceType="ns2:Shared"/>
    <opc:Field Name="Note" TypeName="opc:String" SourceType="tns:Base" SwitchField="NoteSpecified"/>
    <opc:Field Name="NoOfSteps" TypeName="opc:Int32"/>
    <opc:Field Name="Steps" TypeName="opc:Int32" LengthField="NoOfSteps"/>
  </opc:StructuredType>
"#
            ),
            "{written}"
        );
        assert!(written.contains(r#"<opc:StructuredType Name="Base" BaseType="ns2:Shared">"#));
    }
}
