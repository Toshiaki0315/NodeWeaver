//! 型（ObjectType / VariableType）からのインスタンス生成。
//! 型と、その上位の型・実装する Interface（HasInterface）が持つ Mandatory なインスタンス宣言を、子孫まで複製する。
//! 型と宣言は編集中の NodeSet から探し、無ければ参照用 NodeSet から探して名前空間番号を直す

use std::collections::HashSet;

use super::editor::{next_numeric_node_id, parent_node_id_mut, EditError, ParentLink};
use super::hierarchy::HierarchicalTypes;
use super::reference_type::is_reference_type;
use super::references::{NamespaceMapping, ReferenceLibrary};
use super::standard_ids::{
    ns0, HAS_INTERFACE_ID, HAS_MODELLING_RULE, HAS_SUBTYPE_ID, HAS_TYPE_DEFINITION, MANDATORY_ID,
    OBJECTS_FOLDER_ID, ORGANIZES,
};
use super::type_attributes::{is_modelling_rule_reference, modelling_rule};
use super::xml_prefixes::declare_prefixes;
use super::{
    defaults, NodeBase, NodeId, NodeSet, QualifiedName, Reference, UAMethod, UANode, UAObject,
    UAVariable,
};
use crate::xml::value_ids::{map_value_ids, IdMapper};

/// `type_id` の型のインスタンスを作り、その NodeId を返す。`parent` が無ければ Objects フォルダの下に置く。
/// 型は編集中の NodeSet になければ `library`（参照用 NodeSet）から探す。
/// 新しいノードの NodeId は BrowseName の名前空間で空いている数値を割り当てる。
/// 失敗したときは `set` を変更しない
pub(super) fn instantiate(
    set: &mut NodeSet,
    library: &ReferenceLibrary,
    type_id: &NodeId,
    browse_name: QualifiedName,
    parent: Option<ParentLink>,
) -> Result<NodeId, EditError> {
    let types = Types {
        local: set,
        library,
    };
    let (source, type_node) = types
        .find(type_id)
        .ok_or_else(|| EditError::NodeNotFound(type_id.clone()))?;
    let is_abstract = match type_node {
        UANode::ObjectType(object_type) => object_type.is_abstract,
        UANode::VariableType(variable_type) => variable_type.is_abstract,
        _ => return Err(EditError::NotAType(type_id.clone())),
    };
    if is_abstract {
        return Err(EditError::AbstractType(type_id.clone()));
    }
    let (link, parent_node_id) = match parent {
        Some(link) if set.find_node(&link.node_id).is_none() => {
            return Err(EditError::ParentNotFound(link.node_id));
        }
        Some(link) => {
            let parent_node_id = link.node_id.clone();
            (link, Some(parent_node_id))
        }
        None => (
            ParentLink {
                node_id: ns0(OBJECTS_FOLDER_ID),
                reference_type: ORGANIZES.into(),
            },
            None,
        ),
    };

    let in_type = parent_node_id
        .as_ref()
        .and_then(|parent| set.find_node(parent))
        .is_some_and(|parent| declares_instances(set, parent));

    // 先に複製する内容をすべて組み立て、名前空間を直せないときはここで失敗する
    let mut copied = HashSet::new();
    let mut declarations = Vec::new();
    for member in members(&types, type_id)? {
        declarations.extend(plan(
            &types,
            member.source,
            member.node,
            &member.reference_type,
            &mut copied,
        )?);
    }
    let mut base = NodeBase::new(ns0(0), browse_name);
    base.references = vec![
        Reference {
            reference_type: link.reference_type,
            is_forward: false,
            target: link.node_id,
        },
        type_definition_reference(type_id.clone()),
    ];
    let mut instance = match type_node {
        UANode::VariableType(variable_type) => UANode::Variable(UAVariable {
            base,
            parent_node_id,
            data_type: source.type_name(&variable_type.data_type, set)?,
            value_rank: variable_type.value_rank,
            array_dimensions: variable_type.array_dimensions.clone(),
            access_level: defaults::ACCESS_LEVEL,
            user_access_level: defaults::ACCESS_LEVEL,
            historizing: false,
            minimum_sampling_interval: None,
            value: source.value(variable_type.value.as_deref())?,
        }),
        _ => UANode::Object(UAObject {
            base,
            parent_node_id,
            event_notifier: defaults::EVENT_NOTIFIER,
        }),
    };

    declare_prefixes(&mut instance, type_node, source.set, set);
    let instance_id = next_numeric_node_id(set, instance.base().browse_name.namespace_index);
    instance.base_mut().node_id = instance_id.clone();
    set.nodes.push(instance);
    for mut declaration in declarations {
        // 型の中に置くインスタンスの子はインスタンス宣言になるので、ModellingRule が要る。
        // 複製するのは型の Mandatory な子だけなので、Mandatory にする
        if in_type {
            mark_mandatory(&mut declaration);
        }
        insert(set, declaration, &instance_id);
    }
    Ok(instance_id)
}

/// すでにあるインスタンス `instance_id` に、型 `type_id` の Mandatory なインスタンス宣言のうち、
/// 同じ BrowseName の子がまだ無いものを複製して加える。`mandatory` なら加えた子に
/// ModellingRule Mandatory を付ける（型の中のインスタンス宣言に補うとき）
pub(super) fn add_mandatory_members(
    set: &mut NodeSet,
    library: &ReferenceLibrary,
    instance_id: &NodeId,
    type_id: &NodeId,
    mandatory: bool,
) -> Result<(), EditError> {
    let existing: HashSet<QualifiedName> = children(set, library, instance_id)
        .into_iter()
        .map(|(_, node)| node.base().browse_name.clone())
        .collect();
    let types = Types {
        local: set,
        library,
    };
    let mut copied = HashSet::new();
    let mut declarations = Vec::new();
    for member in members(&types, type_id)? {
        if existing.contains(
            &member
                .source
                .qualified_name(&member.node.base().browse_name)?,
        ) {
            continue;
        }
        declarations.extend(plan(
            &types,
            member.source,
            member.node,
            &member.reference_type,
            &mut copied,
        )?);
    }
    for mut declaration in declarations {
        if mandatory {
            mark_mandatory(&mut declaration);
        }
        insert(set, declaration, instance_id);
    }
    Ok(())
}

/// `node` の子がインスタンス宣言になるか（`node` が型か、ModellingRule のあるインスタンス宣言か）
fn declares_instances(set: &NodeSet, node: &UANode) -> bool {
    matches!(node, UANode::ObjectType(_) | UANode::VariableType(_))
        || modelling_rule(set, node).is_some()
}

pub(super) fn mark_mandatory(declaration: &mut Declaration) {
    declaration.node.base_mut().references.push(Reference {
        reference_type: HAS_MODELLING_RULE.into(),
        is_forward: true,
        target: ns0(MANDATORY_ID),
    });
    for child in &mut declaration.children {
        mark_mandatory(child);
    }
}

/// 型と宣言を読む NodeSet。参照用 NodeSet なら、編集中の NodeSet の名前空間番号への対応も持つ
#[derive(Clone, Copy)]
pub(super) struct Source<'a> {
    pub(super) set: &'a NodeSet,
    /// 参照用 NodeSet の番号と名前空間の対応（編集中の NodeSet なら None）
    pub(super) reference: Option<(usize, NamespaceMapping<'a>)>,
}

impl Source<'_> {
    /// 編集中の NodeSet か
    pub(super) fn is_local(&self) -> bool {
        self.reference.is_none()
    }

    /// 名前空間番号を編集中の NodeSet の番号に直す
    pub(super) fn index(&self, index: u16) -> Result<u16, EditError> {
        match &self.reference {
            None => Ok(index),
            Some((_, mapping)) => mapping
                .index(index)
                .ok_or_else(|| EditError::NamespaceNotInModel(mapping.uri(index))),
        }
    }

    pub(super) fn node_id(&self, node_id: &NodeId) -> Result<NodeId, EditError> {
        Ok(NodeId {
            namespace_index: self.index(node_id.namespace_index)?,
            identifier: node_id.identifier.clone(),
        })
    }

    pub(super) fn qualified_name(&self, name: &QualifiedName) -> Result<QualifiedName, EditError> {
        Ok(QualifiedName::new(
            self.index(name.namespace_index)?,
            name.name.clone(),
        ))
    }

    /// 参照型・DataType（Alias 名 または NodeId 文字列）を編集中の NodeSet `target` で通じる形にする。
    /// `target` で同じノードを指すならそのまま、そうでなければ直した NodeId にする
    fn type_name(&self, raw: &str, target: &NodeSet) -> Result<String, EditError> {
        if self.reference.is_none() {
            return Ok(raw.to_string());
        }
        let Ok(id) = self.set.resolve_node_id(raw) else {
            // Alias でも NodeId でもない名前（"HasComponent" など）はそのまま使う
            return Ok(raw.to_string());
        };
        let mapped = self.node_id(&id)?;
        if target.resolve_node_id(raw).as_ref() == Ok(&mapped) {
            Ok(raw.to_string())
        } else {
            Ok(mapped.to_string())
        }
    }

    /// Value の XML（中の NodeId と QualifiedName の名前空間番号を直す）
    fn value(&self, raw: Option<&str>) -> Result<Option<String>, EditError> {
        let Some(raw) = raw.filter(|_| !self.is_local()) else {
            return Ok(raw.map(String::from));
        };
        let mut mapper = ValueMapper {
            source: *self,
            error: None,
        };
        let value = map_value_ids(raw, &mut mapper);
        mapper.error.map_or(Ok(Some(value)), Err)
    }

    /// 複製済みかを記録するときの、宣言の識別子（NodeSet と NodeId）
    fn key(&self, node_id: &NodeId) -> (Option<usize>, NodeId) {
        (self.reference.map(|(index, _)| index), node_id.clone())
    }
}

/// 参照用 NodeSet の Value の中の番号を、編集中の NodeSet の番号に直す。直せなければ最初の理由を残す
struct ValueMapper<'a> {
    source: Source<'a>,
    error: Option<EditError>,
}

impl IdMapper for ValueMapper<'_> {
    fn node_id(&mut self, id: &NodeId) -> NodeId {
        NodeId {
            namespace_index: self.namespace(id.namespace_index),
            identifier: id.identifier.clone(),
        }
    }

    fn namespace(&mut self, index: u16) -> u16 {
        self.source.index(index).unwrap_or_else(|error| {
            self.error.get_or_insert(error);
            index
        })
    }
}

/// 型を探す場所（編集中の NodeSet と参照用 NodeSet）
pub(super) struct Types<'a> {
    pub(super) local: &'a NodeSet,
    pub(super) library: &'a ReferenceLibrary,
}

impl<'a> Types<'a> {
    /// 編集中の NodeSet の NodeId `node_id` のノードと、それを読む NodeSet。編集中の NodeSet を先に探す
    pub(super) fn find(&self, node_id: &NodeId) -> Option<(Source<'a>, &'a UANode)> {
        if let Some(node) = self.local.find_node(node_id) {
            let source = Source {
                set: self.local,
                reference: None,
            };
            return Some((source, node));
        }
        let (index, mapping, node) = self.library.find(&self.local.namespace_uris, node_id)?;
        let source = Source {
            set: mapping.from,
            reference: Some((index, mapping)),
        };
        Some((source, node))
    }

    /// `type_id` の直接の上位の型（編集中の NodeSet の NodeId）
    pub(super) fn supertype(&self, type_id: &NodeId) -> Option<NodeId> {
        let (source, node) = self.find(type_id)?;
        let parent = supertype(source.set, node.node_id())?;
        match source.reference {
            None => Some(parent),
            Some((_, mapping)) => mapping.node_id(&parent),
        }
    }
}

fn type_definition_reference(target: NodeId) -> Reference {
    Reference {
        reference_type: HAS_TYPE_DEFINITION.into(),
        is_forward: true,
        target,
    }
}

/// 親から子への参照（HasSubtype 以外の階層参照）か
fn is_mandatory(set: &NodeSet, node: &UANode) -> bool {
    node.base()
        .references
        .iter()
        .any(|r| r.target == ns0(MANDATORY_ID) && is_modelling_rule_reference(set, r))
}

/// `parent` の Mandatory な子（親から子への参照型, 子）。NodeSet 内の出現順
pub(super) fn mandatory_children<'a>(
    set: &'a NodeSet,
    library: &ReferenceLibrary,
    parent: &NodeId,
) -> Vec<(String, &'a UANode)> {
    children(set, library, parent)
        .into_iter()
        .filter(|(_, node)| is_mandatory(set, node))
        .collect()
}

/// `parent` の子（親から子への参照型, 子）。NodeSet 内の出現順。
/// 参照は子の逆方向参照・親の順方向参照のどちらに記録されていてもよい。
/// 独自の参照型は、`library`（参照用 NodeSet）も使って上位の型をたどる
pub(super) fn children<'a>(
    set: &'a NodeSet,
    library: &ReferenceLibrary,
    parent: &NodeId,
) -> Vec<(String, &'a UANode)> {
    let reference_types = HierarchicalTypes::new(set, library);
    let parent_references = set
        .find_node(parent)
        .map(|node| node.base().references.as_slice())
        .unwrap_or_default();
    // 参照型と ModellingRule の判定は重いので、親とつながるノードだけ調べる
    set.nodes
        .iter()
        .filter_map(|node| {
            let child = node.node_id();
            let recorded_by_child = node.base().references.iter().find(|r| {
                !r.is_forward && &r.target == parent && reference_types.is_child(&r.reference_type)
            });
            let recorded_by_parent = || {
                parent_references.iter().find(|r| {
                    r.is_forward
                        && &r.target == child
                        && reference_types.is_child(&r.reference_type)
                })
            };
            recorded_by_child
                .or_else(recorded_by_parent)
                .map(|r| (r.reference_type.clone(), node))
        })
        .collect()
}

/// NodeSet 内に記録された直接の上位の型
pub(super) fn supertype(set: &NodeSet, type_id: &NodeId) -> Option<NodeId> {
    set.nodes.iter().find_map(|node| {
        node.base().references.iter().find_map(|r| {
            // 参照型の判定は重いので、型につながる参照だけ調べる
            let supertype = if node.node_id() == type_id && !r.is_forward {
                &r.target
            } else if &r.target == type_id && r.is_forward {
                node.node_id()
            } else {
                return None;
            };
            is_reference_type(set, &r.reference_type, HAS_SUBTYPE_ID).then(|| supertype.clone())
        })
    })
}

/// NodeSet 内に記録された、型が実装する Interface（HasInterface の参照先）。
/// 参照は型の順方向参照・Interface の逆方向参照のどちらに記録されていてもよい
pub(super) fn interfaces(set: &NodeSet, type_id: &NodeId) -> Vec<NodeId> {
    let mut result: Vec<NodeId> = Vec::new();
    for node in &set.nodes {
        for r in &node.base().references {
            // 参照型の判定は重いので、型につながる参照だけ調べる
            let interface = if node.node_id() == type_id && r.is_forward {
                &r.target
            } else if &r.target == type_id && !r.is_forward {
                node.node_id()
            } else {
                continue;
            };
            if is_reference_type(set, &r.reference_type, HAS_INTERFACE_ID)
                && !result.contains(interface)
            {
                result.push(interface.clone());
            }
        }
    }
    result
}

/// 型が持つ Mandatory なインスタンス宣言
struct Member<'a> {
    source: Source<'a>,
    /// 型から宣言への参照型（`source` での表記）
    reference_type: String,
    node: &'a UANode,
}

/// 型と上位の型、それらが実装する Interface（とその上位の Interface）が持つ Mandatory なインスタンス宣言。
/// 型ごとに、型自身の宣言、実装する Interface の宣言の順に見る。同じ BrowseName なら先に見たものを使う。
/// 型・Interface は編集中の NodeSet になければ参照用 NodeSet から探す
fn members<'a>(types: &Types<'a>, type_id: &NodeId) -> Result<Vec<Member<'a>>, EditError> {
    let mut members = Members::default();
    members.collect(types, type_id)?;
    Ok(members.result)
}

#[derive(Default)]
struct Members<'a> {
    result: Vec<Member<'a>>,
    names: HashSet<QualifiedName>,
    visited: HashSet<NodeId>,
}

impl<'a> Members<'a> {
    /// `type_id` から上位の型へたどり、宣言を集める
    fn collect(&mut self, types: &Types<'a>, type_id: &NodeId) -> Result<(), EditError> {
        let mut current = Some(type_id.clone());
        while let Some(type_id) = current.filter(|id| self.visited.insert(id.clone())) {
            let Some((source, type_node)) = types.find(&type_id) else {
                break;
            };
            for (reference_type, node) in
                mandatory_children(source.set, types.library, type_node.node_id())
            {
                if self
                    .names
                    .insert(source.qualified_name(&node.base().browse_name)?)
                {
                    self.result.push(Member {
                        source,
                        reference_type,
                        node,
                    });
                }
            }
            for interface in interfaces(source.set, type_node.node_id()) {
                self.collect(types, &source.node_id(&interface)?)?;
            }
            current = supertype(source.set, type_node.node_id())
                .map(|id| source.node_id(&id))
                .transpose()?;
        }
        Ok(())
    }
}

/// 複製するインスタンス宣言。名前・属性・参照は編集中の NodeSet の表記に直してある。
/// NodeId と親は追加するときに決める
pub(super) struct Declaration {
    /// 親から子への参照型
    reference_type: String,
    pub(super) node: UANode,
    pub(super) children: Vec<Declaration>,
}

/// インスタンス宣言と、その Mandatory な子の複製を組み立てる。
/// 名前・説明と属性を引き継ぎ、ModellingRule は付けない。複製済みの宣言と Object・Variable・Method 以外は None。
/// 宣言の TypeDefinition の Mandatory な子のうち、宣言が持っていないものも補う
/// （宣言の子に ModellingRule が無いときも、できるインスタンスが型の必須の子を持つように）
pub(super) fn plan(
    types: &Types<'_>,
    source: Source<'_>,
    declaration: &UANode,
    reference_type: &str,
    copied: &mut HashSet<(Option<usize>, NodeId)>,
) -> Result<Option<Declaration>, EditError> {
    plan_expanding(
        types,
        source,
        declaration,
        reference_type,
        copied,
        &mut Vec::new(),
    )
}

/// `expanding` は、子を補っている途中の TypeDefinition（自分自身を含む型で止まるように）
fn plan_expanding(
    types: &Types<'_>,
    source: Source<'_>,
    declaration: &UANode,
    reference_type: &str,
    copied: &mut HashSet<(Option<usize>, NodeId)>,
    expanding: &mut Vec<NodeId>,
) -> Result<Option<Declaration>, EditError> {
    let target = types.local;
    let declaration_id = declaration.node_id();
    if !copied.insert(source.key(declaration_id)) {
        return Ok(None);
    }
    let original = declaration.base();
    let mut base = NodeBase::new(
        declaration_id.clone(),
        source.qualified_name(&original.browse_name)?,
    );
    base.display_name = original.display_name.clone();
    base.additional_display_names = original.additional_display_names.clone();
    base.description = original.description.clone();
    base.additional_descriptions = original.additional_descriptions.clone();
    let type_id = source
        .set
        .type_definition(declaration)
        .map(|target| source.node_id(&target))
        .transpose()?;
    if let Some(type_id) = &type_id {
        base.references
            .push(type_definition_reference(type_id.clone()));
    }
    let mut node = match declaration {
        UANode::Object(object) => UANode::Object(UAObject {
            base,
            ..object.clone()
        }),
        UANode::Variable(variable) => UANode::Variable(UAVariable {
            base,
            data_type: source.type_name(&variable.data_type, target)?,
            value: source.value(variable.value.as_deref())?,
            ..variable.clone()
        }),
        UANode::Method(method) => UANode::Method(UAMethod {
            base,
            method_declaration_id: Some(source.node_id(declaration_id)?),
            ..method.clone()
        }),
        _ => return Ok(None),
    };
    declare_prefixes(&mut node, declaration, source.set, target);
    let mut children = Vec::new();
    for (child_reference, child) in mandatory_children(source.set, types.library, declaration_id) {
        children.extend(plan_expanding(
            types,
            source,
            child,
            &child_reference,
            copied,
            expanding,
        )?);
    }
    if let Some(type_id) = type_id.filter(|type_id| !expanding.contains(type_id)) {
        let own: HashSet<QualifiedName> = children
            .iter()
            .map(|child: &Declaration| child.node.base().browse_name.clone())
            .collect();
        expanding.push(type_id.clone());
        for member in members(types, &type_id)? {
            let name = member
                .source
                .qualified_name(&member.node.base().browse_name)?;
            if !own.contains(&name) {
                // 同じ型の宣言がいくつあっても補えるよう、複製済みの記録は宣言ごとに分ける
                children.extend(plan_expanding(
                    types,
                    member.source,
                    member.node,
                    &member.reference_type,
                    &mut HashSet::new(),
                    expanding,
                )?);
            }
        }
        expanding.pop();
    }
    Ok(Some(Declaration {
        reference_type: source.type_name(reference_type, target)?,
        node,
        children,
    }))
}

/// 組み立てた複製を `parent` の子として追加する
pub(super) fn insert(set: &mut NodeSet, declaration: Declaration, parent: &NodeId) {
    let Declaration {
        reference_type,
        mut node,
        children,
    } = declaration;
    let node_id = next_numeric_node_id(set, parent.namespace_index);
    let base = node.base_mut();
    base.node_id = node_id.clone();
    base.references.insert(
        0,
        Reference {
            reference_type,
            is_forward: false,
            target: parent.clone(),
        },
    );
    if let Some(parent_node_id) = parent_node_id_mut(&mut node) {
        *parent_node_id = Some(parent.clone());
    }
    set.nodes.push(node);
    for child in children {
        insert(set, child, &node_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Reference, ReferenceNodeSet, UANode};

    const MANDATORY: &str = r#"<Reference ReferenceType="HasModellingRule">i=78</Reference>"#;
    const OPTIONAL: &str = r#"<Reference ReferenceType="HasModellingRule">i=80</Reference>"#;
    const PLACEHOLDER: &str = r#"<Reference ReferenceType="HasModellingRule">i=11510</Reference>"#;

    /// BoilerType とそのサブタイプ SteamBoilerType、抽象型、VariableType を持つ NodeSet
    fn types() -> NodeSet {
        let xml = format!(
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd" xmlns:uax="http://opcfoundation.org/UA/2008/02/Types.xsd">
  <NamespaceUris><Uri>urn:boiler</Uri></NamespaceUris>
  <Aliases><Alias Alias="Double">i=11</Alias><Alias Alias="HasComponent">i=47</Alias></Aliases>
  <UAObjectType NodeId="ns=1;i=1001" BrowseName="1:BoilerType">
    <DisplayName>BoilerType</DisplayName>
    <References>
      <Reference ReferenceType="HasSubtype" IsForward="false">i=58</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=1008</Reference>
    </References>
  </UAObjectType>
  <UAVariable NodeId="ns=1;i=1002" BrowseName="1:Temperature" ParentNodeId="ns=1;i=1001" DataType="Double" AccessLevel="3">
    <DisplayName>Temperature</DisplayName>
    <Description>Water temperature</Description>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1001</Reference>
      <Reference ReferenceType="HasTypeDefinition">i=63</Reference>
      {MANDATORY}
    </References>
    <Value><uax:Double>20</uax:Double></Value>
  </UAVariable>
  <UAVariable NodeId="ns=1;i=1003" BrowseName="EngineeringUnits" ParentNodeId="ns=1;i=1002" DataType="i=887">
    <DisplayName>EngineeringUnits</DisplayName>
    <References>
      <Reference ReferenceType="HasProperty" IsForward="false">ns=1;i=1002</Reference>
      <Reference ReferenceType="HasTypeDefinition">i=68</Reference>
      {MANDATORY}
    </References>
  </UAVariable>
  <UAVariable NodeId="ns=1;i=1004" BrowseName="1:Note" ParentNodeId="ns=1;i=1002" DataType="String">
    <DisplayName>Note</DisplayName>
    <References>
      <Reference ReferenceType="HasProperty" IsForward="false">ns=1;i=1002</Reference>
      {OPTIONAL}
    </References>
  </UAVariable>
  <UAMethod NodeId="ns=1;i=1005" BrowseName="1:Start" ParentNodeId="ns=1;i=1001" UserExecutable="false">
    <DisplayName>Start</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1001</Reference>
      {MANDATORY}
    </References>
  </UAMethod>
  <UAObject NodeId="ns=1;i=1006" BrowseName="1:Manual" ParentNodeId="ns=1;i=1001">
    <DisplayName>Manual</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1001</Reference>
      {OPTIONAL}
    </References>
  </UAObject>
  <UAObject NodeId="ns=1;i=1007" BrowseName="1:&lt;Burner&gt;" ParentNodeId="ns=1;i=1001">
    <DisplayName>&lt;Burner&gt;</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1001</Reference>
      {PLACEHOLDER}
    </References>
  </UAObject>
  <UAVariable NodeId="ns=1;i=1008" BrowseName="1:Level" DataType="Double">
    <DisplayName>Level</DisplayName>
    <References>
      <Reference ReferenceType="HasTypeDefinition">i=63</Reference>
      {MANDATORY}
    </References>
  </UAVariable>
  <UAObjectType NodeId="ns=1;i=1010" BrowseName="1:SteamBoilerType">
    <DisplayName>SteamBoilerType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">ns=1;i=1001</Reference></References>
  </UAObjectType>
  <UAVariable NodeId="ns=1;i=1011" BrowseName="1:Pressure" ParentNodeId="ns=1;i=1010" DataType="Double">
    <DisplayName>Pressure</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1010</Reference>
      {MANDATORY}
    </References>
  </UAVariable>
  <UAVariable NodeId="ns=1;i=1012" BrowseName="1:Temperature" ParentNodeId="ns=1;i=1010" DataType="Float">
    <DisplayName>Temperature</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1010</Reference>
      {MANDATORY}
    </References>
  </UAVariable>
  <UAObjectType NodeId="ns=1;i=1020" BrowseName="1:AbstractBoilerType" IsAbstract="true">
    <DisplayName>AbstractBoilerType</DisplayName>
  </UAObjectType>
  <UAVariableType NodeId="ns=1;i=1030" BrowseName="1:RangeType" DataType="Double" ValueRank="1" ArrayDimensions="2">
    <DisplayName>RangeType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=63</Reference></References>
    <Value><uax:Double>0.5</uax:Double></Value>
  </UAVariableType>
  <UAVariable NodeId="ns=1;i=1031" BrowseName="1:Low" ParentNodeId="ns=1;i=1030" DataType="Double">
    <DisplayName>Low</DisplayName>
    <References>
      <Reference ReferenceType="HasProperty" IsForward="false">ns=1;i=1030</Reference>
      {MANDATORY}
    </References>
  </UAVariable>
  <UAObject NodeId="ns=1;i=5000" BrowseName="1:Plant">
    <DisplayName>Plant</DisplayName>
    <References><Reference ReferenceType="Organizes" IsForward="false">i=85</Reference></References>
  </UAObject>
</UANodeSet>"#
        );
        crate::xml::read_nodeset(&xml).unwrap()
    }

    /// 参照用 NodeSet を読み込んでいない状態
    fn local() -> ReferenceLibrary {
        ReferenceLibrary::default()
    }

    fn id(text: &str) -> NodeId {
        text.parse().unwrap()
    }

    fn name(text: &str) -> QualifiedName {
        QualifiedName::parse(text).unwrap()
    }

    fn node<'a>(set: &'a NodeSet, node_id: &NodeId) -> &'a UANode {
        set.find_node(node_id).unwrap()
    }

    fn reference(reference_type: &str, is_forward: bool, target: &str) -> Reference {
        Reference {
            reference_type: reference_type.into(),
            is_forward,
            target: id(target),
        }
    }

    /// `parent` の下に作られた子（BrowseName の文字列と NodeId）
    fn children(set: &NodeSet, parent: &NodeId) -> Vec<(String, NodeId)> {
        set.nodes
            .iter()
            .filter(|n| {
                n.base().references.iter().any(|r| {
                    !r.is_forward && &r.target == parent && r.reference_type != "HasTypeDefinition"
                })
            })
            .map(|n| (n.base().browse_name.to_string(), n.node_id().clone()))
            .collect()
    }

    fn child(set: &NodeSet, parent: &NodeId, browse_name: &str) -> NodeId {
        children(set, parent)
            .into_iter()
            .find(|(name, _)| name == browse_name)
            .unwrap_or_else(|| panic!("{browse_name} was not created"))
            .1
    }

    #[test]
    fn creates_an_object_with_its_type_definition_under_the_objects_folder() {
        let mut set = types();
        let instance = instantiate(
            &mut set,
            &local(),
            &id("ns=1;i=1001"),
            name("1:Boiler1"),
            None,
        )
        .unwrap();

        let UANode::Object(object) = node(&set, &instance) else {
            panic!("an Object was expected");
        };
        assert_eq!(instance.namespace_index, 1);
        assert_eq!(object.base.browse_name.to_string(), "1:Boiler1");
        assert_eq!(object.base.display_name.text, "Boiler1");
        assert_eq!(object.parent_node_id, None);
        assert_eq!(
            object.base.references[..2],
            [
                reference("Organizes", false, "i=85"),
                reference("HasTypeDefinition", true, "ns=1;i=1001"),
            ]
        );
    }

    #[test]
    fn copies_only_mandatory_instance_declarations_with_their_mandatory_children() {
        let mut set = types();
        let before = set.nodes.len();
        let instance = instantiate(
            &mut set,
            &local(),
            &id("ns=1;i=1001"),
            name("1:Boiler1"),
            None,
        )
        .unwrap();

        let names: Vec<_> = children(&set, &instance)
            .into_iter()
            .map(|(n, _)| n)
            .collect();
        assert_eq!(names, ["1:Temperature", "1:Start", "1:Level"]);
        let temperature = child(&set, &instance, "1:Temperature");
        let units: Vec<_> = children(&set, &temperature)
            .into_iter()
            .map(|(n, _)| n)
            .collect();
        assert_eq!(units, ["EngineeringUnits"]);
        // インスタンス、Temperature、EngineeringUnits、Start、Level
        assert_eq!(set.nodes.len(), before + 5);
    }

    #[test]
    fn copies_the_attributes_and_type_definitions_of_declarations() {
        let mut set = types();
        let instance = instantiate(
            &mut set,
            &local(),
            &id("ns=1;i=1001"),
            name("1:Boiler1"),
            None,
        )
        .unwrap();

        let temperature = child(&set, &instance, "1:Temperature");
        let UANode::Variable(var) = node(&set, &temperature) else {
            panic!("a Variable was expected");
        };
        assert_ne!(temperature, id("ns=1;i=1002"));
        assert_eq!(var.parent_node_id, Some(instance.clone()));
        assert_eq!(var.data_type, "Double");
        assert_eq!(var.access_level, 3);
        assert_eq!(
            var.value.as_deref().map(str::trim),
            Some("<uax:Double>20</uax:Double>")
        );
        assert_eq!(
            var.base.description.as_ref().unwrap().text,
            "Water temperature"
        );
        assert_eq!(
            var.base.references,
            [
                reference("HasComponent", false, &instance.to_string()),
                reference("HasTypeDefinition", true, "i=63"),
            ],
            "the modelling rule is not copied"
        );

        let start = child(&set, &instance, "1:Start");
        let UANode::Method(method) = node(&set, &start) else {
            panic!("a Method was expected");
        };
        assert_eq!(method.method_declaration_id, Some(id("ns=1;i=1005")));

        // 型が前方参照で記録している宣言も複製する
        let level = child(&set, &instance, "1:Level");
        assert!(matches!(node(&set, &level), UANode::Variable(_)));
    }

    #[test]
    fn inherits_members_of_supertypes_in_the_nodeset_with_the_subtype_overriding() {
        let mut set = types();
        let instance = instantiate(
            &mut set,
            &local(),
            &id("ns=1;i=1010"),
            name("1:Steam"),
            None,
        )
        .unwrap();

        let names: Vec<_> = children(&set, &instance)
            .into_iter()
            .map(|(n, _)| n)
            .collect();
        assert_eq!(names, ["1:Pressure", "1:Temperature", "1:Start", "1:Level"]);
        let temperature = child(&set, &instance, "1:Temperature");
        let UANode::Variable(var) = node(&set, &temperature) else {
            panic!("a Variable was expected");
        };
        assert_eq!(var.data_type, "Float", "the subtype's declaration wins");
    }

    #[test]
    fn creates_a_variable_from_a_variable_type() {
        let mut set = types();
        let instance = instantiate(
            &mut set,
            &local(),
            &id("ns=1;i=1030"),
            name("1:Range"),
            None,
        )
        .unwrap();

        let UANode::Variable(var) = node(&set, &instance) else {
            panic!("a Variable was expected");
        };
        assert_eq!(var.data_type, "Double");
        assert_eq!(var.value_rank, 1);
        assert_eq!(var.array_dimensions.as_deref(), Some("2"));
        assert_eq!(
            var.value.as_deref().map(str::trim),
            Some("<uax:Double>0.5</uax:Double>")
        );
        assert!(var
            .base
            .references
            .contains(&reference("HasTypeDefinition", true, "ns=1;i=1030")));
        let names: Vec<_> = children(&set, &instance)
            .into_iter()
            .map(|(n, _)| n)
            .collect();
        assert_eq!(names, ["1:Low"]);
    }

    #[test]
    fn places_the_instance_under_the_given_parent() {
        let mut set = types();
        let parent = ParentLink {
            node_id: id("ns=1;i=5000"),
            reference_type: "HasComponent".into(),
        };
        let instance = instantiate(
            &mut set,
            &local(),
            &id("ns=1;i=1001"),
            name("1:Boiler2"),
            Some(parent),
        )
        .unwrap();
        let UANode::Object(object) = node(&set, &instance) else {
            panic!("an Object was expected");
        };
        assert_eq!(object.parent_node_id, Some(id("ns=1;i=5000")));
        assert_eq!(
            object.base.references[0],
            reference("HasComponent", false, "ns=1;i=5000")
        );
    }

    /// `node_id` のノードの ModellingRule（HasModellingRule の参照先）
    fn rule(set: &NodeSet, node_id: &NodeId) -> Option<String> {
        node(set, node_id)
            .base()
            .references
            .iter()
            .find(|r| r.reference_type == "HasModellingRule")
            .map(|r| r.target.to_string())
    }

    fn instantiate_boiler_under(set: &mut NodeSet, parent: &str) -> NodeId {
        let parent = ParentLink {
            node_id: id(parent),
            reference_type: "HasComponent".into(),
        };
        instantiate(
            set,
            &local(),
            &id("ns=1;i=1001"),
            name("1:Backup"),
            Some(parent),
        )
        .unwrap()
    }

    #[test]
    fn members_of_an_instance_inside_a_type_are_mandatory() {
        // 型の下と、インスタンス宣言（ModellingRule のあるノード）の下
        for parent in ["ns=1;i=1010", "ns=1;i=1006"] {
            let mut set = types();
            let instance = instantiate_boiler_under(&mut set, parent);
            // インスタンス自身の ModellingRule は利用者が決める
            assert_eq!(rule(&set, &instance), None);
            let temperature = child(&set, &instance, "1:Temperature");
            let members = [
                temperature.clone(),
                child(&set, &temperature, "EngineeringUnits"),
                child(&set, &instance, "1:Start"),
                child(&set, &instance, "1:Level"),
            ];
            for member in members {
                assert_eq!(rule(&set, &member).as_deref(), Some("i=78"), "{member}");
            }
        }
    }

    #[test]
    fn members_of_an_instance_outside_types_have_no_modelling_rule() {
        let mut set = types();
        let instance = instantiate_boiler_under(&mut set, "ns=1;i=5000");
        for (_, member) in children(&set, &instance) {
            assert_eq!(rule(&set, &member), None);
        }
    }

    /// SteamBoilerType に、子を持たない Mandatory な BoilerType のインスタンス宣言 `name` を足す
    fn add_bare_boiler_declaration(set: &mut NodeSet, node_id: &str, browse_name: &str) {
        let mut base = NodeBase::new(id(node_id), name(browse_name));
        base.references = vec![
            reference("HasComponent", false, "ns=1;i=1010"),
            reference("HasTypeDefinition", true, "ns=1;i=1001"),
            reference("HasModellingRule", true, "i=78"),
        ];
        set.nodes.push(UANode::Object(UAObject {
            base,
            parent_node_id: Some(id("ns=1;i=1010")),
            event_notifier: defaults::EVENT_NOTIFIER,
        }));
    }

    #[test]
    fn a_copied_declaration_gets_the_mandatory_members_of_its_type_that_it_lacks() {
        let mut set = types();
        // 同じ型の宣言が 2 つあっても、どちらにも補う
        add_bare_boiler_declaration(&mut set, "ns=1;i=2001", "1:Spare");
        add_bare_boiler_declaration(&mut set, "ns=1;i=2002", "1:Reserve");
        let instance = instantiate(
            &mut set,
            &local(),
            &id("ns=1;i=1010"),
            name("1:Steam1"),
            None,
        )
        .unwrap();
        for declaration in ["1:Spare", "1:Reserve"] {
            let copy = child(&set, &instance, declaration);
            let names: Vec<_> = children(&set, &copy).into_iter().map(|(n, _)| n).collect();
            assert_eq!(
                names,
                ["1:Temperature", "1:Start", "1:Level"],
                "{declaration}"
            );
            let temperature = child(&set, &copy, "1:Temperature");
            assert_eq!(children(&set, &temperature).len(), 1);
        }
    }

    #[test]
    fn a_declaration_keeps_its_own_children_over_those_of_its_type() {
        let mut set = types();
        add_bare_boiler_declaration(&mut set, "ns=1;i=2001", "1:Spare");
        // 宣言が自分で持つ Level（Float）は、型の Level（Double）で置き換えない
        let mut base = NodeBase::new(id("ns=1;i=2003"), name("1:Level"));
        base.references = vec![
            reference("HasComponent", false, "ns=1;i=2001"),
            reference("HasModellingRule", true, "i=78"),
        ];
        set.nodes.push(UANode::Variable(UAVariable {
            base,
            parent_node_id: Some(id("ns=1;i=2001")),
            data_type: "Float".into(),
            value_rank: -1,
            array_dimensions: None,
            access_level: defaults::ACCESS_LEVEL,
            user_access_level: defaults::ACCESS_LEVEL,
            historizing: false,
            minimum_sampling_interval: None,
            value: None,
        }));
        let instance = instantiate(
            &mut set,
            &local(),
            &id("ns=1;i=1010"),
            name("1:Steam1"),
            None,
        )
        .unwrap();
        let spare = child(&set, &instance, "1:Spare");
        let names: Vec<_> = children(&set, &spare).into_iter().map(|(n, _)| n).collect();
        assert_eq!(names, ["1:Level", "1:Temperature", "1:Start"]);
        let UANode::Variable(level) = node(&set, &child(&set, &spare, "1:Level")) else {
            panic!("a Variable was expected");
        };
        assert_eq!(level.data_type, "Float");
    }

    #[test]
    fn a_type_that_contains_itself_does_not_recurse_forever() {
        let mut set = types();
        // BoilerType が、子を持たない BoilerType の Mandatory な宣言を持つ
        let mut base = NodeBase::new(id("ns=1;i=2001"), name("1:Inner"));
        base.references = vec![
            reference("HasComponent", false, "ns=1;i=1001"),
            reference("HasTypeDefinition", true, "ns=1;i=1001"),
            reference("HasModellingRule", true, "i=78"),
        ];
        set.nodes.push(UANode::Object(UAObject {
            base,
            parent_node_id: Some(id("ns=1;i=1001")),
            event_notifier: defaults::EVENT_NOTIFIER,
        }));
        let instance = instantiate(
            &mut set,
            &local(),
            &id("ns=1;i=1001"),
            name("1:Boiler1"),
            None,
        )
        .unwrap();
        let inner = child(&set, &instance, "1:Inner");
        let names: Vec<_> = children(&set, &inner).into_iter().map(|(n, _)| n).collect();
        // 1 段だけ補い、Inner の中の Inner には何も補わない
        assert_eq!(names, ["1:Temperature", "1:Start", "1:Level", "1:Inner"]);
        assert_eq!(children(&set, &child(&set, &inner, "1:Inner")), []);
    }

    #[test]
    fn gives_every_new_node_its_own_id() {
        let mut set = types();
        instantiate(&mut set, &local(), &id("ns=1;i=1001"), name("1:A"), None).unwrap();
        instantiate(&mut set, &local(), &id("ns=1;i=1001"), name("1:B"), None).unwrap();
        let mut ids: Vec<_> = set.nodes.iter().map(|n| n.node_id().clone()).collect();
        let count = ids.len();
        ids.sort_by_key(|id| id.to_string());
        ids.dedup();
        assert_eq!(ids.len(), count);
    }

    #[test]
    fn rejects_what_cannot_be_instantiated() {
        let mut set = types();
        let original = set.clone();
        assert_eq!(
            instantiate(&mut set, &local(), &id("ns=1;i=9999"), name("1:X"), None),
            Err(EditError::NodeNotFound(id("ns=1;i=9999")))
        );
        assert_eq!(
            instantiate(&mut set, &local(), &id("ns=1;i=5000"), name("1:X"), None),
            Err(EditError::NotAType(id("ns=1;i=5000")))
        );
        assert_eq!(
            instantiate(&mut set, &local(), &id("ns=1;i=1020"), name("1:X"), None),
            Err(EditError::AbstractType(id("ns=1;i=1020")))
        );
        let missing = ParentLink {
            node_id: id("ns=1;i=777"),
            reference_type: "HasComponent".into(),
        };
        assert_eq!(
            instantiate(
                &mut set,
                &local(),
                &id("ns=1;i=1001"),
                name("1:X"),
                Some(missing)
            ),
            Err(EditError::ParentNotFound(id("ns=1;i=777")))
        );
        assert_eq!(set, original);
    }

    const DI: &str = "http://opcfoundation.org/UA/DI/";
    const VENDOR: &str = "urn:vendor";

    /// DI の一部（DI の名前空間が ns=1、ベンダーの名前空間が ns=2）。
    /// DeviceType は抽象型 TopologyElementType を継承する
    fn di() -> ReferenceLibrary {
        let xml = format!(
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd" xmlns:uax="http://opcfoundation.org/UA/2008/02/Types.xsd">
  <NamespaceUris><Uri>{DI}</Uri><Uri>{VENDOR}</Uri></NamespaceUris>
  <Models><Model ModelUri="{DI}" Version="1.04.0"/></Models>
  <Aliases>
    <Alias Alias="String">i=12</Alias><Alias Alias="Int32">i=6</Alias>
    <Alias Alias="DeviceHealth">ns=1;i=6244</Alias>
    <Alias Alias="HasComponent">i=47</Alias><Alias Alias="HasProperty">i=46</Alias>
    <Alias Alias="HasSubtype">i=45</Alias><Alias Alias="HasTypeDefinition">i=40</Alias>
    <Alias Alias="HasModellingRule">i=37</Alias>
  </Aliases>
  <UAObjectType NodeId="ns=1;i=1001" BrowseName="1:TopologyElementType" IsAbstract="true">
    <DisplayName>TopologyElementType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=58</Reference></References>
  </UAObjectType>
  <UAObject NodeId="ns=1;i=5002" BrowseName="1:ParameterSet" ParentNodeId="ns=1;i=1001">
    <DisplayName>ParameterSet</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1001</Reference>
      <Reference ReferenceType="HasTypeDefinition">i=58</Reference>
      {MANDATORY}
    </References>
  </UAObject>
  <UAVariable NodeId="ns=1;i=6002" BrowseName="1:Count" ParentNodeId="ns=1;i=5002" DataType="Int32">
    <DisplayName>Count</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=5002</Reference>
      <Reference ReferenceType="HasTypeDefinition">i=63</Reference>
      {MANDATORY}
    </References>
  </UAVariable>
  <UAObjectType NodeId="ns=1;i=1002" BrowseName="1:DeviceType">
    <DisplayName>DeviceType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">ns=1;i=1001</Reference></References>
  </UAObjectType>
  <UAVariable NodeId="ns=1;i=6001" BrowseName="1:SerialNumber" ParentNodeId="ns=1;i=1002" DataType="String">
    <DisplayName>SerialNumber</DisplayName>
    <Description>Serial number of the device</Description>
    <References>
      <Reference ReferenceType="HasProperty" IsForward="false">ns=1;i=1002</Reference>
      <Reference ReferenceType="HasTypeDefinition">i=68</Reference>
      {MANDATORY}
    </References>
  </UAVariable>
  <UAVariable NodeId="ns=1;i=6003" BrowseName="1:DeviceHealth" ParentNodeId="ns=1;i=1002" DataType="DeviceHealth">
    <DisplayName>DeviceHealth</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1002</Reference>
      <Reference ReferenceType="HasTypeDefinition">ns=1;i=2001</Reference>
      {MANDATORY}
    </References>
  </UAVariable>
  <UAMethod NodeId="ns=1;i=7001" BrowseName="1:Reset" ParentNodeId="ns=1;i=1002">
    <DisplayName>Reset</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1002</Reference>
      {MANDATORY}
    </References>
  </UAMethod>
  <UAVariable NodeId="ns=1;i=6004" BrowseName="1:Manufacturer" ParentNodeId="ns=1;i=1002" DataType="String">
    <DisplayName>Manufacturer</DisplayName>
    <References>
      <Reference ReferenceType="HasProperty" IsForward="false">ns=1;i=1002</Reference>
      {OPTIONAL}
    </References>
  </UAVariable>
  <UAVariableType NodeId="ns=1;i=2001" BrowseName="1:HealthType" DataType="DeviceHealth">
    <DisplayName>HealthType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=63</Reference></References>
    <Value><uax:Int32>0</uax:Int32></Value>
  </UAVariableType>
  <UADataType NodeId="ns=1;i=6244" BrowseName="1:DeviceHealthEnumeration">
    <DisplayName>DeviceHealthEnumeration</DisplayName>
  </UADataType>
  <UAObjectType NodeId="ns=1;i=1003" BrowseName="1:VendorDeviceType">
    <DisplayName>VendorDeviceType</DisplayName>
  </UAObjectType>
  <UAVariable NodeId="ns=2;i=1" BrowseName="2:Secret" ParentNodeId="ns=1;i=1003" DataType="String">
    <DisplayName>Secret</DisplayName>
    <References>
      <Reference ReferenceType="HasProperty" IsForward="false">ns=1;i=1003</Reference>
      {MANDATORY}
    </References>
  </UAVariable>
</UANodeSet>"#
        );
        let mut library = ReferenceLibrary::default();
        library.add(ReferenceNodeSet {
            path: "/models/Opc.Ua.Di.NodeSet2.xml".into(),
            name: "Opc.Ua.Di.NodeSet2.xml".into(),
            set: crate::xml::read_nodeset(&xml).unwrap(),
        });
        library
    }

    /// DI を ns=2 に持つ編集中の NodeSet。DI の DeviceType を継承する BoilerDeviceType を持つ
    fn device_model() -> NodeSet {
        let xml = format!(
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:boiler</Uri><Uri>{DI}</Uri></NamespaceUris>
  <Aliases><Alias Alias="String">i=12</Alias><Alias Alias="HasComponent">i=47</Alias></Aliases>
  <UAObjectType NodeId="ns=1;i=3000" BrowseName="1:BoilerDeviceType">
    <DisplayName>BoilerDeviceType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">ns=2;i=1002</Reference></References>
  </UAObjectType>
  <UAVariable NodeId="ns=1;i=3001" BrowseName="1:Pressure" ParentNodeId="ns=1;i=3000" DataType="Double">
    <DisplayName>Pressure</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=3000</Reference>
      {MANDATORY}
    </References>
  </UAVariable>
  <UAObject NodeId="ns=1;i=5000" BrowseName="1:Plant">
    <DisplayName>Plant</DisplayName>
    <References><Reference ReferenceType="Organizes" IsForward="false">i=85</Reference></References>
  </UAObject>
</UANodeSet>"#
        );
        crate::xml::read_nodeset(&xml).unwrap()
    }

    fn child_names(set: &NodeSet, parent: &NodeId) -> Vec<String> {
        children(set, parent).into_iter().map(|(n, _)| n).collect()
    }

    #[test]
    fn instantiates_a_type_of_a_reference_nodeset_with_inherited_mandatory_members() {
        let mut set = device_model();
        let before = set.nodes.len();
        let instance =
            instantiate(&mut set, &di(), &id("ns=2;i=1002"), name("1:Device1"), None).unwrap();

        let UANode::Object(object) = node(&set, &instance) else {
            panic!("an Object was expected");
        };
        assert_eq!(instance.namespace_index, 1);
        assert_eq!(
            object.base.references,
            [
                reference("Organizes", false, "i=85"),
                reference("HasTypeDefinition", true, "ns=2;i=1002"),
            ],
            "HasTypeDefinition points at the DI type in the namespace of the model"
        );
        // DeviceType 自身の宣言、続いて上位の型 TopologyElementType の宣言（DI の ns=1 は ns=2 になる）
        assert_eq!(
            child_names(&set, &instance),
            [
                "2:SerialNumber",
                "2:DeviceHealth",
                "2:Reset",
                "2:ParameterSet"
            ]
        );
        let parameter_set = child(&set, &instance, "2:ParameterSet");
        assert_eq!(child_names(&set, &parameter_set), ["2:Count"]);
        // インスタンス、SerialNumber、DeviceHealth、Reset、ParameterSet、Count。すべて ns=1 に作る
        assert_eq!(set.nodes.len(), before + 6);
        assert!(set.nodes[before..]
            .iter()
            .all(|n| n.node_id().namespace_index == 1));
    }

    #[test]
    fn maps_the_attributes_of_declarations_from_a_reference_nodeset() {
        let mut set = device_model();
        let instance =
            instantiate(&mut set, &di(), &id("ns=2;i=1002"), name("1:Device1"), None).unwrap();

        let health = child(&set, &instance, "2:DeviceHealth");
        let UANode::Variable(var) = node(&set, &health) else {
            panic!("a Variable was expected");
        };
        assert_eq!(var.parent_node_id, Some(instance.clone()));
        assert_eq!(
            var.data_type, "ns=2;i=6244",
            "the DI alias is resolved and mapped"
        );
        assert_eq!(
            var.base.references,
            [
                // 編集中の NodeSet にある Alias はそのまま使う
                reference("HasComponent", false, &instance.to_string()),
                reference("HasTypeDefinition", true, "ns=2;i=2001"),
            ]
        );

        let serial = child(&set, &instance, "2:SerialNumber");
        let UANode::Variable(var) = node(&set, &serial) else {
            panic!("a Variable was expected");
        };
        assert_eq!(var.data_type, "String");
        assert_eq!(
            var.base.description.as_ref().unwrap().text,
            "Serial number of the device"
        );
        assert_eq!(
            var.base.references,
            [
                // 編集中の NodeSet に無い Alias は NodeId にする
                reference("i=46", false, &instance.to_string()),
                reference("HasTypeDefinition", true, "i=68"),
            ]
        );

        let reset = child(&set, &instance, "2:Reset");
        let UANode::Method(method) = node(&set, &reset) else {
            panic!("a Method was expected");
        };
        assert_eq!(method.method_declaration_id, Some(id("ns=2;i=7001")));
    }

    #[test]
    fn a_local_subtype_inherits_members_of_a_reference_type() {
        let mut set = device_model();
        let parent = ParentLink {
            node_id: id("ns=1;i=5000"),
            reference_type: "HasComponent".into(),
        };
        let instance = instantiate(
            &mut set,
            &di(),
            &id("ns=1;i=3000"),
            name("1:Boiler1"),
            Some(parent),
        )
        .unwrap();
        assert_eq!(
            child_names(&set, &instance),
            [
                "1:Pressure",
                "2:SerialNumber",
                "2:DeviceHealth",
                "2:Reset",
                "2:ParameterSet"
            ]
        );
    }

    #[test]
    fn creates_a_variable_from_a_variable_type_of_a_reference_nodeset() {
        let mut set = device_model();
        let instance =
            instantiate(&mut set, &di(), &id("ns=2;i=2001"), name("1:Health"), None).unwrap();
        let UANode::Variable(var) = node(&set, &instance) else {
            panic!("a Variable was expected");
        };
        assert_eq!(var.data_type, "ns=2;i=6244");
        assert_eq!(
            var.value.as_deref().map(str::trim),
            Some("<uax:Int32>0</uax:Int32>")
        );
        assert!(var
            .base
            .references
            .contains(&reference("HasTypeDefinition", true, "ns=2;i=2001")));
    }

    #[test]
    fn rejects_reference_types_that_cannot_be_instantiated() {
        let mut set = device_model();
        let original = set.clone();
        let library = di();
        assert_eq!(
            instantiate(&mut set, &library, &id("ns=2;i=1001"), name("1:X"), None),
            Err(EditError::AbstractType(id("ns=2;i=1001")))
        );
        assert_eq!(
            instantiate(&mut set, &library, &id("ns=2;i=6244"), name("1:X"), None),
            Err(EditError::NotAType(id("ns=2;i=6244")))
        );
        // 宣言の名前空間（ベンダー）が編集中の NodeSet に無い
        assert_eq!(
            instantiate(&mut set, &library, &id("ns=2;i=1003"), name("1:X"), None),
            Err(EditError::NamespaceNotInModel(VENDOR.into()))
        );
        assert_eq!(set, original);

        // DI の名前空間が無い NodeSet からは DI の型が見えない
        let mut set = types();
        assert_eq!(
            instantiate(&mut set, &library, &id("ns=2;i=1002"), name("1:X"), None),
            Err(EditError::NodeNotFound(id("ns=2;i=1002")))
        );
        assert_eq!(
            EditError::NamespaceNotInModel(VENDOR.into()).to_string(),
            "Namespace urn:vendor is not in the namespace table of the model"
        );
    }

    /// Interface（BaseInterfaceType の派生型）を実装する型を持つ NodeSet。
    /// PumpType は IMaintainableType を（Alias 無しの名前で）、MotorType は ISerialType を
    /// （Interface 側の逆方向参照で）実装する。SubPumpType は PumpType を継承する
    fn interface_model() -> NodeSet {
        let xml = format!(
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:pump</Uri></NamespaceUris>
  <UAObjectType NodeId="ns=1;i=100" BrowseName="1:IBaseServiceType" IsAbstract="true">
    <DisplayName>IBaseServiceType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=17602</Reference></References>
  </UAObjectType>
  <UAVariable NodeId="ns=1;i=101" BrowseName="1:ServiceLog" ParentNodeId="ns=1;i=100" DataType="String">
    <DisplayName>ServiceLog</DisplayName>
    <References>
      <Reference ReferenceType="HasProperty" IsForward="false">ns=1;i=100</Reference>
      {MANDATORY}
    </References>
  </UAVariable>
  <UAObjectType NodeId="ns=1;i=110" BrowseName="1:IMaintainableType" IsAbstract="true">
    <DisplayName>IMaintainableType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">ns=1;i=100</Reference></References>
  </UAObjectType>
  <UAVariable NodeId="ns=1;i=111" BrowseName="1:LastService" ParentNodeId="ns=1;i=110" DataType="DateTime">
    <DisplayName>LastService</DisplayName>
    <References>
      <Reference ReferenceType="HasProperty" IsForward="false">ns=1;i=110</Reference>
      {MANDATORY}
    </References>
  </UAVariable>
  <UAVariable NodeId="ns=1;i=112" BrowseName="1:Interval" ParentNodeId="ns=1;i=110" DataType="Double">
    <DisplayName>Interval</DisplayName>
    <References>
      <Reference ReferenceType="HasProperty" IsForward="false">ns=1;i=110</Reference>
      {MANDATORY}
    </References>
  </UAVariable>
  <UAVariable NodeId="ns=1;i=113" BrowseName="1:Remark" ParentNodeId="ns=1;i=110" DataType="String">
    <DisplayName>Remark</DisplayName>
    <References>
      <Reference ReferenceType="HasProperty" IsForward="false">ns=1;i=110</Reference>
      {OPTIONAL}
    </References>
  </UAVariable>
  <UAObjectType NodeId="ns=1;i=120" BrowseName="1:ISerialType" IsAbstract="true">
    <DisplayName>ISerialType</DisplayName>
    <References>
      <Reference ReferenceType="HasSubtype" IsForward="false">i=17602</Reference>
      <Reference ReferenceType="HasInterface" IsForward="false">ns=1;i=300</Reference>
    </References>
  </UAObjectType>
  <UAVariable NodeId="ns=1;i=121" BrowseName="1:SerialNumber" ParentNodeId="ns=1;i=120" DataType="String">
    <DisplayName>SerialNumber</DisplayName>
    <References>
      <Reference ReferenceType="HasProperty" IsForward="false">ns=1;i=120</Reference>
      {MANDATORY}
    </References>
  </UAVariable>
  <UAObjectType NodeId="ns=1;i=200" BrowseName="1:PumpType">
    <DisplayName>PumpType</DisplayName>
    <References>
      <Reference ReferenceType="HasSubtype" IsForward="false">i=58</Reference>
      <Reference ReferenceType="HasInterface">ns=1;i=110</Reference>
    </References>
  </UAObjectType>
  <UAVariable NodeId="ns=1;i=201" BrowseName="1:Flow" ParentNodeId="ns=1;i=200" DataType="Double">
    <DisplayName>Flow</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=200</Reference>
      {MANDATORY}
    </References>
  </UAVariable>
  <UAVariable NodeId="ns=1;i=202" BrowseName="1:Interval" ParentNodeId="ns=1;i=200" DataType="Int32">
    <DisplayName>Interval</DisplayName>
    <Description>The pump's own interval</Description>
    <References>
      <Reference ReferenceType="HasProperty" IsForward="false">ns=1;i=200</Reference>
      {MANDATORY}
    </References>
  </UAVariable>
  <UAObjectType NodeId="ns=1;i=210" BrowseName="1:SubPumpType">
    <DisplayName>SubPumpType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">ns=1;i=200</Reference></References>
  </UAObjectType>
  <UAObjectType NodeId="ns=1;i=300" BrowseName="1:MotorType">
    <DisplayName>MotorType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=58</Reference></References>
  </UAObjectType>
</UANodeSet>"#
        );
        crate::xml::read_nodeset(&xml).unwrap()
    }

    #[test]
    fn copies_mandatory_members_of_the_interfaces_a_type_implements() {
        let mut set = interface_model();
        let pump =
            instantiate(&mut set, &local(), &id("ns=1;i=200"), name("1:Pump1"), None).unwrap();
        // 型自身の宣言、続いて Interface とその上位の Interface の宣言。Optional な Remark は作らない
        assert_eq!(
            child_names(&set, &pump),
            ["1:Flow", "1:Interval", "1:LastService", "1:ServiceLog"]
        );
        // 型が同じ BrowseName の宣言を持てば、型の宣言を使う
        let interval = child(&set, &pump, "1:Interval");
        let UANode::Variable(var) = node(&set, &interval) else {
            panic!("a Variable was expected");
        };
        assert_eq!(var.data_type, "Int32");
        assert_eq!(
            var.base.references[0],
            reference("HasProperty", false, &pump.to_string())
        );

        // 上位の型が実装する Interface の宣言も引き継ぐ
        let sub =
            instantiate(&mut set, &local(), &id("ns=1;i=210"), name("1:Pump2"), None).unwrap();
        assert_eq!(
            child_names(&set, &sub),
            ["1:Flow", "1:Interval", "1:LastService", "1:ServiceLog"]
        );

        // HasInterface は Interface 側に逆方向で記録されていてもよい
        let motor = instantiate(
            &mut set,
            &local(),
            &id("ns=1;i=300"),
            name("1:Motor1"),
            None,
        )
        .unwrap();
        assert_eq!(child_names(&set, &motor), ["1:SerialNumber"]);
    }

    #[test]
    fn copies_members_of_interfaces_defined_in_a_reference_nodeset() {
        let xml = format!(
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>{DI}</Uri></NamespaceUris>
  <Aliases><Alias Alias="HasInterface">i=17603</Alias></Aliases>
  <UAObjectType NodeId="ns=1;i=15035" BrowseName="1:IVendorNameplateType" IsAbstract="true">
    <DisplayName>IVendorNameplateType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=17602</Reference></References>
  </UAObjectType>
  <UAVariable NodeId="ns=1;i=15036" BrowseName="1:ProductCode" ParentNodeId="ns=1;i=15035" DataType="String">
    <DisplayName>ProductCode</DisplayName>
    <References>
      <Reference ReferenceType="HasProperty" IsForward="false">ns=1;i=15035</Reference>
      {MANDATORY}
    </References>
  </UAVariable>
  <UAObjectType NodeId="ns=1;i=1002" BrowseName="1:DeviceType">
    <DisplayName>DeviceType</DisplayName>
    <References>
      <Reference ReferenceType="HasSubtype" IsForward="false">i=58</Reference>
      <Reference ReferenceType="HasInterface">ns=1;i=15035</Reference>
    </References>
  </UAObjectType>
</UANodeSet>"#
        );
        let mut library = ReferenceLibrary::default();
        library.add(ReferenceNodeSet {
            path: "/models/Opc.Ua.Di.NodeSet2.xml".into(),
            name: "Opc.Ua.Di.NodeSet2.xml".into(),
            set: crate::xml::read_nodeset(&xml).unwrap(),
        });
        let mut set = device_model();
        // 編集中の型が参照用 NodeSet の型を継承し、その型が参照用 NodeSet の Interface を実装する
        let boiler =
            instantiate(&mut set, &library, &id("ns=1;i=3000"), name("1:B1"), None).unwrap();
        assert_eq!(child_names(&set, &boiler), ["1:Pressure", "2:ProductCode"]);
    }

    /// `urn:lib` を ns=2 に持つ参照用 NodeSet。Value の中で名前空間の番号と接頭辞を使う
    fn library_with_values() -> ReferenceLibrary {
        let mut library = ReferenceLibrary::default();
        library.add(ReferenceNodeSet {
            path: "/models/Lib.NodeSet2.xml".into(),
            name: "Lib.NodeSet2.xml".into(),
            set: crate::xml::read_nodeset(&format!(
                r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd" xmlns:uax="urn:types">
  <NamespaceUris><Uri>urn:base</Uri><Uri>urn:lib</Uri></NamespaceUris>
  <UAObjectType NodeId="ns=2;i=1" BrowseName="2:PumpType">
    <DisplayName>PumpType</DisplayName>
    <References><Reference ReferenceType="HasComponent">ns=2;i=2</Reference></References>
  </UAObjectType>
  <UAVariable NodeId="ns=2;i=2" BrowseName="2:Kind" DataType="NodeId">
    <DisplayName>Kind</DisplayName>
    <References>{MANDATORY}</References>
    <Value><uax:NodeId><uax:Identifier>ns=2;i=7</uax:Identifier></uax:NodeId></Value>
  </UAVariable>
  <UAVariableType NodeId="ns=2;i=3" BrowseName="2:KindType" DataType="QualifiedName">
    <DisplayName>KindType</DisplayName>
    <Value><uax:QualifiedName><uax:NamespaceIndex>2</uax:NamespaceIndex><uax:Name>A</uax:Name></uax:QualifiedName></Value>
  </UAVariableType>
  <UAVariableType NodeId="ns=2;i=4" BrowseName="2:OtherType" DataType="NodeId">
    <DisplayName>OtherType</DisplayName>
    <Value><NodeId><Identifier>ns=1;i=7</Identifier></NodeId></Value>
  </UAVariableType>
</UANodeSet>"#
            ))
            .unwrap(),
        });
        library
    }

    fn set_using_the_library() -> NodeSet {
        crate::xml::read_nodeset(
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:own</Uri><Uri>urn:x</Uri><Uri>urn:lib</Uri></NamespaceUris>
</UANodeSet>"#,
        )
        .unwrap()
    }

    #[test]
    fn maps_the_namespaces_inside_values_of_a_reference_nodeset() {
        let library = library_with_values();
        let mut set = set_using_the_library();
        instantiate(&mut set, &library, &id("ns=3;i=1"), name("1:P"), None).unwrap();
        instantiate(&mut set, &library, &id("ns=3;i=3"), name("1:K"), None).unwrap();
        let values: Vec<&UAVariable> = set
            .nodes
            .iter()
            .filter_map(|node| match node {
                UANode::Variable(variable) => Some(variable),
                _ => None,
            })
            .collect();
        assert_eq!(
            values[0].value.as_deref(),
            Some("<uax:NodeId><uax:Identifier>ns=3;i=7</uax:Identifier></uax:NodeId>")
        );
        assert_eq!(
            values[1].value.as_deref(),
            Some("<uax:QualifiedName><uax:NamespaceIndex>3</uax:NamespaceIndex><uax:Name>A</uax:Name></uax:QualifiedName>")
        );
        // 参照用 NodeSet のルートで宣言された接頭辞は、作ったノードで宣言する
        for variable in values {
            assert_eq!(
                variable.base.extras.attributes,
                [("xmlns:uax".to_string(), "urn:types".to_string())]
            );
        }
    }

    #[test]
    fn rejects_values_that_use_a_namespace_missing_from_the_model() {
        let library = library_with_values();
        let mut set = set_using_the_library();
        let before = set.clone();
        assert_eq!(
            instantiate(&mut set, &library, &id("ns=3;i=4"), name("1:O"), None),
            Err(EditError::NamespaceNotInModel("urn:base".into()))
        );
        assert_eq!(set, before);
    }

    #[test]
    fn does_not_declare_prefixes_again_for_types_of_the_same_nodeset() {
        let mut set = types();
        let before = set.nodes.len();
        let library = ReferenceLibrary::default();
        instantiate(&mut set, &library, &id("ns=1;i=1001"), name("1:B"), None).unwrap();
        assert!(set.nodes[before..]
            .iter()
            .all(|node| node.base().extras.is_empty()));
    }
}
