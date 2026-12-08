//! 開いている NodeSet と別の NodeSet のノードの違い

use std::collections::{BTreeSet, HashMap};

use serde::Serialize;

use super::graph::reference_type_name;
use super::new_nodeset::standard_alias_name;
use super::{
    DataTypeDefinition, DataTypeField, LocalizedText, NodeBase, NodeClass, NodeId, NodeSet,
    QualifiedName, UANode, XmlExtras, OPC_UA_NAMESPACE_URI,
};

/// ノードの違いの種類（比べたファイルから見た、開いている NodeSet の変化）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DiffKind {
    /// 開いている NodeSet にだけある
    Added,
    /// 比べたファイルにだけある
    Removed,
    /// 両方にあり、属性か参照が違う
    Changed,
}

/// 属性・参照 1 つの違い（`before` は比べたファイル、`after` は開いている NodeSet）
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttributeChange {
    pub attribute: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}

/// ノード 1 つの違い
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeDiff {
    pub kind: DiffKind,
    /// 開いている NodeSet の表記の NodeId（その名前空間が無ければ `nsu=<URI>;...`）
    pub node_id: String,
    pub node_class: NodeClass,
    pub browse_name: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<AttributeChange>,
}

/// `other`（比べたファイル）から見た `current`（開いている NodeSet）のノードの違い。
///
/// - ノードは名前空間 URI と識別子で対応付ける（名前空間の番号が違っても同じノードとみなす）
/// - NodeId・BrowseName・参照型・DataType は開いている NodeSet の表記に揃えて比べ、示す
/// - 並びは開いている NodeSet の順（追加・変更）、続いて比べたファイルの順（削除）
/// - Value は XML の行頭・行末の空白を除いて比べる（Value の中の NodeId は読み替えない）
pub fn diff_nodesets(current: &NodeSet, other: &NodeSet) -> Vec<NodeDiff> {
    let mine = Notation::new(current, current);
    let theirs = Notation::new(other, current);
    let mut unmatched: HashMap<String, &UANode> = other
        .nodes
        .iter()
        .map(|node| (theirs.node_id(node.node_id()), node))
        .collect();

    let mut diffs = Vec::new();
    for node in &current.nodes {
        let node_id = mine.node_id(node.node_id());
        match unmatched.remove(&node_id) {
            None => diffs.push(mine.entry(DiffKind::Added, node_id, node, Vec::new())),
            Some(before) => {
                let changes = compare(theirs.describe(before), mine.describe(node));
                if !changes.is_empty() {
                    diffs.push(mine.entry(DiffKind::Changed, node_id, node, changes));
                }
            }
        }
    }
    for node in &other.nodes {
        let node_id = theirs.node_id(node.node_id());
        if unmatched.remove(&node_id).is_some() {
            diffs.push(theirs.entry(DiffKind::Removed, node_id, node, Vec::new()));
        }
    }
    diffs
}

/// 比べるための、ノードの属性（名前と表記。無ければ `None`）と参照の一覧
struct Description {
    attributes: Vec<(String, Option<String>)>,
    references: BTreeSet<String>,
}

/// 属性の違い（開いている NodeSet の並び。比べたファイルにだけある属性は、その直前の属性の後）と参照の違い
fn compare(before: Description, after: Description) -> Vec<AttributeChange> {
    let in_after = |name: &str| after.attributes.iter().any(|(n, _)| n == name);
    let position = |name: &str| before.attributes.iter().position(|(n, _)| n == name);
    let only_before = |from: usize| {
        before.attributes[from..]
            .iter()
            .take_while(|(n, _)| !in_after(n))
            .map(|(n, _)| n.as_str())
            .collect::<Vec<_>>()
    };
    let mut names = only_before(0);
    for (name, _) in &after.attributes {
        names.push(name);
        if let Some(index) = position(name) {
            names.extend(only_before(index + 1));
        }
    }

    let value = |list: &[(String, Option<String>)], name: &str| {
        list.iter()
            .find(|(n, _)| n == name)
            .and_then(|(_, v)| v.clone())
    };
    let mut changes: Vec<AttributeChange> = names
        .into_iter()
        .filter_map(|name| {
            let old = value(&before.attributes, name);
            let new = value(&after.attributes, name);
            (old != new).then(|| AttributeChange {
                attribute: name.to_string(),
                before: old,
                after: new,
            })
        })
        .collect();
    let reference = |before: Option<&String>, after: Option<&String>| AttributeChange {
        attribute: "Reference".into(),
        before: before.cloned(),
        after: after.cloned(),
    };
    changes.extend(
        before
            .references
            .difference(&after.references)
            .map(|r| reference(Some(r), None)),
    );
    changes.extend(
        after
            .references
            .difference(&before.references)
            .map(|r| reference(None, Some(r))),
    );
    changes
}

/// 1 つの NodeSet の NodeId などを、開いている NodeSet の表記で書く
struct Notation<'a> {
    set: &'a NodeSet,
    current: &'a NodeSet,
}

impl<'a> Notation<'a> {
    fn new(set: &'a NodeSet, current: &'a NodeSet) -> Self {
        Self { set, current }
    }

    fn entry(
        &self,
        kind: DiffKind,
        node_id: String,
        node: &UANode,
        changes: Vec<AttributeChange>,
    ) -> NodeDiff {
        NodeDiff {
            kind,
            node_id,
            node_class: node.node_class(),
            browse_name: self.qualified_name(&node.base().browse_name),
            changes,
        }
    }

    /// 名前空間の番号の URI（範囲外なら `None`）
    fn uri(&self, namespace_index: u16) -> Option<&'a str> {
        match namespace_index {
            0 => Some(OPC_UA_NAMESPACE_URI),
            n => self
                .set
                .namespace_uris
                .get(usize::from(n) - 1)
                .map(String::as_str),
        }
    }

    /// 開いている NodeSet での名前空間の番号（範囲外なら元の番号）、または開いている NodeSet に無い URI
    fn namespace(&self, namespace_index: u16) -> Result<u16, &'a str> {
        let Some(uri) = self.uri(namespace_index) else {
            return Ok(namespace_index);
        };
        if uri == OPC_UA_NAMESPACE_URI {
            return Ok(0);
        }
        self.current
            .namespace_uris
            .iter()
            .position(|u| u == uri)
            .and_then(|i| u16::try_from(i + 1).ok())
            .ok_or(uri)
    }

    fn node_id(&self, id: &NodeId) -> String {
        let with_namespace = |namespace_index| NodeId {
            namespace_index,
            identifier: id.identifier.clone(),
        };
        match self.namespace(id.namespace_index) {
            Ok(index) => with_namespace(index).to_string(),
            Err(uri) => format!("nsu={uri};{}", with_namespace(0)),
        }
    }

    fn qualified_name(&self, name: &QualifiedName) -> String {
        match self.namespace(name.namespace_index) {
            Ok(index) => QualifiedName::new(index, name.name.clone()).to_string(),
            Err(uri) => format!("{uri}:{}", name.name),
        }
    }

    /// 参照型・DataType（Alias 名 または NodeId 文字列）を、開いている NodeSet の Alias 名、標準の名前、NodeId の順に書く
    fn type_ref(&self, raw: &str) -> String {
        let Ok(id) = self.set.resolve_node_id(raw) else {
            return raw.trim().to_string();
        };
        let text = self.node_id(&id);
        if let Some(alias) = self
            .current
            .aliases
            .iter()
            .find(|alias| alias.node_id.to_string() == text)
        {
            return alias.alias.clone();
        }
        NodeId::parse(&text)
            .ok()
            .as_ref()
            .and_then(standard_alias_name)
            .map_or_else(|| reference_type_name(&text), String::from)
    }

    fn describe(&self, node: &UANode) -> Description {
        let base = node.base();
        let mut attributes = Attributes::default();
        attributes.add("NodeClass", Some(format!("{:?}", node.node_class())));
        self.describe_base(base, &mut attributes);
        match node {
            UANode::Object(n) => {
                attributes.add(
                    "ParentNodeId",
                    n.parent_node_id.as_ref().map(|id| self.node_id(id)),
                );
                attributes.add("EventNotifier", Some(n.event_notifier.to_string()));
            }
            UANode::Variable(n) => {
                attributes.add(
                    "ParentNodeId",
                    n.parent_node_id.as_ref().map(|id| self.node_id(id)),
                );
                attributes.add("DataType", Some(self.type_ref(&n.data_type)));
                attributes.add("ValueRank", Some(n.value_rank.to_string()));
                attributes.add("ArrayDimensions", n.array_dimensions.clone());
                attributes.add("AccessLevel", Some(n.access_level.to_string()));
                attributes.add("UserAccessLevel", Some(n.user_access_level.to_string()));
                attributes.add("Historizing", Some(n.historizing.to_string()));
                attributes.add(
                    "MinimumSamplingInterval",
                    n.minimum_sampling_interval.clone(),
                );
                attributes.add("Value", n.value.as_deref().map(normalize_xml));
            }
            UANode::Method(n) => {
                attributes.add(
                    "ParentNodeId",
                    n.parent_node_id.as_ref().map(|id| self.node_id(id)),
                );
                attributes.add("Executable", Some(n.executable.to_string()));
                attributes.add(
                    "MethodDeclarationId",
                    n.method_declaration_id.as_ref().map(|id| self.node_id(id)),
                );
            }
            UANode::ObjectType(n) => {
                attributes.add("IsAbstract", Some(n.is_abstract.to_string()));
            }
            UANode::VariableType(n) => {
                attributes.add("DataType", Some(self.type_ref(&n.data_type)));
                attributes.add("ValueRank", Some(n.value_rank.to_string()));
                attributes.add("ArrayDimensions", n.array_dimensions.clone());
                attributes.add("IsAbstract", Some(n.is_abstract.to_string()));
                attributes.add("Value", n.value.as_deref().map(normalize_xml));
            }
            UANode::DataType(n) => {
                attributes.add("IsAbstract", Some(n.is_abstract.to_string()));
                if let Some(definition) = &n.definition {
                    self.describe_definition(definition, &mut attributes);
                }
            }
            UANode::ReferenceType(n) => {
                attributes.add("IsAbstract", Some(n.is_abstract.to_string()));
                attributes.add("Symmetric", Some(n.symmetric.to_string()));
                attributes.add(
                    "InverseName",
                    texts(n.inverse_name.iter().chain(&n.additional_inverse_names)),
                );
            }
        }
        describe_extras(&base.extras, &mut attributes);
        let references = base
            .references
            .iter()
            .map(|r| {
                let arrow = if r.is_forward { "→" } else { "←" };
                format!(
                    "{} {arrow} {}",
                    self.type_ref(&r.reference_type),
                    self.node_id(&r.target)
                )
            })
            .collect();
        Description {
            attributes: attributes.0,
            references,
        }
    }

    fn describe_base(&self, base: &NodeBase, attributes: &mut Attributes) {
        attributes.add("BrowseName", Some(self.qualified_name(&base.browse_name)));
        attributes.add(
            "DisplayName",
            texts(std::iter::once(&base.display_name).chain(&base.additional_display_names)),
        );
        attributes.add(
            "Description",
            texts(base.description.iter().chain(&base.additional_descriptions)),
        );
        attributes.add("SymbolicName", base.symbolic_name.clone());
        attributes.add("ReleaseStatus", Some(base.release_status.to_string()));
        attributes.add("Category", joined(base.categories.iter().cloned()));
        attributes.add("Documentation", base.documentation.clone());
        attributes.add("WriteMask", Some(base.write_mask.to_string()));
        attributes.add("UserWriteMask", Some(base.user_write_mask.to_string()));
        attributes.add(
            "AccessRestrictions",
            base.access_restrictions.map(|value| value.to_string()),
        );
        attributes.add(
            "RolePermissions",
            joined(
                base.role_permissions
                    .iter()
                    .map(|p| format!("{}={}", self.type_ref(&p.role_id), p.permissions)),
            ),
        );
    }

    fn describe_definition(&self, definition: &DataTypeDefinition, attributes: &mut Attributes) {
        let name = QualifiedName::parse(&definition.name)
            .map_or_else(|_| definition.name.clone(), |q| self.qualified_name(&q));
        let flags = [
            (definition.is_union, "IsUnion".to_string()),
            (definition.is_option_set, "IsOptionSet".to_string()),
        ];
        let symbolic = definition
            .symbolic_name
            .as_ref()
            .map(|s| (true, format!("SymbolicName={s}")));
        let header = std::iter::once(name)
            .chain(
                flags
                    .into_iter()
                    .chain(symbolic)
                    .filter(|(on, _)| *on)
                    .map(|(_, s)| s),
            )
            .collect::<Vec<_>>()
            .join(", ");
        attributes.add("Definition", Some(header));
        for field in &definition.fields {
            attributes.add(&format!("Field {}", field.name), Some(self.field(field)));
        }
        describe_extras(&definition.extras, attributes);
    }

    fn field(&self, field: &DataTypeField) -> String {
        let mut parts = vec![self.type_ref(&field.data_type)];
        if field.value_rank != super::defaults::VALUE_RANK {
            parts.push(format!("ValueRank={}", field.value_rank));
        }
        if let Some(dimensions) = &field.array_dimensions {
            parts.push(format!("ArrayDimensions={dimensions}"));
        }
        if field.max_string_length != 0 {
            parts.push(format!("MaxStringLength={}", field.max_string_length));
        }
        if let Some(value) = field.value {
            parts.push(format!("Value={value}"));
        }
        if field.is_optional {
            parts.push("IsOptional".into());
        }
        if field.allow_sub_types {
            parts.push("AllowSubTypes".into());
        }
        if let Some(symbolic) = &field.symbolic_name {
            parts.push(format!("SymbolicName={symbolic}"));
        }
        parts.extend(texts(&field.display_names).map(|t| format!("DisplayName={t}")));
        parts.extend(texts(&field.descriptions).map(|t| format!("Description={t}")));
        if !field.extras.is_empty() {
            parts.push(extras_text(&field.extras));
        }
        parts.join(", ")
    }
}

#[derive(Default)]
struct Attributes(Vec<(String, Option<String>)>);

impl Attributes {
    fn add(&mut self, name: &str, value: Option<String>) {
        self.0.push((name.to_string(), value));
    }
}

fn describe_extras(extras: &XmlExtras, attributes: &mut Attributes) {
    attributes.add(
        "Other XML",
        (!extras.is_empty()).then(|| extras_text(extras)),
    );
}

fn extras_text(extras: &XmlExtras) -> String {
    extras
        .attributes
        .iter()
        .map(|(name, value)| format!("{name}=\"{value}\""))
        .chain(extras.elements.iter().map(|e| normalize_xml(e)))
        .collect::<Vec<_>>()
        .join(" ")
}

/// `[locale] text` を `, ` でつなぐ（無ければ `None`）
fn texts<'t>(items: impl IntoIterator<Item = &'t LocalizedText>) -> Option<String> {
    joined(items.into_iter().map(|text| match text.locale.as_deref() {
        Some(locale) if !locale.is_empty() => format!("[{locale}] {}", text.text),
        _ => text.text.clone(),
    }))
}

fn joined(items: impl Iterator<Item = String>) -> Option<String> {
    let items: Vec<String> = items.collect();
    (!items.is_empty()).then(|| items.join(", "))
}

/// XML の各行の前後の空白を除いてつなぐ（インデントや改行の違いを比べない）
fn normalize_xml(xml: &str) -> String {
    xml.lines().map(str::trim).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xml::read_nodeset;

    fn nodeset(namespaces: &[&str], body: &str) -> NodeSet {
        let uris: String = namespaces
            .iter()
            .map(|uri| format!("<Uri>{uri}</Uri>"))
            .collect();
        read_nodeset(&format!(
            r#"<?xml version="1.0" encoding="utf-8"?>
<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris>{uris}</NamespaceUris>
  <Aliases>
    <Alias Alias="Double">i=11</Alias>
    <Alias Alias="Float">i=10</Alias>
    <Alias Alias="HasComponent">i=47</Alias>
  </Aliases>
  {body}
</UANodeSet>"#
        ))
        .unwrap()
    }

    const BOILER: &str = r#"
  <UAObject NodeId="ns=1;i=1" BrowseName="1:Boiler">
    <DisplayName>Boiler</DisplayName>
    <References>
      <Reference ReferenceType="Organizes" IsForward="false">i=85</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=2</Reference>
    </References>
  </UAObject>
  <UAVariable NodeId="ns=1;i=2" BrowseName="1:Temperature" ParentNodeId="ns=1;i=1" DataType="Double">
    <DisplayName>Temperature</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1</Reference>
    </References>
    <Value><Double>1.5</Double></Value>
  </UAVariable>"#;

    fn change(attribute: &str, before: Option<&str>, after: Option<&str>) -> AttributeChange {
        AttributeChange {
            attribute: attribute.into(),
            before: before.map(String::from),
            after: after.map(String::from),
        }
    }

    #[test]
    fn finds_no_differences_between_equal_nodesets() {
        let set = nodeset(&["urn:boiler"], BOILER);
        assert!(diff_nodesets(&set, &set.clone()).is_empty());
    }

    #[test]
    fn lists_added_and_removed_nodes() {
        let current = nodeset(
            &["urn:boiler"],
            r#"<UAObject NodeId="ns=1;i=1" BrowseName="1:Boiler"><DisplayName>Boiler</DisplayName></UAObject>
               <UAObject NodeId="ns=1;i=3" BrowseName="1:Pump"><DisplayName>Pump</DisplayName></UAObject>"#,
        );
        let other = nodeset(
            &["urn:boiler"],
            r#"<UAObject NodeId="ns=1;i=1" BrowseName="1:Boiler"><DisplayName>Boiler</DisplayName></UAObject>
               <UAMethod NodeId="ns=1;i=4" BrowseName="1:Start"><DisplayName>Start</DisplayName></UAMethod>"#,
        );
        assert_eq!(
            diff_nodesets(&current, &other),
            vec![
                NodeDiff {
                    kind: DiffKind::Added,
                    node_id: "ns=1;i=3".into(),
                    node_class: NodeClass::Object,
                    browse_name: "1:Pump".into(),
                    changes: vec![],
                },
                NodeDiff {
                    kind: DiffKind::Removed,
                    node_id: "ns=1;i=4".into(),
                    node_class: NodeClass::Method,
                    browse_name: "1:Start".into(),
                    changes: vec![],
                },
            ]
        );
    }

    #[test]
    fn lists_the_attributes_that_changed() {
        let current = nodeset(
            &["urn:boiler"],
            r#"<UAVariable NodeId="ns=1;i=2" BrowseName="1:Temperature" DataType="Float" AccessLevel="3">
                 <DisplayName Locale="en">Temp</DisplayName>
                 <Description>Water temperature</Description>
                 <Value><Double>2.5</Double></Value>
               </UAVariable>"#,
        );
        let other = nodeset(
            &["urn:boiler"],
            r#"<UAVariable NodeId="ns=1;i=2" BrowseName="1:Temperature" DataType="Double">
                 <DisplayName>Temperature</DisplayName>
                 <Value><Double>1.5</Double></Value>
               </UAVariable>"#,
        );
        let diff = diff_nodesets(&current, &other);
        assert_eq!(diff.len(), 1);
        assert_eq!(diff[0].kind, DiffKind::Changed);
        assert_eq!(diff[0].node_id, "ns=1;i=2");
        assert_eq!(
            diff[0].changes,
            vec![
                change("DisplayName", Some("Temperature"), Some("[en] Temp")),
                change("Description", None, Some("Water temperature")),
                change("DataType", Some("Double"), Some("Float")),
                change("AccessLevel", Some("1"), Some("3")),
                change(
                    "Value",
                    Some("<Double>1.5</Double>"),
                    Some("<Double>2.5</Double>")
                ),
            ]
        );
    }

    #[test]
    fn ignores_differences_in_notation() {
        // 名前空間の番号・Alias・Value の空白が違っても同じものなら違いにしない
        let current = nodeset(&["urn:boiler"], BOILER);
        let other = nodeset(
            &["urn:extra", "urn:boiler"],
            r#"
  <UAObject NodeId="ns=2;i=1" BrowseName="2:Boiler">
    <DisplayName>Boiler</DisplayName>
    <References>
      <Reference ReferenceType="i=47">ns=2;i=2</Reference>
      <Reference ReferenceType="i=35" IsForward="false">i=85</Reference>
    </References>
  </UAObject>
  <UAVariable NodeId="ns=2;i=2" BrowseName="2:Temperature" ParentNodeId="ns=2;i=1" DataType="i=11">
    <DisplayName>Temperature</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=2;i=1</Reference>
    </References>
    <Value>
      <Double>1.5</Double>
    </Value>
  </UAVariable>"#,
        );
        assert_eq!(diff_nodesets(&current, &other), vec![]);
    }

    #[test]
    fn names_standard_types_that_have_no_alias() {
        let variable = |data_type: &str| {
            nodeset(
                &["urn:boiler"],
                &format!(
                    r#"<UAVariable NodeId="ns=1;i=2" BrowseName="1:Stamp" DataType="{data_type}"><DisplayName>Stamp</DisplayName></UAVariable>"#
                ),
            )
        };
        assert_eq!(
            diff_nodesets(&variable("i=13"), &variable("i=12"))[0].changes,
            vec![change("DataType", Some("String"), Some("DateTime"))]
        );
    }

    #[test]
    fn writes_node_ids_of_other_namespaces_with_their_uri() {
        let current = nodeset(&["urn:boiler"], "");
        let other = nodeset(
            &["urn:elsewhere"],
            r#"<UAObject NodeId="ns=1;s=Valve" BrowseName="1:Valve"><DisplayName>Valve</DisplayName></UAObject>"#,
        );
        let diff = diff_nodesets(&current, &other);
        assert_eq!(diff[0].kind, DiffKind::Removed);
        assert_eq!(diff[0].node_id, "nsu=urn:elsewhere;s=Valve");
        assert_eq!(diff[0].browse_name, "urn:elsewhere:Valve");
    }

    #[test]
    fn lists_added_and_removed_references() {
        let current = nodeset(
            &["urn:boiler"],
            r#"<UAObject NodeId="ns=1;i=1" BrowseName="1:Boiler">
                 <DisplayName>Boiler</DisplayName>
                 <References>
                   <Reference ReferenceType="HasComponent">ns=1;i=3</Reference>
                   <Reference ReferenceType="HasTypeDefinition">i=58</Reference>
                 </References>
               </UAObject>"#,
        );
        let other = nodeset(
            &["urn:boiler"],
            r#"<UAObject NodeId="ns=1;i=1" BrowseName="1:Boiler">
                 <DisplayName>Boiler</DisplayName>
                 <References>
                   <Reference ReferenceType="HasTypeDefinition">i=58</Reference>
                   <Reference ReferenceType="Organizes" IsForward="false">i=85</Reference>
                 </References>
               </UAObject>"#,
        );
        assert_eq!(
            diff_nodesets(&current, &other)[0].changes,
            vec![
                change("Reference", Some("Organizes ← i=85"), None),
                change("Reference", None, Some("HasComponent → ns=1;i=3")),
            ]
        );
    }

    #[test]
    fn reports_a_changed_node_class() {
        let current = nodeset(
            &["urn:boiler"],
            r#"<UAVariable NodeId="ns=1;i=1" BrowseName="1:Boiler" DataType="Double"><DisplayName>Boiler</DisplayName></UAVariable>"#,
        );
        let other = nodeset(
            &["urn:boiler"],
            r#"<UAObject NodeId="ns=1;i=1" BrowseName="1:Boiler"><DisplayName>Boiler</DisplayName></UAObject>"#,
        );
        let diff = diff_nodesets(&current, &other);
        assert_eq!(diff[0].kind, DiffKind::Changed);
        assert_eq!(diff[0].node_class, NodeClass::Variable);
        assert_eq!(
            diff[0].changes[0],
            change("NodeClass", Some("Object"), Some("Variable"))
        );
    }

    #[test]
    fn lists_changed_fields_of_a_data_type_definition() {
        let data_type = |fields: &str| {
            nodeset(
                &["urn:boiler"],
                &format!(
                    r#"<UADataType NodeId="ns=1;i=10" BrowseName="1:Point">
                         <DisplayName>Point</DisplayName>
                         <Definition Name="1:Point">{fields}</Definition>
                       </UADataType>"#
                ),
            )
        };
        let current = data_type(
            r#"<Field Name="X" DataType="Double"/><Field Name="Z" DataType="i=11" ValueRank="1"/>"#,
        );
        let other =
            data_type(r#"<Field Name="X" DataType="i=11"/><Field Name="Y" DataType="Float"/>"#);
        assert_eq!(
            diff_nodesets(&current, &other)[0].changes,
            vec![
                change("Field Y", Some("Float"), None),
                change("Field Z", None, Some("Double, ValueRank=1")),
            ]
        );
    }

    #[test]
    fn compares_the_attributes_of_every_node_class() {
        let current = nodeset(
            &["urn:boiler"],
            r#"
  <UAMethod NodeId="ns=1;i=1" BrowseName="1:Start" Executable="false" MethodDeclarationId="ns=1;i=9" SymbolicName="Go" ReleaseStatus="Draft">
    <DisplayName>Start</DisplayName>
    <Category>Control</Category>
    <Documentation>https://example.com/start</Documentation>
    <RolePermissions><RolePermission Permissions="3">i=15656</RolePermission></RolePermissions>
    <Extensions><Extension><Note>new</Note></Extension></Extensions>
  </UAMethod>
  <UAObjectType NodeId="ns=1;i=2" BrowseName="1:BoilerType" IsAbstract="true"><DisplayName>BoilerType</DisplayName></UAObjectType>
  <UAVariableType NodeId="ns=1;i=3" BrowseName="1:LevelType" DataType="Float" ValueRank="1" ArrayDimensions="3" IsAbstract="true">
    <DisplayName>LevelType</DisplayName>
    <Value><ListOfFloat><Float>1</Float></ListOfFloat></Value>
  </UAVariableType>
  <UAReferenceType NodeId="ns=1;i=4" BrowseName="1:Feeds" Symmetric="true">
    <DisplayName>Feeds</DisplayName>
    <InverseName>FedBy</InverseName>
  </UAReferenceType>
  <UAObject NodeId="ns=1;i=5" BrowseName="1:Pump" ParentNodeId="ns=1;i=6" EventNotifier="1"><DisplayName>Pump</DisplayName></UAObject>
  <UADataType NodeId="ns=1;i=7" BrowseName="1:Mode">
    <DisplayName>Mode</DisplayName>
    <Definition Name="1:Mode" IsOptionSet="true" SymbolicName="Modes">
      <Field Name="Auto" Value="1" SymbolicName="AutoMode" IsOptional="true" AllowSubTypes="true" MaxStringLength="5" ArrayDimensions="2">
        <DisplayName>Automatic</DisplayName>
        <Description>Runs alone</Description>
      </Field>
    </Definition>
  </UADataType>"#,
        );
        let other = nodeset(
            &["urn:boiler"],
            r#"
  <UAMethod NodeId="ns=1;i=1" BrowseName="1:Start"><DisplayName>Start</DisplayName></UAMethod>
  <UAObjectType NodeId="ns=1;i=2" BrowseName="1:BoilerType"><DisplayName>BoilerType</DisplayName></UAObjectType>
  <UAVariableType NodeId="ns=1;i=3" BrowseName="1:LevelType" DataType="Float"><DisplayName>LevelType</DisplayName></UAVariableType>
  <UAReferenceType NodeId="ns=1;i=4" BrowseName="1:Feeds"><DisplayName>Feeds</DisplayName></UAReferenceType>
  <UAObject NodeId="ns=1;i=5" BrowseName="1:Pump"><DisplayName>Pump</DisplayName></UAObject>
  <UADataType NodeId="ns=1;i=7" BrowseName="1:Mode">
    <DisplayName>Mode</DisplayName>
    <Definition Name="1:Mode"><Field Name="Auto"/></Definition>
  </UADataType>"#,
        );
        let changed: Vec<Vec<String>> = diff_nodesets(&current, &other)
            .into_iter()
            .map(|diff| diff.changes.into_iter().map(|c| c.attribute).collect())
            .collect();
        let names = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            changed,
            vec![
                names(&[
                    "SymbolicName",
                    "ReleaseStatus",
                    "Category",
                    "Documentation",
                    "RolePermissions",
                    "Executable",
                    "MethodDeclarationId",
                    "Other XML",
                ]),
                names(&["IsAbstract"]),
                names(&["ValueRank", "ArrayDimensions", "IsAbstract", "Value"]),
                names(&["Symmetric", "InverseName"]),
                names(&["ParentNodeId", "EventNotifier"]),
                names(&["Definition", "Field Auto"]),
            ]
        );
        let mode = diff_nodesets(&current, &other).pop().unwrap();
        assert_eq!(
            mode.changes[1].after.as_deref(),
            Some(
                "i=24, ArrayDimensions=2, MaxStringLength=5, Value=1, IsOptional, AllowSubTypes, \
                 SymbolicName=AutoMode, DisplayName=Automatic, Description=Runs alone"
            )
        );
        assert_eq!(
            mode.changes[0].after.as_deref(),
            Some("1:Mode, IsOptionSet, SymbolicName=Modes")
        );
    }

    #[test]
    fn keeps_node_ids_whose_namespace_index_is_out_of_range() {
        let current = nodeset(
            &[],
            r#"<UAObject NodeId="ns=4;i=1" BrowseName="4:Odd"><DisplayName>Odd</DisplayName></UAObject>"#,
        );
        let diff = diff_nodesets(&current, &nodeset(&[], ""));
        assert_eq!(diff[0].node_id, "ns=4;i=1");
        assert_eq!(diff[0].browse_name, "4:Odd");
    }

    #[test]
    fn serializes_for_the_frontend() {
        let diff = NodeDiff {
            kind: DiffKind::Changed,
            node_id: "ns=1;i=1".into(),
            node_class: NodeClass::Object,
            browse_name: "1:Boiler".into(),
            changes: vec![change("Description", None, Some("Hot"))],
        };
        assert_eq!(
            serde_json::to_value(&diff).unwrap(),
            serde_json::json!({
                "kind": "changed",
                "nodeId": "ns=1;i=1",
                "nodeClass": "Object",
                "browseName": "1:Boiler",
                "changes": [{ "attribute": "Description", "after": "Hot" }],
            })
        );
    }
}
