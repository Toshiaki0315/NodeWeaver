import { useId, useRef, useState, type FormEvent } from 'react';
import type { AccessAttributes, RolePermission, UANode } from '../types/nodeset';
import { useI18n } from '../i18n/I18nProvider';

/** OPC UA の標準のロール（Part 18） */
export const WELL_KNOWN_ROLES: [name: string, nodeId: string][] = [
  ['Anonymous', 'i=15644'],
  ['AuthenticatedUser', 'i=15656'],
  ['Observer', 'i=15668'],
  ['Operator', 'i=15680'],
  ['Engineer', 'i=16036'],
  ['Supervisor', 'i=15692'],
  ['ConfigureAdmin', 'i=15716'],
  ['SecurityAdmin', 'i=15704'],
];

/** チェックボックスで切り替える PermissionType のビット（ほかのビットはそのまま保つ） */
export const PERMISSION_BITS: [name: string, bit: number][] = [
  ['Browse', 1],
  ['Read', 32],
  ['Write', 64],
  ['ReceiveEvents', 2048],
  ['Call', 4096],
];

interface Row extends RolePermission {
  key: number;
}

const toRows = (permissions: RolePermission[] = []): Row[] =>
  permissions.map((permission, key) => ({ ...permission, key }));

/** 0 以上 `max` 以下の整数として読む。読めなければ null */
function unsigned(text: string, max: number): number | null {
  const trimmed = text.trim();
  if (!/^\d+$/.test(trimmed)) {
    return null;
  }
  const value = Number(trimmed);
  return value <= max ? value : null;
}

interface AccessFormProps {
  node: UANode;
  onUpdate: (access: AccessAttributes) => void;
}

/**
 * WriteMask・UserWriteMask・AccessRestrictions・RolePermissions と、Variable の
 * MinimumSamplingInterval を編集する。ノードや内容が変わったら親が key で作り直す
 */
export function AccessForm({ node, onUpdate }: AccessFormProps) {
  const id = useId();
  const { t } = useI18n();
  const isVariable = node.nodeClass === 'Variable';
  const originalInterval = (isVariable && node.minimumSamplingInterval) || '';
  const [writeMask, setWriteMask] = useState(String(node.writeMask ?? 0));
  const [userWriteMask, setUserWriteMask] = useState(String(node.userWriteMask ?? 0));
  const [restrictions, setRestrictions] = useState(
    node.accessRestrictions === undefined ? '' : String(node.accessRestrictions),
  );
  const [interval, setInterval] = useState(originalInterval);
  const [roles, setRoles] = useState(() => toRows(node.rolePermissions));
  const nextKey = useRef(roles.length);

  const access = (
    write: string,
    userWrite: string,
    restricted: string,
    sampling: string,
    rows: RolePermission[],
  ): AccessAttributes | null => {
    const mask = unsigned(write, 0xffffffff);
    const userMask = unsigned(userWrite, 0xffffffff);
    const accessRestrictions = restricted.trim() === '' ? undefined : unsigned(restricted, 0xffff);
    if (mask === null || userMask === null || accessRestrictions === null) {
      return null;
    }
    return {
      writeMask: mask,
      userWriteMask: userMask,
      accessRestrictions,
      minimumSamplingInterval: sampling.trim() || undefined,
      rolePermissions: rows
        .filter((row) => row.roleId.trim() !== '')
        .map((row) => ({ roleId: row.roleId.trim(), permissions: row.permissions })),
    };
  };
  const edited = access(writeMask, userWriteMask, restrictions, interval, roles);
  const original = access(
    String(node.writeMask ?? 0),
    String(node.userWriteMask ?? 0),
    node.accessRestrictions === undefined ? '' : String(node.accessRestrictions),
    originalInterval,
    node.rolePermissions ?? [],
  );
  const changed = edited !== null && JSON.stringify(edited) !== JSON.stringify(original);

  const handleSubmit = (event: FormEvent) => {
    event.preventDefault();
    if (changed) {
      onUpdate(edited);
    }
  };
  const updateRole = (index: number, change: Partial<RolePermission>) =>
    setRoles(roles.map((row, i) => (i === index ? { ...row, ...change } : row)));

  return (
    <form
      className="variable-attributes access-form"
      onSubmit={handleSubmit}
      aria-labelledby={`${id}-heading`}
    >
      <h3 id={`${id}-heading`}>{t.accessAndPermissions}</h3>
      <label htmlFor={`${id}-write`}>WriteMask</label>
      <input
        id={`${id}-write`}
        type="number"
        min={0}
        value={writeMask}
        onChange={(e) => setWriteMask(e.target.value)}
      />
      <label htmlFor={`${id}-user-write`}>UserWriteMask</label>
      <input
        id={`${id}-user-write`}
        type="number"
        min={0}
        value={userWriteMask}
        onChange={(e) => setUserWriteMask(e.target.value)}
      />
      <label htmlFor={`${id}-restrictions`}>AccessRestrictions</label>
      <input
        id={`${id}-restrictions`}
        value={restrictions}
        placeholder={t.namespaceDefault}
        title={t.accessRestrictionsHint}
        onChange={(e) => setRestrictions(e.target.value)}
      />
      {isVariable && (
        <>
          <label htmlFor={`${id}-interval`}>MinimumSamplingInterval</label>
          <input
            id={`${id}-interval`}
            value={interval}
            placeholder="ms"
            onChange={(e) => setInterval(e.target.value)}
          />
        </>
      )}
      <fieldset className="translations">
        <legend>RolePermissions</legend>
        <datalist id={`${id}-roles`}>
          {WELL_KNOWN_ROLES.map(([name, nodeId]) => (
            <option key={nodeId} value={nodeId}>
              {name}
            </option>
          ))}
        </datalist>
        {roles.map((row, i) => (
          <div key={row.key} className="role-permission">
            <div className="translation-row">
              <input
                aria-label={t.roleOf(i + 1)}
                list={`${id}-roles`}
                value={row.roleId}
                placeholder="i=15680"
                onChange={(e) => updateRole(i, { roleId: e.target.value })}
              />
              <button
                type="button"
                aria-label={t.removeRolePermission(i + 1)}
                onClick={() => setRoles(roles.filter((_, j) => j !== i))}
              >
                ×
              </button>
            </div>
            <div className="permission-bits">
              {PERMISSION_BITS.map(([name, bit]) => (
                <label key={name}>
                  <input
                    type="checkbox"
                    aria-label={t.permissionOfRole(name, i + 1)}
                    checked={(row.permissions & bit) !== 0}
                    onChange={() => updateRole(i, { permissions: (row.permissions ^ bit) >>> 0 })}
                  />
                  {name}
                </label>
              ))}
            </div>
          </div>
        ))}
        <button
          type="button"
          onClick={() =>
            setRoles([...roles, { key: nextKey.current++, roleId: '', permissions: 1 }])
          }
        >
          {t.addRolePermission}
        </button>
      </fieldset>
      <button type="submit" disabled={!changed}>
        {t.apply}
      </button>
    </form>
  );
}
