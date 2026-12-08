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
