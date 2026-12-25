import { fireEvent, screen, within } from '@testing-library/react';
import { renderInEnglish, renderInJapanese } from './i18n';
import { describe, it, expect, vi } from 'vitest';
import { CsvNodesDialog } from '../components/CsvNodesDialog';
import type { CsvRow } from '../types/nodeset';

const rows: CsvRow[] = [
  {
    line: 2,
    nodeClass: 'Object',
    nodeId: 'ns=1;i=100',
    browseName: '1:Line',
    parent: 'i=85',
    problems: [],
  },
  {
    line: 3,
    nodeClass: 'Variable',
    nodeId: 'ns=1;i=8',
    browseName: '1:Speed',
    parent: 'ns=1;i=100',
    modellingRule: 'Optional',
    problems: [],
  },
  {
    line: 4,
    nodeClass: 'Gadget',
    browseName: '1:X',
    problems: [
      { kind: 'unknownNodeClass', value: 'Gadget' },
      { kind: 'parentNotFound', nodeId: 'ns=1;i=999' },
    ],
  },
];

function renderDialog(current: CsvRow[] | null = rows, error?: string) {
  const onPick = vi.fn();
  const onAdd = vi.fn();
  const onClose = vi.fn();
  renderInEnglish(
    <CsvNodesDialog
      fileName="nodes.csv"
      rows={current}
      error={error}
      onPick={onPick}
      onAdd={onAdd}
      onClose={onClose}
    />,
  );
  return {
    dialog: screen.getByRole('dialog', { name: 'Add nodes from CSV' }),
    onPick,
    onAdd,
    onClose,
  };
}

describe('CsvNodesDialog', () => {
  it('lists the nodes each row makes and why some cannot be made', () => {
    const { dialog, onAdd } = renderDialog();
    expect(dialog).toHaveTextContent('nodes.csv');
    expect(dialog).toHaveTextContent('2 nodes will be added. 1 row has problems and is skipped.');
    const tableRows = within(dialog).getAllByRole('row');
    expect(tableRows).toHaveLength(4);
    expect(
      within(tableRows[1])
        .getAllByRole('cell')
        .map((cell) => cell.textContent),
    ).toEqual(['2', 'Object', '1:Line', 'ns=1;i=100', 'i=85', '', '']);
    // 型の子には ModellingRule を付ける
    expect(within(tableRows[0]).getAllByRole('columnheader')[5]).toHaveTextContent(
      'ModellingRule',
    );
    expect(within(tableRows[2]).getAllByRole('cell')[5]).toHaveTextContent('Optional');
    expect(within(tableRows[3]).getAllByRole('cell')[6]).toHaveTextContent(
      'Unknown NodeClass Gadget / Parent ns=1;i=999 was not found',
    );
    fireEvent.click(within(dialog).getByRole('button', { name: 'Add 2 nodes' }));
    expect(onAdd).toHaveBeenCalled();
  });

  it('cannot add when no row can be added', () => {
    const { dialog } = renderDialog([rows[2]]);
    expect(dialog).toHaveTextContent('No nodes will be added. 1 row has problems and is skipped.');
    expect(within(dialog).getByRole('button', { name: 'Add 0 nodes' })).toBeDisabled();
  });

  it('shows why the file could not be read and lets another file be chosen', () => {
    const { dialog, onPick, onClose } = renderDialog(null, 'The CSV file has no BrowseName column');
    expect(within(dialog).getByRole('alert')).toHaveTextContent('no BrowseName column');
    expect(within(dialog).queryByRole('table')).toBeNull();
    fireEvent.click(within(dialog).getByRole('button', { name: 'Choose another file…' }));
    expect(onPick).toHaveBeenCalled();
    fireEvent.keyDown(dialog, { key: 'Escape' });
    fireEvent.click(within(dialog).getByRole('button', { name: 'Cancel' }));
    expect(onClose).toHaveBeenCalledTimes(2);
  });

  it('describes every problem in Japanese', () => {
    const problems: CsvRow['problems'] = [
      { kind: 'unknownNodeClass', value: 'Gadget' },
      { kind: 'emptyBrowseName' },
      { kind: 'invalidBrowseName', value: 'x:y' },
      { kind: 'invalidNodeId', value: 'bad' },
      { kind: 'duplicateNodeId', nodeId: 'ns=1;i=7' },
      { kind: 'invalidParent', value: 'nope' },
      { kind: 'parentNotFound', nodeId: 'ns=1;i=9' },
      { kind: 'needsParent' },
      { kind: 'parentHasProblems', line: 8 },
      { kind: 'invalidTypeDefinition', value: 'ns=1;x=1' },
      { kind: 'ambiguousParent', value: 'Dup' },
      { kind: 'invalidModellingRule', value: 'Sometimes' },
      { kind: 'modellingRuleOnType' },
      { kind: 'invalidColumn', column: 'EURange', value: '9..1' },
      { kind: 'circularParent' },
    ];
    renderInJapanese(
      <CsvNodesDialog
        fileName="nodes.csv"
        rows={[
          { line: 2, nodeClass: 'Object', browseName: '1:A', problems },
          { ...rows[0], line: 3 },
        ]}
        onPick={vi.fn()}
        onAdd={vi.fn()}
        onClose={vi.fn()}
      />,
    );
    const dialog = screen.getByRole('dialog', { name: 'CSV からノードを追加' });
    expect(dialog).toHaveTextContent(
      '1 件のノードを追加します。1 行は問題があるため追加しません。',
    );
    expect(within(dialog).getAllByRole('row')[1]).toHaveTextContent(
      [
        'NodeClass Gadget はありません',
        'BrowseName がありません',
        'BrowseName x:y は正しくありません',
        'NodeId bad は正しくありません',
        'NodeId ns=1;i=7 はすでに使われています',
        '親 nope は NodeId でも、行の BrowseName でもありません',
        '親 ns=1;i=9 が見つかりません',
        'Method には親が必要です',
        '親の行（8 行目）に問題があります',
        'TypeDefinition ns=1;x=1 は NodeId ではありません',
        'BrowseName が Dup の行が複数あり、親を決められません',
        'ModellingRule Sometimes はありません',
        '型には ModellingRule を付けられません',
        'EURange の 9..1 は使えません',
        '親をたどると、この行に戻ります',
      ].join(' / '),
    );
    expect(within(dialog).getByRole('button', { name: '1 件追加' })).toBeEnabled();
  });

  it('describes every problem in English', () => {
    const problems: CsvRow['problems'] = [
      { kind: 'emptyBrowseName' },
      { kind: 'invalidBrowseName', value: 'x:y' },
      { kind: 'invalidNodeId', value: 'bad' },
      { kind: 'duplicateNodeId', nodeId: 'ns=1;i=7' },
      { kind: 'invalidParent', value: 'nope' },
      { kind: 'needsParent' },
      { kind: 'parentHasProblems', line: 8 },
      { kind: 'invalidTypeDefinition', value: 'ns=1;x=1' },
      { kind: 'ambiguousParent', value: 'Dup' },
      { kind: 'invalidModellingRule', value: 'Sometimes' },
      { kind: 'modellingRuleOnType' },
      { kind: 'invalidColumn', column: 'EURange', value: '9..1' },
      { kind: 'circularParent' },
    ];
    renderDialog([{ line: 2, nodeClass: 'Object', browseName: '1:A', problems }]);
    expect(screen.getAllByRole('row')[1]).toHaveTextContent(
      [
        'BrowseName is empty',
        'BrowseName x:y is not valid',
        'NodeId bad is not valid',
        'NodeId ns=1;i=7 is already used',
        'Parent nope is neither a NodeId nor the BrowseName of a row',
        'A Method needs a parent',
        'The parent row (line 8) has problems',
        'TypeDefinition ns=1;x=1 is not a NodeId',
        'More than one row has the BrowseName Dup, so the parent is unclear',
        'Unknown ModellingRule Sometimes',
        'Types cannot have a ModellingRule',
        'EURange 9..1 cannot be used',
        'Its parents lead back to this row',
      ].join(' / '),
    );
  });
});
