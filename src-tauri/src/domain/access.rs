//! アクセスに関する属性（WriteMask・UserWriteMask・AccessRestrictions・RolePermissions と、
//! Variable の MinimumSamplingInterval）の編集

use std::collections::HashSet;

use serde::Deserialize;

use super::editor::EditError;
use super::{NodeId, NodeSet, RolePermission, UANode};

/// アクセスに関する属性
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccessAttributes {
    #[serde(default)]
    pub write_mask: u32,
    #[serde(default)]
    pub user_write_mask: u32,
    /// 省略すると名前空間の既定に従う
    #[serde(default)]
    pub access_restrictions: Option<u16>,
    #[serde(default)]
    pub role_permissions: Vec<RolePermission>,
    /// ミリ秒（0 以上の数、または -1）。Variable だけが持つ
    #[serde(default)]
    pub minimum_sampling_interval: Option<String>,
}

/// MinimumSamplingInterval の表記を確かめる（0 以上の数、または不定を表す -1）
fn sampling_interval(raw: Option<String>) -> Result<Option<String>, EditError> {
    let Some(raw) = raw.map(|r| r.trim().to_string()).filter(|r| !r.is_empty()) else {
        return Ok(None);
    };
    match raw.parse::<f64>() {
        Ok(value) if value.is_finite() && (value >= 0.0 || value == -1.0) => Ok(Some(raw)),
        _ => Err(EditError::InvalidSamplingInterval(raw)),
    }
}

/// `node_id` のノードのアクセスに関する属性を置き換える。
/// ロールは Alias 名か NodeId で、同じロールは 1 回だけ書ける。失敗したときは `set` を変更しない
pub(super) fn update_access(
    set: &mut NodeSet,
    node_id: &NodeId,
    access: AccessAttributes,
) -> Result<(), EditError> {
    let index = set
        .nodes
        .iter()
        .position(|n| n.node_id() == node_id)
        .ok_or_else(|| EditError::NodeNotFound(node_id.clone()))?;
    let interval = sampling_interval(access.minimum_sampling_interval)?;
    if interval.is_some() && !matches!(set.nodes[index], UANode::Variable(_)) {
        return Err(EditError::NotAVariable(node_id.clone()));
    }
    let mut roles = HashSet::new();
    let mut role_permissions = Vec::new();
    for permission in access.role_permissions {
        let role_id = permission.role_id.trim().to_string();
        let resolved = set
            .resolve_node_id(&role_id)
            .map_err(|_| EditError::InvalidRole(role_id.clone()))?;
        if !roles.insert(resolved) {
            return Err(EditError::DuplicateRole(role_id));
        }
        role_permissions.push(RolePermission {
            role_id,
            permissions: permission.permissions,
        });
    }

    let node = &mut set.nodes[index];
    if let UANode::Variable(variable) = node {
        variable.minimum_sampling_interval = interval;
    }
    let base = node.base_mut();
    base.write_mask = access.write_mask;
    base.user_write_mask = access.user_write_mask;
    base.access_restrictions = access.access_restrictions;
    base.role_permissions = role_permissions;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Edit, NodeSetEditor};
    use crate::xml::{read_nodeset, write_nodeset};

    const MODEL: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:vendor</Uri></NamespaceUris>
  <Aliases><Alias Alias="Operator">i=15680</Alias></Aliases>
  <UAObject NodeId="ns=1;i=1" BrowseName="1:Pump">
    <DisplayName>Pump</DisplayName>
  </UAObject>
  <UAVariable NodeId="ns=1;i=2" BrowseName="1:Speed" DataType="Double">
    <DisplayName>Speed</DisplayName>
  </UAVariable>
</UANodeSet>"#;

    fn id(value: u32) -> NodeId {
        NodeId::numeric(1, value)
    }

    fn role(role_id: &str, permissions: u32) -> RolePermission {
        RolePermission {
            role_id: role_id.into(),
            permissions,
        }
    }

    #[test]
    fn replaces_the_access_attributes_and_writes_them() {
        let mut set = read_nodeset(MODEL).unwrap();
        let access = AccessAttributes {
            write_mask: 64,
            user_write_mask: 0,
            access_restrictions: Some(3),
            role_permissions: vec![role(" Operator ", 97), role("i=15668", 33)],
            minimum_sampling_interval: Some(" 100 ".into()),
        };
        update_access(&mut set, &id(2), access).unwrap();
        let UANode::Variable(speed) = set.find_node(&id(2)).unwrap() else {
            unreachable!()
        };
        assert_eq!(speed.minimum_sampling_interval.as_deref(), Some("100"));
        assert_eq!(speed.base.write_mask, 64);
        assert_eq!(speed.base.access_restrictions, Some(3));
        assert_eq!(
            speed.base.role_permissions,
            [role("Operator", 97), role("i=15668", 33)]
        );

        let xml = write_nodeset(&set);
        assert!(
            xml.contains(r#"WriteMask="64" AccessRestrictions="3" DataType="Double" MinimumSamplingInterval="100""#),
            "{xml}"
        );
        assert!(xml.contains(r#"<RolePermission Permissions="97">Operator</RolePermission>"#));
        assert_eq!(read_nodeset(&xml).unwrap().nodes, set.nodes);

        update_access(&mut set, &id(2), AccessAttributes::default()).unwrap();
        let xml = write_nodeset(&set);
        assert!(!xml.contains("WriteMask") && !xml.contains("RolePermission"));
        assert!(!xml.contains("MinimumSamplingInterval"));
    }

    #[test]
    fn accepts_the_sampling_intervals_of_the_specification() {
        for raw in ["0", "-1", "250.5"] {
            assert_eq!(sampling_interval(Some(raw.into())), Ok(Some(raw.into())));
        }
        assert_eq!(sampling_interval(Some("  ".into())), Ok(None));
        assert_eq!(sampling_interval(None), Ok(None));
        for raw in ["fast", "-2", "NaN", "inf"] {
            assert_eq!(
                sampling_interval(Some(raw.into())),
                Err(EditError::InvalidSamplingInterval(raw.into()))
            );
        }
    }

    #[test]
    fn rejects_what_cannot_be_set() {
        let mut set = read_nodeset(MODEL).unwrap();
        let before = set.clone();
        let with_interval = AccessAttributes {
            minimum_sampling_interval: Some("100".into()),
            ..AccessAttributes::default()
        };
        assert_eq!(
            update_access(&mut set, &id(1), with_interval),
            Err(EditError::NotAVariable(id(1)))
        );
        let with_roles = |role_permissions| AccessAttributes {
            role_permissions,
            ..AccessAttributes::default()
        };
        assert_eq!(
            update_access(&mut set, &id(1), with_roles(vec![role("Nobody", 1)])),
            Err(EditError::InvalidRole("Nobody".into()))
        );
        // Alias と NodeId で同じロール
        assert_eq!(
            update_access(
                &mut set,
                &id(1),
                with_roles(vec![role("Operator", 1), role("i=15680", 32)])
            ),
            Err(EditError::DuplicateRole("i=15680".into()))
        );
        assert_eq!(
            update_access(&mut set, &id(9), AccessAttributes::default()),
            Err(EditError::NodeNotFound(id(9)))
        );
        assert_eq!(set, before);
    }

    #[test]
    fn the_editor_applies_the_edit_and_undoes_it() {
        let mut editor = NodeSetEditor::new(read_nodeset(MODEL).unwrap());
        let edit: Edit = serde_json::from_value(serde_json::json!({
            "type": "updateAccess",
            "nodeId": "ns=1;i=1",
            "writeMask": 32,
            "rolePermissions": [{ "roleId": "i=15680", "permissions": 4097 }],
        }))
        .unwrap();
        assert_eq!(editor.apply(edit), Ok(Some(id(1))));
        let base = editor.set().find_node(&id(1)).unwrap().base();
        assert_eq!(base.write_mask, 32);
        assert_eq!(base.role_permissions, [role("i=15680", 4097)]);
        editor.undo().unwrap();
        assert_eq!(editor.set().find_node(&id(1)).unwrap().base().write_mask, 0);
    }
}
