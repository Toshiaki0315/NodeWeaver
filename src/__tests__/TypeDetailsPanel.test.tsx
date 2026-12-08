import { screen, fireEvent, within } from '@testing-library/react';
import { describe, it, expect, vi } from 'vitest';
import { renderInEnglish, renderInJapanese } from './i18n';
import { TypeDetailsPanel, type TypeDetailsResult } from '../components/TypeDetailsPanel';
import type { TypeDetails } from '../types/nodeset';

const device: TypeDetails = {
  nodeId: 'ns=2;i=1002',
  label: 'DeviceType',
  browseName: '2:DeviceType',
  nodeClass: 'ObjectType',
  local: false,
  isAbstract: true,
  description: 'A device',
  supertype: 'i=58',
  members: [
    {
      browseName: '2:SerialNumber',
      displayName: 'SerialNumber',
      nodeClass: 'Variable',
      referenceType: 'HasProperty',
      modellingRule: 'Mandatory',
      declaredBy: 'ns=2;i=1002',
      declaredByLabel: 'DeviceType',
    },
    {
      browseName: '2:ProductCode',
      displayName: 'ProductCode',
      nodeClass: 'Variable',
      referenceType: 'HasProperty',
      declaredBy: 'ns=2;i=15035',
      declaredByLabel: 'IVendorNameplateType',
    },
  ],
};

function renderPanel(result: TypeDetailsResult) {
  const onClose = vi.fn();
  renderInEnglish(<TypeDetailsPanel result={result} onClose={onClose} />);
  return onClose;
}

describe('TypeDetailsPanel', () => {
  it('shows the type and its members without anything to edit', () => {
    const onClose = renderPanel({ details: device });
    const panel = screen.getByRole('region', { name: 'DeviceType' });
    expect(within(panel).getByText('Type of a reference NodeSet (read-only)')).toBeInTheDocument();
    expect(within(panel).getByText('ns=2;i=1002')).toBeInTheDocument();
    expect(within(panel).getByText('2:DeviceType')).toBeInTheDocument();
    expect(within(panel).getByText('ObjectType (abstract)')).toBeInTheDocument();
    expect(within(panel).getByText('i=58')).toBeInTheDocument();
    expect(within(panel).getByText('A device')).toBeInTheDocument();
    const rows = within(within(panel).getByRole('table', { name: 'Members' })).getAllByRole('row');
    expect(rows).toHaveLength(3);
    expect(rows[1]).toHaveTextContent('2:SerialNumberVariableHasPropertyMandatoryDeviceType');
    expect(rows[2]).toHaveTextContent('2:ProductCodeVariableHasProperty—IVendorNameplateType');
    expect(within(panel).queryByRole('textbox')).toBeNull();
    fireEvent.click(within(panel).getByRole('button', { name: 'Close' }));
    expect(onClose).toHaveBeenCalled();
  });

  it('shows types without members, supertype or description', () => {
    renderPanel({
      details: {
        ...device,
        local: true,
        isAbstract: false,
        description: undefined,
        supertype: undefined,
        members: [],
      },
    });
    expect(screen.getByText('This type has no members')).toBeInTheDocument();
    expect(screen.queryByText('Type of a reference NodeSet (read-only)')).toBeNull();
    expect(screen.getByText('ObjectType')).toBeInTheDocument();
    expect(screen.queryByText('Supertype')).toBeNull();
  });

  it('reports loading and failures', () => {
    renderPanel(null);
    expect(screen.getByText('Loading type…')).toBeInTheDocument();
    renderInJapanese(<TypeDetailsPanel result={{ error: 'だめ' }} onClose={vi.fn()} />);
    expect(screen.getByText('型を読み込めませんでした: だめ')).toBeInTheDocument();
  });
});
