//! ノードのプロパティ（HasProperty でつながった子の Variable）の検索

use std::collections::HashMap;

use super::reference_type::is_reference_type;
use super::standard_ids::HAS_PROPERTY_ID;
use super::{NodeId, NodeSet, QualifiedName, Reference, UANode, UAVariable};

/// `owner` の BrowseName が `name` のプロパティ（位置, ノード）。
/// HasProperty は子の逆方向参照・`owner` の順方向参照のどちらに記録されていてもよい
pub(super) fn find_property<'a>(
    set: &'a NodeSet,
    owner: &NodeId,
    name: &QualifiedName,
) -> Option<(usize, &'a UAVariable)> {
    let owner_references = set
        .find_node(owner)
        .map(|node| node.base().references.as_slice())
        .unwrap_or_default();
    let is_property =
        |reference: &Reference| is_reference_type(set, &reference.reference_type, HAS_PROPERTY_ID);
    set.nodes.iter().enumerate().find_map(|(index, node)| {
        let UANode::Variable(var) = node else {
            return None;
        };
        // 参照型の判定は重いので、名前の合うノードだけ、相手の合う参照だけ調べる
        if &var.base.browse_name != name {
            return None;
        }
        let recorded_by_child = || {
            let mut references = var.base.references.iter();
            references.any(|r| !r.is_forward && &r.target == owner && is_property(r))
        };
        let recorded_by_owner = || {
            let mut references = owner_references.iter();
            references.any(|r| r.is_forward && r.target == var.base.node_id && is_property(r))
        };
        (recorded_by_child() || recorded_by_owner()).then_some((index, var))
    })
}

/// すべてのノードのプロパティ。多くのノードについて [`find_property`] と同じ検索をするときに使う
pub(super) struct Properties<'a> {
    /// 持ち主 → プロパティ（NodeSet 内の出現順）
    by_owner: HashMap<&'a NodeId, Vec<&'a UAVariable>>,
}

impl<'a> Properties<'a> {
    pub(super) fn new(set: &'a NodeSet) -> Self {
        let mut known: HashMap<&str, bool> = HashMap::new();
        let mut is_property = |reference: &'a Reference| {
            *known
                .entry(reference.reference_type.as_str())
                .or_insert_with(|| {
                    is_reference_type(set, &reference.reference_type, HAS_PROPERTY_ID)
                })
        };
        // 順方向の参照は、同じ NodeId のノードが複数あれば最初のものだけを使う
        let mut forward_owners: HashMap<&NodeId, Vec<&NodeId>> = HashMap::new();
        for index in set.node_positions().into_values() {
            let base = set.nodes[index].base();
            for r in base.references.iter().filter(|r| r.is_forward) {
                if is_property(r) {
                    let owners = forward_owners.entry(&r.target).or_default();
                    owners.push(&base.node_id);
                }
            }
        }
        let mut by_owner: HashMap<&NodeId, Vec<&UAVariable>> = HashMap::new();
        for node in &set.nodes {
            let UANode::Variable(var) = node else {
                continue;
            };
            let references = var.base.references.iter().filter(|r| !r.is_forward);
            let recorded_by_child = references.filter(|r| is_property(r)).map(|r| &r.target);
            let recorded_by_owner = forward_owners.get(&var.base.node_id).into_iter().flatten();
            for owner in recorded_by_child.chain(recorded_by_owner.copied()) {
                by_owner.entry(owner).or_default().push(var);
            }
        }
        Self { by_owner }
    }

    /// `owner` の BrowseName が `name` のプロパティ
    pub(super) fn find(&self, owner: &NodeId, name: &QualifiedName) -> Option<&'a UAVariable> {
        let properties = self.by_owner.get(owner)?;
        let mut found = properties
            .iter()
            .filter(|var| &var.base.browse_name == name);
        found.next().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pump（子の側に記録）・Valve（持ち主の側に記録）と、同じ NodeId・同じ名前のノード、
    /// HasComponent の子、NodeSet に無い持ち主のプロパティ
    const XML: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:plant</Uri></NamespaceUris>
  <Aliases><Alias Alias="Prop">i=46</Alias></Aliases>
  <UAObject NodeId="ns=1;i=1" BrowseName="1:Pump"><DisplayName>Pump</DisplayName></UAObject>
  <UAObject NodeId="ns=1;i=2" BrowseName="1:Valve">
    <DisplayName>Valve</DisplayName>
    <References>
      <Reference ReferenceType="i=46">ns=1;i=12</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=13</Reference>
    </References>
  </UAObject>
  <UAObject NodeId="ns=1;i=2" BrowseName="1:Copy">
    <DisplayName>Copy</DisplayName>
    <References><Reference ReferenceType="HasProperty">ns=1;i=13</Reference></References>
  </UAObject>
  <UAVariable NodeId="ns=1;i=11" BrowseName="Unit" DataType="String">
    <DisplayName>First</DisplayName>
    <References><Reference ReferenceType="Prop" IsForward="false">ns=1;i=1</Reference></References>
  </UAVariable>
  <UAVariable NodeId="ns=1;i=12" BrowseName="Unit" DataType="String">
    <DisplayName>Second</DisplayName>
    <References><Reference ReferenceType="HasProperty" IsForward="false">ns=1;i=1</Reference></References>
  </UAVariable>
  <UAVariable NodeId="ns=1;i=13" BrowseName="Range" DataType="String">
    <DisplayName>Third</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1</Reference>
      <Reference ReferenceType="HasProperty" IsForward="false">i=2253</Reference>
    </References>
  </UAVariable>
</UANodeSet>"#;

    #[test]
    fn finds_the_first_property_recorded_on_either_side() {
        let set = crate::xml::read_nodeset(XML).unwrap();
        let properties = Properties::new(&set);
        for (owner, name, expected) in [
            ("ns=1;i=1", "Unit", Some("First")),
            ("ns=1;i=2", "Unit", Some("Second")),
            ("ns=1;i=1", "Range", None),
            ("ns=1;i=2", "Range", None),
            ("i=2253", "Range", Some("Third")),
            ("ns=1;i=9", "Unit", None),
        ] {
            let owner: NodeId = owner.parse().unwrap();
            let name = QualifiedName::new(0, name);
            let display_name = |var: &UAVariable| var.base.display_name.text.clone();
            assert_eq!(
                properties.find(&owner, &name).map(display_name).as_deref(),
                expected,
                "{owner} {name}"
            );
            assert_eq!(
                find_property(&set, &owner, &name)
                    .map(|(_, var)| display_name(var))
                    .as_deref(),
                expected,
                "{owner} {name}"
            );
        }
    }
}
