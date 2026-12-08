import { screen, fireEvent } from '@testing-library/react';
import { describe, it, expect, vi } from 'vitest';
import { renderInEnglish, renderInJapanese } from './i18n';
import { AccessForm } from '../components/AccessForm';
import type { UANode } from '../types/nodeset';

const speed: UANode = {
  nodeClass: 'Variable',
  nodeId: 'ns=1;i=2',
  browseName: '1:Speed',
  displayName: { text: 'Speed' },
  references: [],
  dataType: 'Double',
  valueRank: -1,
  accessLevel: 1,
  userAccessLevel: 1,
  historizing: false,
  writeMask: 64,
  userWriteMask: 32,
  accessRestrictions: 3,
  minimumSamplingInterval: '100',
  // Browse | Read | Write と、チェックボックスに無い ReadHistory (4)
  rolePermissions: [{ roleId: 'i=15680', permissions: 1 + 32 + 64 + 4 }],
};

const pump: UANode = {
  nodeClass: 'Object',
  nodeId: 'ns=1;i=1',
  browseName: '1:Pump',
  displayName: { text: 'Pump' },
  references: [],
  eventNotifier: 0,
};

function renderForm(node: UANode = speed) {
  const onUpdate = vi.fn();
  renderInEnglish(<AccessForm node={node} onUpdate={onUpdate} />);
  return onUpdate;
}

const apply = () => fireEvent.click(screen.getByRole('button', { name: 'Apply' }));
const change = (label: string, value: string) =>
  fireEvent.change(screen.getByLabelText(label), { target: { value } });

describe('AccessForm', () => {
  it('shows the access attributes of the node', () => {
    renderForm();
    expect(screen.getByRole('form', { name: 'Access and permissions' })).toBeInTheDocument();
    expect(screen.getByLabelText('WriteMask')).toHaveValue(64);
    expect(screen.getByLabelText('UserWriteMask')).toHaveValue(32);
    expect(screen.getByLabelText('AccessRestrictions')).toHaveValue('3');
    expect(screen.getByLabelText('MinimumSamplingInterval')).toHaveValue('100');
    expect(screen.getByLabelText('Role 1')).toHaveValue('i=15680');
    expect(screen.getByLabelText('Write of role 1')).toBeChecked();
    expect(screen.getByLabelText('Call of role 1')).not.toBeChecked();
    expect(screen.getByRole('button', { name: 'Apply' })).toBeDisabled();
  });

  it('has no sampling interval for nodes other than Variables', () => {
    renderForm(pump);
    expect(screen.getByLabelText('WriteMask')).toHaveValue(0);
    expect(screen.getByLabelText('AccessRestrictions')).toHaveValue('');
    expect(screen.queryByLabelText('MinimumSamplingInterval')).toBeNull();
    expect(screen.queryByLabelText('Role 1')).toBeNull();
  });

  it('submits the edited attributes and keeps the other permission bits', () => {
    const onUpdate = renderForm();
    change('WriteMask', '0');
    change('AccessRestrictions', ' ');
    change('MinimumSamplingInterval', '250');
    fireEvent.click(screen.getByLabelText('Write of role 1'));
    fireEvent.click(screen.getByLabelText('Call of role 1'));
    apply();
    expect(onUpdate).toHaveBeenCalledWith({
      writeMask: 0,
      userWriteMask: 32,
      accessRestrictions: undefined,
      minimumSamplingInterval: '250',
      rolePermissions: [{ roleId: 'i=15680', permissions: 1 + 32 + 4 + 4096 }],
    });
  });

  it('adds and removes role permissions, skipping rows without a role', () => {
    const onUpdate = renderForm(pump);
    fireEvent.click(screen.getByRole('button', { name: 'Add role permission' }));
    fireEvent.click(screen.getByRole('button', { name: 'Add role permission' }));
    // 新しい行は Browse だけ
    expect(screen.getByLabelText('Browse of role 1')).toBeChecked();
    change('Role 1', ' i=15668 ');
    fireEvent.click(screen.getByLabelText('Read of role 1'));
    apply();
    expect(onUpdate).toHaveBeenCalledWith({
      writeMask: 0,
      userWriteMask: 0,
      accessRestrictions: undefined,
      minimumSamplingInterval: undefined,
      rolePermissions: [{ roleId: 'i=15668', permissions: 33 }],
    });

    fireEvent.click(screen.getByRole('button', { name: 'Remove role permission 1' }));
    expect(screen.getByLabelText('Role 1')).toHaveValue('');
    expect(screen.getByRole('button', { name: 'Apply' })).toBeDisabled();
  });

  it('does not submit numbers that are not valid', () => {
    const onUpdate = renderForm(pump);
    change('AccessRestrictions', 'x');
    expect(screen.getByRole('button', { name: 'Apply' })).toBeDisabled();
    change('AccessRestrictions', '1');
    change('WriteMask', '');
    expect(screen.getByRole('button', { name: 'Apply' })).toBeDisabled();
    fireEvent.submit(screen.getByRole('form', { name: 'Access and permissions' }));
    expect(onUpdate).not.toHaveBeenCalled();
  });

  it('offers the well-known roles', () => {
    renderForm(pump);
    fireEvent.click(screen.getByRole('button', { name: 'Add role permission' }));
    const list = document.getElementById(screen.getByLabelText('Role 1').getAttribute('list')!)!;
    expect(list.querySelector('option[value="i=15680"]')).toHaveTextContent('Operator');
  });

  it('is translated', () => {
    renderInJapanese(<AccessForm node={pump} onUpdate={vi.fn()} />);
    expect(screen.getByRole('form', { name: 'アクセスと権限' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'ロールの権限を追加' })).toBeInTheDocument();
  });
});
