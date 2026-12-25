//! ドメインモデル（`NodeSet`）→ NodeSet2.xml の書き出し

use std::io;

use quick_xml::events::{BytesDecl, BytesText, Event};
use quick_xml::Writer;

use crate::domain::{
    defaults, DataTypeDefinition, DataTypeField, LocalizedText, ModelTableEntry, NodeId, NodeSet,
    Reference, RolePermission, UANode, XmlExtras,
};

use super::{without_forbidden_chars, ROOT_ATTRIBUTES};

type XmlWriter = Writer<Vec<u8>>;

/// 書き出す属性（名前, エスケープ前の値）
type Attributes = Vec<(String, String)>;

/// `NodeSet` を NodeSet2.xml 文字列にシリアライズする。
///
/// 仕様上の既定値と等しい属性（`ValueRank="-1"`, `IsAbstract="false"` など）は省略する。
/// [`XmlExtras`] に保持した未対応の属性・要素は読み込んだときの表記のまま書き戻す。
/// XML に書けない制御文字（貼り付けた文字列に混ざるものなど）は除く。
pub fn write_nodeset(set: &NodeSet) -> String {
    let mut writer = Writer::new_with_indent(Vec::new(), b' ', 2);
    write_document(&mut writer, set).expect("writing to an in-memory buffer cannot fail");
    let mut xml = String::from_utf8(writer.into_inner()).expect("quick-xml emits UTF-8");
    xml.push('\n');
    without_forbidden_chars(xml)
}

/// 既定の名前空間宣言（同名の属性を `extras` が持つ場合はそちらを優先）と、ルートの未対応属性
fn root_attributes(extras: &XmlExtras) -> Attributes {
    let overridden = |name: &str| extras.attributes.iter().any(|(key, _)| key == name);
    ROOT_ATTRIBUTES
        .iter()
        .filter(|(name, _)| !overridden(name))
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .chain(extras.attributes.iter().cloned())
        .collect()
}

fn as_str_pairs(attributes: &Attributes) -> impl Iterator<Item = (&str, &str)> {
    attributes.iter().map(|(k, v)| (k.as_str(), v.as_str()))
}

/// 要素を書き出す。`has_content` が偽なら空要素タグにする
fn write_element<F>(
    w: &mut XmlWriter,
    name: &str,
    attributes: &Attributes,
    has_content: bool,
    content: F,
) -> io::Result<()>
where
    F: FnOnce(&mut XmlWriter) -> io::Result<()>,
{
    let element = w
        .create_element(name)
        .with_attributes(as_str_pairs(attributes));
    if has_content {
        element.write_inner_content(content)?;
    } else {
        element.write_empty()?;
    }
    Ok(())
}

/// 保持していた XML 文字列を改行・インデントの後にそのまま書き出す
fn write_raw(w: &mut XmlWriter, raw: &str) -> io::Result<()> {
    w.write_indent()?;
    w.get_mut().extend_from_slice(raw.as_bytes());
    Ok(())
}

fn write_all_raw<'a>(
    w: &mut XmlWriter,
    raws: impl IntoIterator<Item = &'a String>,
) -> io::Result<()> {
    raws.into_iter().try_for_each(|raw| write_raw(w, raw))
}

fn write_raw_elements(w: &mut XmlWriter, extras: &XmlExtras) -> io::Result<()> {
    write_all_raw(w, &extras.elements)
}

/// 保持していた要素を、要素名（接頭辞を除く）が `name` のものとそれ以外に分ける。
/// スキーマでの位置がほかの未対応の要素と違うものを、別に書き出すため
fn split_elements<'a>(extras: &'a XmlExtras, name: &str) -> (Vec<&'a String>, Vec<&'a String>) {
    extras.elements.iter().partition(|raw| {
        let tag = raw.trim_start_matches('<');
        let end = tag.find(|c: char| c.is_whitespace() || matches!(c, '/' | '>'));
        let tag = &tag[..end.unwrap_or(tag.len())];
        tag.rsplit(':').next() == Some(name)
    })
}

/// 子要素は UANodeSet.xsd の順序（NamespaceUris, ServerUris, Models, Aliases, Extensions,
/// ノード）で書き出す
fn write_document(w: &mut XmlWriter, set: &NodeSet) -> io::Result<()> {
    w.write_event(Event::Decl(BytesDecl::new("1.0", Some("utf-8"), None)))?;
    write_all_raw(w, &set.comments)?;
    let (server_uris, others) = split_elements(&set.extras, "ServerUris");
    let has_content = !set.namespace_uris.is_empty()
        || !set.models.is_empty()
        || !set.aliases.is_empty()
        || !set.extras.elements.is_empty()
        || !set.nodes.is_empty();
    write_element(
        w,
        "UANodeSet",
        &root_attributes(&set.extras),
        has_content,
        |w| {
            if !set.namespace_uris.is_empty() {
                w.create_element("NamespaceUris").write_inner_content(|w| {
                    for uri in &set.namespace_uris {
                        w.create_element("Uri")
                            .write_text_content(BytesText::new(uri))?;
                    }
                    Ok(())
                })?;
            }
            write_all_raw(w, server_uris)?;
            if !set.models.is_empty() {
                w.create_element("Models").write_inner_content(|w| {
                    for model in &set.models {
                        write_model(w, "Model", model)?;
                    }
                    Ok(())
                })?;
            }
            if !set.aliases.is_empty() {
                w.create_element("Aliases").write_inner_content(|w| {
                    for alias in &set.aliases {
                        w.create_element("Alias")
                            .with_attribute(("Alias", alias.alias.as_str()))
                            .write_text_content(BytesText::new(&alias.node_id.to_string()))?;
                    }
                    Ok(())
                })?;
            }
            // Extensions / UAView など
            write_all_raw(w, others)?;
            for node in &set.nodes {
                write_all_raw(w, &node.base().comments)?;
                write_node(w, node)?;
            }
            Ok(())
        },
    )
}

/// `Model` / `RequiredModel` 要素
fn write_model(w: &mut XmlWriter, name: &str, model: &ModelTableEntry) -> io::Result<()> {
    let mut attrs = vec![("ModelUri".to_string(), model.model_uri.clone())];
    let a = &mut attrs;
    push_optional(a, "XmlSchemaUri", model.xml_schema_uri.as_ref());
    push_optional(a, "Version", model.version.as_ref());
    push_optional(a, "PublicationDate", model.publication_date.as_ref());
    push_optional(a, "ModelVersion", model.model_version.as_ref());
    attrs.extend(model.extras.attributes.iter().cloned());
    let has_content = !model.role_permissions.is_empty()
        || !model.required_models.is_empty()
        || !model.extras.elements.is_empty();
    write_element(w, name, &attrs, has_content, |w| {
        write_role_permissions(w, &model.role_permissions)?;
        for required in &model.required_models {
            write_model(w, "RequiredModel", required)?;
        }
        write_raw_elements(w, &model.extras)
    })
}

/// 既定値と異なる場合のみ属性を追加する
fn push_unless_default<T: PartialEq + ToString>(
    attributes: &mut Attributes,
    name: &str,
    value: &T,
    default: &T,
) {
    if value != default {
        attributes.push((name.to_string(), value.to_string()));
    }
}

fn push_optional(attributes: &mut Attributes, name: &str, value: Option<impl ToString>) {
    if let Some(value) = value {
        attributes.push((name.to_string(), value.to_string()));
    }
}

fn node_attributes(node: &UANode) -> Attributes {
    let base = node.base();
    let mut attrs = vec![
        ("NodeId".to_string(), base.node_id.to_string()),
        ("BrowseName".to_string(), base.browse_name.to_string()),
    ];
    let a = &mut attrs;
    push_optional(a, "SymbolicName", base.symbolic_name.as_ref());
    if !base.release_status.is_released() {
        a.push(("ReleaseStatus".into(), base.release_status.to_string()));
    }
    push_unless_default(a, "WriteMask", &base.write_mask, &0);
    push_unless_default(a, "UserWriteMask", &base.user_write_mask, &0);
    push_optional(a, "AccessRestrictions", base.access_restrictions);
    let parent = |a: &mut Attributes, parent: &Option<NodeId>| {
        push_optional(a, "ParentNodeId", parent.as_ref());
    };
    match node {
        UANode::Object(n) => {
            parent(a, &n.parent_node_id);
            push_unless_default(
                a,
                "EventNotifier",
                &n.event_notifier,
                &defaults::EVENT_NOTIFIER,
            );
        }
        UANode::Variable(n) => {
            parent(a, &n.parent_node_id);
            push_unless_default(a, "DataType", &n.data_type.as_str(), &defaults::DATA_TYPE);
            push_unless_default(a, "ValueRank", &n.value_rank, &defaults::VALUE_RANK);
            push_optional(a, "ArrayDimensions", n.array_dimensions.as_ref());
            push_unless_default(a, "AccessLevel", &n.access_level, &defaults::ACCESS_LEVEL);
            push_unless_default(
                a,
                "UserAccessLevel",
                &n.user_access_level,
                &defaults::ACCESS_LEVEL,
            );
            push_unless_default(a, "Historizing", &n.historizing, &defaults::HISTORIZING);
            push_optional(
                a,
                "MinimumSamplingInterval",
                n.minimum_sampling_interval.as_ref(),
            );
        }
        UANode::Method(n) => {
            parent(a, &n.parent_node_id);
            push_unless_default(a, "Executable", &n.executable, &defaults::EXECUTABLE);
            push_optional(a, "MethodDeclarationId", n.method_declaration_id.as_ref());
        }
        UANode::ObjectType(n) => {
            push_unless_default(a, "IsAbstract", &n.is_abstract, &defaults::IS_ABSTRACT);
        }
        UANode::VariableType(n) => {
            push_unless_default(a, "DataType", &n.data_type.as_str(), &defaults::DATA_TYPE);
            push_unless_default(a, "ValueRank", &n.value_rank, &defaults::VALUE_RANK);
            push_optional(a, "ArrayDimensions", n.array_dimensions.as_ref());
            push_unless_default(a, "IsAbstract", &n.is_abstract, &defaults::IS_ABSTRACT);
        }
        UANode::DataType(n) => {
            push_unless_default(a, "IsAbstract", &n.is_abstract, &defaults::IS_ABSTRACT);
        }
        UANode::ReferenceType(n) => {
            push_unless_default(a, "IsAbstract", &n.is_abstract, &defaults::IS_ABSTRACT);
            push_unless_default(a, "Symmetric", &n.symmetric, &defaults::SYMMETRIC);
        }
    }
    attrs.extend(base.extras.attributes.iter().cloned());
    attrs
}

/// 子要素は UANodeSet.xsd の順序（DisplayName, Description, Category, Documentation,
/// References, RolePermissions, Extensions, ノードクラス固有の要素（Variable の Translation は
/// Value の後））で書き出す
fn write_node(w: &mut XmlWriter, node: &UANode) -> io::Result<()> {
    let base = node.base();
    let attributes = node_attributes(node);
    let (translations, others) = split_elements(&base.extras, "Translation");
    write_element(
        w,
        node.node_class().element_name(),
        &attributes,
        true,
        |w| {
            write_localized_text(w, "DisplayName", &base.display_name)?;
            write_localized_texts(w, "DisplayName", &base.additional_display_names)?;
            write_localized_texts(w, "Description", base.description.as_slice())?;
            write_localized_texts(w, "Description", &base.additional_descriptions)?;
            for category in &base.categories {
                w.create_element("Category")
                    .write_text_content(BytesText::new(category))?;
            }
            if let Some(documentation) = &base.documentation {
                w.create_element("Documentation")
                    .write_text_content(BytesText::new(documentation))?;
            }
            if !base.references.is_empty() {
                write_references(w, &base.references)?;
            }
            write_role_permissions(w, &base.role_permissions)?;
            write_all_raw(w, others)?;
            match node {
                UANode::Variable(n) => write_value(w, n.value.as_deref())?,
                UANode::VariableType(n) => write_value(w, n.value.as_deref())?,
                UANode::DataType(n) => {
                    if let Some(definition) = &n.definition {
                        write_definition(w, definition)?;
                    }
                }
                UANode::ReferenceType(n) => {
                    write_localized_texts(w, "InverseName", n.inverse_name.as_slice())?;
                    write_localized_texts(w, "InverseName", &n.additional_inverse_names)?;
                }
                _ => {}
            }
            write_all_raw(w, translations)
        },
    )
}

/// `Value` 要素（内容は保持していた XML のまま）
fn write_value(w: &mut XmlWriter, value: Option<&str>) -> io::Result<()> {
    match value {
        None => Ok(()),
        Some(raw) => write_element(w, "Value", &Vec::new(), !raw.is_empty(), |w| {
            write_raw(w, raw)
        }),
    }
}

fn write_definition(w: &mut XmlWriter, definition: &DataTypeDefinition) -> io::Result<()> {
    let mut attrs = vec![("Name".to_string(), definition.name.clone())];
    let a = &mut attrs;
    push_optional(a, "SymbolicName", definition.symbolic_name.as_ref());
    push_unless_default(a, "IsUnion", &definition.is_union, &false);
    push_unless_default(a, "IsOptionSet", &definition.is_option_set, &false);
    attrs.extend(definition.extras.attributes.iter().cloned());
    let has_content = !definition.fields.is_empty() || !definition.extras.elements.is_empty();
    write_element(w, "Definition", &attrs, has_content, |w| {
        for field in &definition.fields {
            write_field(w, field)?;
        }
        write_raw_elements(w, &definition.extras)
    })
}

fn write_field(w: &mut XmlWriter, field: &DataTypeField) -> io::Result<()> {
    let mut attrs = vec![("Name".to_string(), field.name.clone())];
    let a = &mut attrs;
    push_optional(a, "SymbolicName", field.symbolic_name.as_ref());
    push_unless_default(
        a,
        "DataType",
        &field.data_type.as_str(),
        &defaults::DATA_TYPE,
    );
    push_unless_default(a, "ValueRank", &field.value_rank, &defaults::VALUE_RANK);
    push_optional(a, "ArrayDimensions", field.array_dimensions.as_ref());
    push_unless_default(a, "MaxStringLength", &field.max_string_length, &0);
    push_optional(a, "Value", field.value);
    push_unless_default(a, "IsOptional", &field.is_optional, &false);
    push_unless_default(a, "AllowSubTypes", &field.allow_sub_types, &false);
    attrs.extend(field.extras.attributes.iter().cloned());
    let has_content = !field.display_names.is_empty()
        || !field.descriptions.is_empty()
        || !field.extras.elements.is_empty();
    write_element(w, "Field", &attrs, has_content, |w| {
        write_localized_texts(w, "DisplayName", &field.display_names)?;
        write_localized_texts(w, "Description", &field.descriptions)?;
        write_raw_elements(w, &field.extras)
    })
}

fn write_localized_text(w: &mut XmlWriter, name: &str, text: &LocalizedText) -> io::Result<()> {
    let mut element = w.create_element(name);
    if let Some(locale) = &text.locale {
        element = element.with_attribute(("Locale", locale.as_str()));
    }
    element.write_text_content(BytesText::new(&text.text))?;
    Ok(())
}

fn write_localized_texts(w: &mut XmlWriter, name: &str, texts: &[LocalizedText]) -> io::Result<()> {
    for text in texts {
        write_localized_text(w, name, text)?;
    }
    Ok(())
}

fn write_references(w: &mut XmlWriter, references: &[Reference]) -> io::Result<()> {
    w.create_element("References").write_inner_content(|w| {
        for reference in references {
            let mut element = w
                .create_element("Reference")
                .with_attribute(("ReferenceType", reference.reference_type.as_str()));
            if reference.is_forward != defaults::IS_FORWARD {
                element = element.with_attribute(("IsForward", "false"));
            }
            element.write_text_content(BytesText::new(&reference.target.to_string()))?;
        }
        Ok(())
    })?;
    Ok(())
}

fn write_role_permissions(w: &mut XmlWriter, permissions: &[RolePermission]) -> io::Result<()> {
    if permissions.is_empty() {
        return Ok(());
    }
    w.create_element("RolePermissions")
        .write_inner_content(|w| {
            for permission in permissions {
                w.create_element("RolePermission")
                    .with_attribute(("Permissions", permission.permissions.to_string().as_str()))
                    .write_text_content(BytesText::new(&permission.role_id))?;
            }
            Ok(())
        })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        Alias, DataTypeDefinition, DataTypeField, LocalizedText, ModelTableEntry, NodeBase, NodeId,
        QualifiedName, Reference, ReleaseStatus, RolePermission, UADataType, UAMethod, UANode,
        UAObject, UAObjectType, UAReferenceType, UAVariable, UAVariableType, XmlExtras,
    };
    use crate::xml::{read_nodeset, read_nodeset_with_report};

    const MINIMAL: &str = include_str!("../../tests/fixtures/minimal_nodeset2.xml");

    fn base(id: u32, name: &str) -> NodeBase {
        NodeBase::new(NodeId::numeric(1, id), QualifiedName::new(1, name))
    }

    fn reference(reference_type: &str, is_forward: bool, target: NodeId) -> Reference {
        Reference {
            reference_type: reference_type.into(),
            is_forward,
            target,
        }
    }

    #[test]
    fn writes_expected_document() {
        let mut object_base = NodeBase::new(
            NodeId::numeric(1, 1),
            QualifiedName::new(1, r#"Pump & "Motor""#),
        );
        object_base.display_name = LocalizedText::new("Pump");
        object_base.description = Some(LocalizedText {
            locale: Some("en".into()),
            text: "Main <pump>".into(),
        });
        object_base.references = vec![
            reference("Organizes", false, NodeId::numeric(0, 85)),
            reference("HasComponent", true, NodeId::numeric(1, 2)),
        ];
        let set = NodeSet {
            namespace_uris: vec!["urn:a&b".into()],
            aliases: vec![Alias {
                alias: "HasComponent".into(),
                node_id: NodeId::numeric(0, 47),
            }],
            nodes: vec![
                UANode::Object(UAObject {
                    base: object_base,
                    parent_node_id: Some(NodeId::numeric(0, 85)),
                    event_notifier: 1,
                }),
                UANode::Variable(UAVariable {
                    base: base(2, "Speed"),
                    parent_node_id: None,
                    data_type: "Double".into(),
                    value_rank: -1,
                    array_dimensions: None,
                    access_level: 1,
                    user_access_level: defaults::ACCESS_LEVEL,
                    historizing: false,
                    minimum_sampling_interval: None,
                    value: None,
                }),
            ],
            ..NodeSet::default()
        };

        let expected = r#"<?xml version="1.0" encoding="utf-8"?>
<UANodeSet xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:xsd="http://www.w3.org/2001/XMLSchema" xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris>
    <Uri>urn:a&amp;b</Uri>
  </NamespaceUris>
  <Aliases>
    <Alias Alias="HasComponent">i=47</Alias>
  </Aliases>
  <UAObject NodeId="ns=1;i=1" BrowseName="1:Pump &amp; &quot;Motor&quot;" ParentNodeId="i=85" EventNotifier="1">
    <DisplayName>Pump</DisplayName>
    <Description Locale="en">Main &lt;pump&gt;</Description>
    <References>
      <Reference ReferenceType="Organizes" IsForward="false">i=85</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=2</Reference>
    </References>
  </UAObject>
  <UAVariable NodeId="ns=1;i=2" BrowseName="1:Speed" DataType="Double">
    <DisplayName>Speed</DisplayName>
  </UAVariable>
</UANodeSet>
"#;
        assert_eq!(write_nodeset(&set), expected);
    }

    const RICH: &str = include_str!("../../tests/fixtures/rich_nodeset2.xml");

    fn attr(name: &str, value: &str) -> (String, String) {
        (name.into(), value.into())
    }

    fn localized(locale: &str, text: &str) -> LocalizedText {
        LocalizedText {
            locale: Some(locale.into()),
            text: text.into(),
        }
    }

    /// 追加で保持するようになった内容（メタデータ・値・定義・未対応の XML）を含む NodeSet
    fn extended_nodeset() -> NodeSet {
        let mut model = ModelTableEntry::new("urn:m");
        model.xml_schema_uri = Some("urn:m/Types.xsd".into());
        model.version = Some("1.0".into());
        model.publication_date = Some("2025-01-01T00:00:00Z".into());
        model.model_version = Some("1.0.0".into());
        model.role_permissions = vec![RolePermission {
            role_id: "i=15656".into(),
            permissions: 1,
        }];
        model.required_models = vec![ModelTableEntry::new("http://opcfoundation.org/UA/")];
        model.extras = XmlExtras {
            attributes: vec![attr("AccessRestrictions", "1")],
            elements: vec!["<Note>n</Note>".into()],
        };

        let mut var_base = base(1, "Speed");
        var_base.additional_display_names = vec![localized("de", "Drehzahl")];
        var_base.description = Some(LocalizedText::new("Rotational speed"));
        var_base.additional_descriptions = vec![localized("de", "Drehzahl")];
        var_base.symbolic_name = Some("Speed_".into());
        var_base.release_status = ReleaseStatus::Draft;
        var_base.categories = vec!["A & B".into(), "C".into()];
        var_base.documentation = Some("https://example.com/doc".into());
        var_base.references = vec![reference("HasTypeDefinition", true, NodeId::numeric(0, 63))];
        var_base.role_permissions = vec![RolePermission {
            role_id: "i=15656".into(),
            permissions: 3,
        }];
        var_base.extras = XmlExtras {
            attributes: vec![attr("v:Hint", "<x>")],
            elements: vec!["<Extensions><Extension><Foo a=\"1\"/></Extension></Extensions>".into()],
        };

        let mut field = DataTypeField::new("Off");
        field.symbolic_name = Some("Off_".into());
        field.data_type = "Int32".into();
        field.value_rank = 1;
        field.array_dimensions = Some("2".into());
        field.max_string_length = 8;
        field.value = Some(0);
        field.is_optional = true;
        field.allow_sub_types = true;
        field.display_names = vec![localized("en", "Off")];
        field.descriptions = vec![LocalizedText::new("Stopped")];
        field.extras = XmlExtras {
            attributes: vec![attr("Tag", "t")],
            elements: vec!["<Documentation>d</Documentation>".into()],
        };
        let mut definition = DataTypeDefinition::new("1:Mode");
        definition.symbolic_name = Some("Mode_".into());
        definition.is_union = true;
        definition.is_option_set = true;
        definition.fields = vec![field, DataTypeField::new("On")];
        definition.extras.attributes = vec![attr("BaseType", "Enumeration")];

        NodeSet {
            namespace_uris: vec!["urn:m".into()],
            models: vec![model],
            aliases: Vec::new(),
            nodes: vec![
                UANode::Variable(UAVariable {
                    base: var_base,
                    parent_node_id: None,
                    data_type: "Double".into(),
                    value_rank: -1,
                    array_dimensions: None,
                    access_level: 3,
                    user_access_level: 3,
                    historizing: true,
                    minimum_sampling_interval: Some("100".into()),
                    value: Some("<uax:Double>1.5</uax:Double>".into()),
                }),
                UANode::DataType(UADataType {
                    base: base(2, "Mode"),
                    is_abstract: false,
                    definition: Some(definition),
                }),
                UANode::Method(UAMethod {
                    base: base(3, "Start"),
                    parent_node_id: None,
                    executable: true,
                    method_declaration_id: Some(NodeId::numeric(1, 9)),
                }),
                UANode::ReferenceType(UAReferenceType {
                    base: base(4, "Drives"),
                    is_abstract: false,
                    symmetric: false,
                    inverse_name: Some(localized("en", "DrivenBy")),
                    additional_inverse_names: vec![localized("de", "AngetriebenVon")],
                }),
                UANode::VariableType(UAVariableType {
                    base: base(5, "VT"),
                    data_type: "i=24".into(),
                    value_rank: -1,
                    array_dimensions: None,
                    is_abstract: false,
                    value: Some(String::new()),
                }),
            ],
            extras: XmlExtras {
                attributes: vec![
                    attr("xmlns:uax", "http://opcfoundation.org/UA/2008/02/Types.xsd"),
                    attr("xmlns:v", "urn:v"),
                    attr("LastModified", "2025-01-01T00:00:00Z"),
                ],
                elements: vec![
                    "<Extensions>\n    <Extension/>\n  </Extensions>".into(),
                    "<UAView NodeId=\"ns=1;i=6\" BrowseName=\"1:V\"/>".into(),
                ],
            },
            comments: Vec::new(),
        }
    }

    #[test]
    fn writes_kept_content_in_schema_order() {
        let expected = r#"<?xml version="1.0" encoding="utf-8"?>
<UANodeSet xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:xsd="http://www.w3.org/2001/XMLSchema" xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd" xmlns:uax="http://opcfoundation.org/UA/2008/02/Types.xsd" xmlns:v="urn:v" LastModified="2025-01-01T00:00:00Z">
  <NamespaceUris>
    <Uri>urn:m</Uri>
  </NamespaceUris>
  <Models>
    <Model ModelUri="urn:m" XmlSchemaUri="urn:m/Types.xsd" Version="1.0" PublicationDate="2025-01-01T00:00:00Z" ModelVersion="1.0.0" AccessRestrictions="1">
      <RolePermissions>
        <RolePermission Permissions="1">i=15656</RolePermission>
      </RolePermissions>
      <RequiredModel ModelUri="http://opcfoundation.org/UA/"/>
      <Note>n</Note>
    </Model>
  </Models>
  <Extensions>
    <Extension/>
  </Extensions>
  <UAView NodeId="ns=1;i=6" BrowseName="1:V"/>
  <UAVariable NodeId="ns=1;i=1" BrowseName="1:Speed" SymbolicName="Speed_" ReleaseStatus="Draft" DataType="Double" AccessLevel="3" UserAccessLevel="3" Historizing="true" MinimumSamplingInterval="100" v:Hint="&lt;x&gt;">
    <DisplayName>Speed</DisplayName>
    <DisplayName Locale="de">Drehzahl</DisplayName>
    <Description>Rotational speed</Description>
    <Description Locale="de">Drehzahl</Description>
    <Category>A &amp; B</Category>
    <Category>C</Category>
    <Documentation>https://example.com/doc</Documentation>
    <References>
      <Reference ReferenceType="HasTypeDefinition">i=63</Reference>
    </References>
    <RolePermissions>
      <RolePermission Permissions="3">i=15656</RolePermission>
    </RolePermissions>
    <Extensions><Extension><Foo a="1"/></Extension></Extensions>
    <Value>
      <uax:Double>1.5</uax:Double>
    </Value>
  </UAVariable>
  <UADataType NodeId="ns=1;i=2" BrowseName="1:Mode">
    <DisplayName>Mode</DisplayName>
    <Definition Name="1:Mode" SymbolicName="Mode_" IsUnion="true" IsOptionSet="true" BaseType="Enumeration">
      <Field Name="Off" SymbolicName="Off_" DataType="Int32" ValueRank="1" ArrayDimensions="2" MaxStringLength="8" Value="0" IsOptional="true" AllowSubTypes="true" Tag="t">
        <DisplayName Locale="en">Off</DisplayName>
        <Description>Stopped</Description>
        <Documentation>d</Documentation>
      </Field>
      <Field Name="On"/>
    </Definition>
  </UADataType>
  <UAMethod NodeId="ns=1;i=3" BrowseName="1:Start" MethodDeclarationId="ns=1;i=9">
    <DisplayName>Start</DisplayName>
  </UAMethod>
  <UAReferenceType NodeId="ns=1;i=4" BrowseName="1:Drives">
    <DisplayName>Drives</DisplayName>
    <InverseName Locale="en">DrivenBy</InverseName>
    <InverseName Locale="de">AngetriebenVon</InverseName>
  </UAReferenceType>
  <UAVariableType NodeId="ns=1;i=5" BrowseName="1:VT">
    <DisplayName>VT</DisplayName>
    <Value/>
  </UAVariableType>
</UANodeSet>
"#;
        let set = extended_nodeset();
        let xml = write_nodeset(&set);
        assert_eq!(xml, expected);
        assert_eq!(read_nodeset(&xml).unwrap(), set);
    }

    #[test]
    fn root_extras_override_default_namespace_declarations() {
        let set = NodeSet {
            extras: XmlExtras {
                attributes: vec![attr("xmlns:xsd", "urn:custom-xsd")],
                elements: Vec::new(),
            },
            ..NodeSet::default()
        };
        let xml = write_nodeset(&set);
        assert_eq!(xml.matches("xmlns:xsd=").count(), 1, "{xml}");
        assert!(xml.contains(r#"xmlns:xsd="urn:custom-xsd""#));
        assert_eq!(read_nodeset(&xml).unwrap(), set);
    }

    #[test]
    fn round_trips_rich_fixture_without_losing_content() {
        let (set, report) = read_nodeset_with_report(RICH).unwrap();
        assert!(report.dropped.is_empty());
        let rewritten = write_nodeset(&set);
        let (reread, report) = read_nodeset_with_report(&rewritten).unwrap();
        assert!(report.dropped.is_empty());
        assert_eq!(reread, set, "xml:\n{rewritten}");
        assert_eq!(write_nodeset(&reread), rewritten);
    }

    #[test]
    fn writes_empty_nodeset_as_empty_root() {
        let xml = write_nodeset(&NodeSet::default());
        assert!(xml.starts_with("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<UANodeSet "));
        assert!(xml.ends_with("/>\n"));
        assert!(!xml.contains("NamespaceUris"));
        assert!(!xml.contains("Aliases"));
        assert_eq!(read_nodeset(&xml).unwrap(), NodeSet::default());
    }

    #[test]
    fn omits_default_attributes() {
        let set = NodeSet {
            nodes: vec![
                UANode::Variable(UAVariable {
                    base: base(1, "V"),
                    parent_node_id: None,
                    data_type: "i=24".into(),
                    value_rank: -1,
                    array_dimensions: None,
                    access_level: 1,
                    user_access_level: defaults::ACCESS_LEVEL,
                    historizing: false,
                    minimum_sampling_interval: None,
                    value: None,
                }),
                UANode::Method(UAMethod {
                    base: base(2, "M"),
                    parent_node_id: None,
                    executable: true,
                    method_declaration_id: None,
                }),
                UANode::ReferenceType(UAReferenceType {
                    base: base(3, "R"),
                    is_abstract: false,
                    symmetric: false,
                    inverse_name: None,
                    additional_inverse_names: Vec::new(),
                }),
            ],
            ..NodeSet::default()
        };
        let xml = write_nodeset(&set);
        for attribute in [
            "DataType",
            "ValueRank",
            "AccessLevel",
            "Executable",
            "IsAbstract",
            "Symmetric",
            "ParentNodeId",
            "EventNotifier",
            "<References",
            "<InverseName",
            "<Description",
            "UserAccessLevel",
            "Historizing",
            "ReleaseStatus",
            "SymbolicName",
            "MethodDeclarationId",
            "<Value",
            "<Definition",
            "<Category",
            "<Documentation",
            "<RolePermissions",
            "<Models",
        ] {
            assert!(
                !xml.contains(attribute),
                "{attribute} should be omitted:\n{xml}"
            );
        }
    }

    /// 全ノードクラス・全オプション属性を既定値以外で持つ NodeSet
    fn rich_nodeset() -> NodeSet {
        let mut localized = base(1, "ObjType");
        localized.display_name = LocalizedText {
            locale: Some("ja".into()),
            text: "オブジェクト型".into(),
        };
        localized.references = vec![reference("HasSubtype", false, NodeId::numeric(0, 58))];
        NodeSet {
            namespace_uris: vec!["urn:one".into(), "urn:two".into()],
            aliases: vec![
                Alias {
                    alias: "Boolean".into(),
                    node_id: NodeId::numeric(0, 1),
                },
                Alias {
                    alias: "HasSubtype".into(),
                    node_id: NodeId::numeric(0, 45),
                },
            ],
            nodes: vec![
                UANode::ObjectType(UAObjectType {
                    base: localized,
                    is_abstract: true,
                }),
                UANode::VariableType(UAVariableType {
                    base: base(2, "VarType"),
                    data_type: "Boolean".into(),
                    value_rank: 1,
                    array_dimensions: Some("4".into()),
                    is_abstract: true,
                    value: None,
                }),
                UANode::DataType(UADataType {
                    base: base(3, "DT"),
                    is_abstract: true,
                    definition: None,
                }),
                UANode::ReferenceType(UAReferenceType {
                    base: base(4, "Drives"),
                    is_abstract: true,
                    symmetric: true,
                    inverse_name: Some(LocalizedText {
                        locale: Some("en".into()),
                        text: "DrivenBy".into(),
                    }),
                    additional_inverse_names: Vec::new(),
                }),
                UANode::Object(UAObject {
                    base: base(5, "Obj"),
                    parent_node_id: None,
                    event_notifier: 0,
                }),
                UANode::Variable(UAVariable {
                    base: base(6, "Var"),
                    parent_node_id: Some(NodeId::numeric(1, 5)),
                    data_type: "ns=1;i=3".into(),
                    value_rank: 2,
                    array_dimensions: Some("2,3".into()),
                    access_level: 3,
                    user_access_level: defaults::ACCESS_LEVEL,
                    historizing: false,
                    minimum_sampling_interval: None,
                    value: None,
                }),
                UANode::Method(UAMethod {
                    base: base(7, "Start"),
                    parent_node_id: Some(NodeId::string(1, "Obj;x")),
                    executable: false,
                    method_declaration_id: None,
                }),
                UANode::VariableType(UAVariableType {
                    base: base(8, "DefaultVarType"),
                    data_type: "i=24".into(),
                    value_rank: -1,
                    array_dimensions: None,
                    is_abstract: false,
                    value: None,
                }),
            ],
            ..NodeSet::default()
        }
    }

    #[test]
    fn round_trips_every_node_class() {
        let set = rich_nodeset();
        let xml = write_nodeset(&set);
        assert_eq!(read_nodeset(&xml).unwrap(), set, "xml:\n{xml}");
    }

    #[test]
    fn round_trips_minimal_fixture() {
        let set = read_nodeset(MINIMAL).unwrap();
        let rewritten = write_nodeset(&set);
        assert_eq!(read_nodeset(&rewritten).unwrap(), set);
        // 2 回目以降の書き出しは安定している
        assert_eq!(write_nodeset(&read_nodeset(&rewritten).unwrap()), rewritten);
    }

    #[test]
    fn keeps_the_namespaces_declared_on_the_value_element() {
        let xml = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <UAVariable NodeId="ns=1;i=1" BrowseName="1:A"><DisplayName>A</DisplayName>
    <Value xmlns:uax="http://opcfoundation.org/UA/2008/02/Types.xsd"><uax:String>hi</uax:String></Value></UAVariable>
  <UAVariableType NodeId="ns=1;i=2" BrowseName="1:B"><DisplayName>B</DisplayName>
    <Value xmlns="urn:a&amp;b"><!-- <c> --><X><Y/></X></Value></UAVariableType>
</UANodeSet>"#;
        let set = read_nodeset(xml).unwrap();
        let written = write_nodeset(&set);
        assert!(
            written.contains(r#"<uax:String xmlns:uax="http://opcfoundation.org/UA/2008/02/Types.xsd">hi</uax:String>"#),
            "{written}"
        );
        assert!(
            written.contains(r#"<!-- <c> --><X xmlns="urn:a&amp;b"><Y/></X>"#),
            "{written}"
        );
        assert_eq!(read_nodeset(&written).unwrap(), set);
    }

    #[test]
    fn keeps_comments_before_the_root_and_before_nodes() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<?xml-stylesheet href="a.xsl"?>
<!--
 * License <text> & more
-->
<!-- 2 -->
<UANodeSet xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:xsd="http://www.w3.org/2001/XMLSchema" xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <!-- Pumps -->
  <!-- the first one -->
  <UAObject NodeId="ns=1;i=1" BrowseName="1:A">
    <DisplayName>A</DisplayName>
  </UAObject>
  <UAObject NodeId="ns=1;i=2" BrowseName="1:B">
    <DisplayName>B</DisplayName>
  </UAObject>
</UANodeSet>
"#;
        let (set, report) = read_nodeset_with_report(xml).unwrap();
        assert_eq!(write_nodeset(&set), xml);
        assert!(report.dropped.is_empty());
    }

    #[test]
    fn writes_kept_elements_where_the_schema_puts_them() {
        let xml = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd" xmlns:u="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:a</Uri></NamespaceUris>
  <u:ServerUris><Uri>urn:s</Uri></u:ServerUris>
  <Models><Model ModelUri="urn:a"/></Models>
  <Aliases><Alias Alias="Double">i=11</Alias></Aliases>
  <Extensions><Extension/></Extensions>
  <UAVariable NodeId="ns=1;i=1" BrowseName="1:A"><DisplayName>A</DisplayName>
    <Extensions><Extension/></Extensions><Value><Double>1</Double></Value><Translation><Text>t</Text></Translation></UAVariable>
</UANodeSet>"#;
        let set = read_nodeset(xml).unwrap();
        let written = write_nodeset(&set);
        let positions: Vec<usize> = [
            "<NamespaceUris>",
            "<u:ServerUris>",
            "<Models>",
            "<Aliases>",
            "\n  <Extensions>",
            "<UAVariable ",
            "\n    <Extensions>",
            "<Value>",
            "<Translation>",
        ]
        .iter()
        .map(|part| written.find(part).expect(part))
        .collect();
        assert!(positions.is_sorted(), "{positions:?}\n{written}");
        assert_eq!(read_nodeset(&written).unwrap(), set);
    }

    #[test]
    fn leaves_out_characters_xml_does_not_allow() {
        let mut variable = base(1, "A");
        variable.display_name = LocalizedText::new("a\u{b}b\u{0}\tc\nd\u{ffff}😀");
        variable.symbolic_name = Some("S\u{1f}".into());
        let set = NodeSet {
            nodes: vec![UANode::Variable(UAVariable {
                base: variable,
                parent_node_id: None,
                data_type: "String".into(),
                value_rank: -1,
                array_dimensions: None,
                access_level: 1,
                user_access_level: 1,
                historizing: false,
                minimum_sampling_interval: None,
                value: Some(crate::xml::variant::scalar_value_xml("String", "x\u{b}y").unwrap()),
            })],
            ..NodeSet::default()
        };
        let xml = write_nodeset(&set);
        assert!(
            xml.contains("<DisplayName>ab\tc\nd😀</DisplayName>"),
            "{xml}"
        );
        assert!(xml.contains(r#"SymbolicName="S""#), "{xml}");
        assert!(xml.contains(">xy</String>"), "{xml}");
    }
}
