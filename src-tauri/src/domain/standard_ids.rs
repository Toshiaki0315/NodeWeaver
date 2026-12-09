//! 複数のモジュールで使う標準ノード（ns=0 の数値 NodeId）の番号

use super::{NodeId, NodeSet};

/// 標準ノード（ns=0）の数値 NodeId
pub(super) fn ns0(id: u32) -> NodeId {
    NodeId::numeric(0, id)
}

/// 標準ノード `id` の書き方。NodeSet に Alias があればその名前、無ければ NodeId の表記
pub(super) fn alias_or_node_id(set: &NodeSet, id: u32) -> String {
    set.alias_or_node_id(&ns0(id))
}

pub(super) const STRUCTURE_ID: u32 = 22;
pub(super) const ENUMERATION_ID: u32 = 29;
pub(super) const HAS_MODELLING_RULE_ID: u32 = 37;
pub(super) const HAS_ENCODING_ID: u32 = 38;
pub(super) const HAS_TYPE_DEFINITION_ID: u32 = 40;
pub(super) const HAS_SUBTYPE_ID: u32 = 45;
pub(super) const HAS_PROPERTY_ID: u32 = 46;
pub(super) const HAS_COMPONENT_ID: u32 = 47;
pub(super) const PROPERTY_TYPE_ID: u32 = 68;
pub(super) const MANDATORY_ID: u32 = 78;
pub(super) const OPTIONAL_ID: u32 = 80;
pub(super) const OBJECTS_FOLDER_ID: u32 = 85;
pub(super) const UNION_ID: u32 = 12756;
pub(super) const HAS_INTERFACE_ID: u32 = 17603;

// 標準の参照型の名前（新しく書く参照に使う。読むときは表記を問わず is_reference_type で比べる）
pub(super) const ORGANIZES: &str = "Organizes";
pub(super) const HAS_MODELLING_RULE: &str = "HasModellingRule";
pub(super) const HAS_TYPE_DEFINITION: &str = "HasTypeDefinition";
pub(super) const HAS_SUBTYPE: &str = "HasSubtype";
pub(super) const HAS_PROPERTY: &str = "HasProperty";
pub(super) const HAS_COMPONENT: &str = "HasComponent";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::graph::OTHER_REFERENCE_TYPES;
    use crate::domain::hierarchy::HIERARCHICAL_REFERENCE_TYPES;

    #[test]
    fn reference_type_names_are_those_of_their_ids() {
        let known: Vec<_> = HIERARCHICAL_REFERENCE_TYPES
            .iter()
            .chain(OTHER_REFERENCE_TYPES.iter())
            .collect();
        for (name, id) in [
            (ORGANIZES, 35),
            (HAS_MODELLING_RULE, HAS_MODELLING_RULE_ID),
            (HAS_TYPE_DEFINITION, HAS_TYPE_DEFINITION_ID),
            (HAS_SUBTYPE, HAS_SUBTYPE_ID),
            (HAS_PROPERTY, HAS_PROPERTY_ID),
            (HAS_COMPONENT, HAS_COMPONENT_ID),
        ] {
            assert!(known.contains(&&(name, id)), "{name} = i={id}");
        }
    }
}
