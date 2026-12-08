import { useId, useState, type FormEvent } from 'react';
import type { AvailableMember, MemberChoice } from '../types/nodeset';
import { hasQualifiedName } from './format';
import { useI18n } from '../i18n/I18nProvider';

/** 追加できるメンバーの読み込み結果（読み込み中は null） */
export type TypeMembersResult = { members: AvailableMember[] } | { error: string } | null;

interface TypeMembersFormProps {
  result: TypeMembersResult;
  onAdd: (members: MemberChoice[]) => void;
}

const isPlaceholder = (member: AvailableMember) => member.modellingRule.endsWith('Placeholder');

/**
 * インスタンスに、型のインスタンス宣言（Optional・Placeholder など）から選んだ子を加える。
 * Placeholder は、作る子の BrowseName を入れたものだけを加える。
 * 追加できるものが無ければ何も表示しない。ノードや内容が変わったら親が key で作り直す
 */
export function TypeMembersForm({ result, onAdd }: TypeMembersFormProps) {
  const id = useId();
  const { t } = useI18n();
  const [checked, setChecked] = useState<ReadonlySet<string>>(new Set());
  const [names, setNames] = useState<Readonly<Record<string, string>>>({});
  if (result === null) {
    return null;
  }
  if ('error' in result) {
    return <p className="error-text">{t.failedToLoadTypeMembers(result.error)}</p>;
  }
  if (result.members.length === 0) {
    return null;
  }

  const choices: MemberChoice[] = result.members.flatMap((member) => {
    if (!isPlaceholder(member)) {
      return checked.has(member.browseName) ? [{ declaration: member.browseName }] : [];
    }
    const name = names[member.browseName] ?? '';
    return hasQualifiedName(name)
      ? [{ declaration: member.browseName, browseName: name.trim() }]
      : [];
  });

  const toggle = (browseName: string) => {
    const next = new Set(checked);
    if (!next.delete(browseName)) {
      next.add(browseName);
    }
    setChecked(next);
  };

  const handleSubmit = (event: FormEvent) => {
    event.preventDefault();
    if (choices.length > 0) {
      onAdd(choices);
    }
  };

  return (
    <form className="type-members inherited-members variable-attributes" onSubmit={handleSubmit} aria-labelledby={`${id}-heading`}>
      <h3 id={`${id}-heading`}>{t.addTypeMembers}</h3>
      <table>
        <thead>
          <tr>
            <th>BrowseName</th>
            <th>NodeClass</th>
            <th>ModellingRule</th>
            <th>{t.declaredBy}</th>
          </tr>
        </thead>
        <tbody>
          {result.members.map((member) => (
            <tr key={member.browseName}>
              <td title={member.displayName}>
                {isPlaceholder(member) ? (
                  <label>
                    {member.browseName}
                    <input
                      aria-label={t.placeholderChildName(member.browseName)}
                      value={names[member.browseName] ?? ''}
                      placeholder="1:Name"
                      onChange={(e) => setNames({ ...names, [member.browseName]: e.target.value })}
                    />
                  </label>
                ) : (
                  <label className="checkbox">
                    <input
                      type="checkbox"
                      checked={checked.has(member.browseName)}
                      onChange={() => toggle(member.browseName)}
                    />
                    {member.browseName}
                  </label>
                )}
              </td>
              <td>{member.nodeClass}</td>
              <td>{member.modellingRule}</td>
              <td>{member.declaredByLabel}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <button type="submit" disabled={choices.length === 0}>
        {t.addMembers}
      </button>
    </form>
  );
}
