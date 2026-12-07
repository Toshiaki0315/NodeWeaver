import { screen, fireEvent, within } from '@testing-library/react';
import { renderInEnglish, renderInJapanese } from './i18n';
import { describe, it, expect, vi } from 'vitest';
import { NodeTree } from '../components/NodeTree';
import { sampleOverview } from './fixtures';
import type { UANode } from '../types/nodeset';

function renderTree(selectedIndex: number | null = null, onSelect = vi.fn()) {
  renderInEnglish(
    <NodeTree
      nodes={sampleOverview.nodes}
      tree={sampleOverview.tree}
      selectedIndex={selectedIndex}
      onSelect={onSelect}
    />,
  );
  return onSelect;
}

describe('NodeTree', () => {
  it('shows root nodes expanded and deeper levels collapsed', () => {
    renderTree();
    const tree = screen.getByRole('tree', { name: 'Nodes' });
    expect(within(tree).getByRole('treeitem', { name: 'SampleDevice' })).toHaveAttribute(
      'aria-expanded',
      'true',
    );
    expect(screen.getByRole('treeitem', { name: 'Temperature' })).toHaveAttribute(
      'aria-expanded',
      'false',
    );
    expect(screen.getByRole('treeitem', { name: 'Reset' })).toBeInTheDocument();
    expect(screen.queryByRole('treeitem', { name: 'Unit' })).not.toBeInTheDocument();
  });

  it('marks tree levels and node classes', () => {
    renderTree();
    expect(screen.getByRole('treeitem', { name: 'SampleDevice' })).toHaveAttribute(
      'aria-level',
      '1',
    );
    const temperature = screen.getByRole('treeitem', { name: 'Temperature' });
    expect(temperature).toHaveAttribute('aria-level', '2');
    expect(within(temperature).getByText('Variable')).toBeInTheDocument();
  });

  it('expands and collapses a node with the toggle button', () => {
    renderTree();
    fireEvent.click(screen.getByRole('button', { name: 'Expand Temperature' }));
    expect(screen.getByRole('treeitem', { name: 'Unit' })).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: 'Collapse Temperature' }));
    expect(screen.queryByRole('treeitem', { name: 'Unit' })).not.toBeInTheDocument();
  });

  it('leaf nodes have no toggle and no aria-expanded', () => {
    renderTree();
    const reset = screen.getByRole('treeitem', { name: 'Reset' });
    expect(reset).not.toHaveAttribute('aria-expanded');
    expect(screen.queryByRole('button', { name: /Expand Reset|Collapse Reset/ })).toBeNull();
  });

  it('calls onSelect with the node index when a label is clicked', () => {
    const onSelect = renderTree();
    fireEvent.click(screen.getByRole('button', { name: 'Select Temperature' }));
    expect(onSelect).toHaveBeenCalledWith(1);
  });

  describe('multiple selection', () => {
    function renderMulti(selectedIndex: number | null, selectedIndexes: number[]) {
      const onSelect = vi.fn();
      const onSelectMany = vi.fn();
      renderInEnglish(
        <NodeTree
          nodes={sampleOverview.nodes}
          tree={sampleOverview.tree}
          selectedIndex={selectedIndex}
          selectedIndexes={selectedIndexes}
          onSelect={onSelect}
          onSelectMany={onSelectMany}
        />,
      );
      return { onSelect, onSelectMany };
    }

    const label = (name: string) => screen.getByRole('button', { name: `Select ${name}` });

    it('adds and removes nodes with Command or Ctrl click', () => {
      const { onSelect, onSelectMany } = renderMulti(1, [0, 1]);
      fireEvent.click(label('Reset'), { metaKey: true });
      expect(onSelectMany).toHaveBeenLastCalledWith([0, 1, 3]);
      fireEvent.click(label('Temperature'), { ctrlKey: true });
      expect(onSelectMany).toHaveBeenLastCalledWith([0]);
      expect(onSelect).not.toHaveBeenCalled();
      // 修飾キーなしのクリックは 1 つだけ選ぶ
      fireEvent.click(label('Reset'));
      expect(onSelect).toHaveBeenCalledWith(3);
    });

    it('selects a range of the shown rows with Shift click', () => {
      const { onSelectMany } = renderMulti(0, [0]);
      // Unit は Temperature が閉じているので範囲に入らない
      fireEvent.click(label('Reset'), { shiftKey: true });
      expect(onSelectMany).toHaveBeenLastCalledWith([0, 1, 3]);
      fireEvent.click(screen.getByRole('button', { name: 'Expand Temperature' }));
      fireEvent.click(label('Reset'), { shiftKey: true });
      expect(onSelectMany).toHaveBeenLastCalledWith([0, 1, 2, 3]);
    });

    it('selects a range upwards, ending at the clicked node', () => {
      const { onSelectMany } = renderMulti(3, [3]);
      fireEvent.click(label('SampleDevice'), { shiftKey: true });
      expect(onSelectMany).toHaveBeenLastCalledWith([3, 1, 0]);
    });

    it('starts a range at the clicked node when nothing is selected', () => {
      const { onSelectMany } = renderMulti(null, []);
      fireEvent.click(label('Temperature'), { shiftKey: true });
      expect(onSelectMany).toHaveBeenLastCalledWith([1]);
    });

    it('marks every selected node', () => {
      renderMulti(3, [0, 3]);
      expect(screen.getByRole('tree')).toHaveAttribute('aria-multiselectable', 'true');
      expect(screen.getByRole('treeitem', { name: 'SampleDevice' })).toHaveAttribute(
        'aria-selected',
        'true',
      );
      expect(screen.getByRole('treeitem', { name: 'Reset' })).toHaveAttribute(
        'aria-selected',
        'true',
      );
      expect(screen.getByRole('treeitem', { name: 'Temperature' })).toHaveAttribute(
        'aria-selected',
        'false',
      );
    });

    it('selects one node with modifier keys when multiple selection is not offered', () => {
      const onSelect = renderTree(0);
      fireEvent.click(label('Reset'), { metaKey: true });
      fireEvent.click(label('Temperature'), { shiftKey: true });
      expect(onSelect.mock.calls).toEqual([[3], [1]]);
      expect(screen.getByRole('tree')).not.toHaveAttribute('aria-multiselectable');
    });
  });

  it('highlights the selected node', () => {
    renderTree(1);
    expect(screen.getByRole('treeitem', { name: 'Temperature' })).toHaveAttribute(
      'aria-selected',
      'true',
    );
    expect(screen.getByRole('treeitem', { name: 'SampleDevice' })).toHaveAttribute(
      'aria-selected',
      'false',
    );
  });

  it('falls back to the BrowseName when the DisplayName is empty', () => {
    const nodes: UANode[] = [
      { ...sampleOverview.nodes[3], displayName: { text: '' }, browseName: '1:Unnamed' },
    ];
    renderInEnglish(
      <NodeTree
        nodes={nodes}
        tree={[{ index: 0, children: [] }]}
        selectedIndex={null}
        onSelect={vi.fn()}
      />,
    );
    expect(screen.getByRole('treeitem', { name: '1:Unnamed' })).toBeInTheDocument();
  });

  it('shows a placeholder for an empty tree', () => {
    renderInEnglish(<NodeTree nodes={[]} tree={[]} selectedIndex={null} onSelect={vi.fn()} />);
    expect(screen.getByText('No nodes')).toBeInTheDocument();
    expect(screen.queryByRole('tree')).toBeNull();
  });

  it('expands the ancestors of the selected node', () => {
    const props = { nodes: sampleOverview.nodes, tree: sampleOverview.tree, onSelect: vi.fn() };
    const { rerender } = renderInEnglish(<NodeTree {...props} selectedIndex={null} />);
    expect(screen.queryByRole('treeitem', { name: 'Unit' })).toBeNull();

    rerender(<NodeTree {...props} selectedIndex={2} />);
    expect(screen.getByRole('treeitem', { name: 'Unit' })).toHaveAttribute('aria-selected', 'true');
    expect(screen.getByRole('treeitem', { name: 'Temperature' })).toHaveAttribute(
      'aria-expanded',
      'true',
    );
  });

  it('scrolls the selected node into view once it is shown', () => {
    const scrolled: Element[] = [];
    const spy = vi.spyOn(Element.prototype, 'scrollIntoView').mockImplementation(function (
      this: Element,
      options,
    ) {
      expect(options).toEqual({ block: 'nearest' });
      scrolled.push(this);
    });
    const props = { nodes: sampleOverview.nodes, tree: sampleOverview.tree, onSelect: vi.fn() };
    const { rerender } = renderInEnglish(<NodeTree {...props} selectedIndex={null} />);
    expect(spy).not.toHaveBeenCalled();

    rerender(<NodeTree {...props} selectedIndex={2} />);
    expect(scrolled).toEqual([
      within(screen.getByRole('treeitem', { name: 'Unit' })).getByRole('button', {
        name: 'Select Unit',
      }).parentElement,
    ]);

    // 別のノードを開閉しても、選択が変わらなければスクロールし直さない
    fireEvent.click(screen.getByRole('button', { name: 'Collapse Temperature' }));
    fireEvent.click(screen.getByRole('button', { name: 'Expand Temperature' }));
    expect(scrolled).toHaveLength(1);
    spy.mockRestore();
  });

  it('shows its labels in Japanese', () => {
    renderInJapanese(
      <NodeTree
        nodes={sampleOverview.nodes}
        tree={sampleOverview.tree}
        selectedIndex={null}
        onSelect={vi.fn()}
      />,
    );
    expect(screen.getByRole('tree', { name: 'ノード' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'SampleDevice を折りたたむ' })).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'SampleDevice を折りたたむ' }));
    expect(screen.getByRole('button', { name: 'SampleDevice を展開' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'SampleDevice を選択' })).toBeInTheDocument();
  });

  it('says there are no nodes in Japanese', () => {
    renderInJapanese(<NodeTree nodes={[]} tree={[]} selectedIndex={null} onSelect={vi.fn()} />);
    expect(screen.getByText('ノードがありません')).toBeInTheDocument();
  });

  describe('search', () => {
    function search(text: string) {
      fireEvent.change(screen.getByRole('searchbox', { name: 'Search nodes' }), {
        target: { value: text },
      });
    }

    it('shows only matching nodes and their ancestors, expanded', () => {
      renderTree();
      search('unit');
      const items = screen.getAllByRole('treeitem').map((item) => item.getAttribute('aria-label'));
      expect(items).toEqual(['SampleDevice', 'Temperature', 'Unit']);
      expect(screen.getByRole('treeitem', { name: 'Temperature' })).toHaveAttribute(
        'aria-expanded',
        'true',
      );
      expect(screen.getByRole('status')).toHaveTextContent('1 match');
      expect(screen.getByText('Unit', { selector: 'mark' })).toBeInTheDocument();
    });

    it('does not autocorrect or capitalize what is typed', () => {
      renderTree();
      const box = screen.getByRole('searchbox', { name: 'Search nodes' });
      expect(box).toHaveAttribute('autocorrect', 'off');
      expect(box).toHaveAttribute('autocapitalize', 'off');
      expect(box).toHaveAttribute('autocomplete', 'off');
      expect(box).toHaveAttribute('spellcheck', 'false');
    });

    it('marks the matching part of each label', () => {
      renderTree();
      search('dev');
      const label = screen.getByRole('button', { name: 'Select SampleDevice' });
      expect(within(label).getByText('Dev', { selector: 'mark' })).toBeInTheDocument();
      expect(label).toHaveTextContent('SampleDevice');
    });

    it('counts several matches and says when there are none', () => {
      renderTree();
      search('i=100');
      expect(screen.getByRole('status')).toHaveTextContent('3 matches');
      search('pump');
      expect(screen.queryByRole('tree')).toBeNull();
      expect(screen.getByRole('status')).toHaveTextContent('No matching nodes');
    });

    it('selects the first match with Enter', () => {
      const onSelect = renderTree();
      search('e');
      fireEvent.keyDown(screen.getByRole('searchbox'), { key: 'Enter' });
      expect(onSelect).toHaveBeenCalledWith(0);
      search('pump');
      fireEvent.keyDown(screen.getByRole('searchbox'), { key: 'Enter' });
      expect(onSelect).toHaveBeenCalledTimes(1);
    });

    it('clears the search with Escape and goes back to the normal tree', () => {
      renderTree(3);
      search('unit');
      const box = screen.getByRole('searchbox');
      fireEvent.keyDown(box, { key: 'Escape' });
      expect(box).toHaveValue('');
      expect(screen.queryByRole('status')).toBeNull();
      expect(screen.getByRole('treeitem', { name: 'Reset' })).toBeInTheDocument();
      expect(screen.getByRole('treeitem', { name: 'SampleDevice' })).toHaveAttribute(
        'aria-expanded',
        'true',
      );
      fireEvent.keyDown(box, { key: 'a' });
      expect(box).toHaveValue('');
    });

    it('lets matching nodes be selected', () => {
      const onSelect = renderTree();
      search('unit');
      fireEvent.click(screen.getByRole('button', { name: 'Select Unit' }));
      expect(onSelect).toHaveBeenCalledWith(2);
    });

    it('shows the search in Japanese', () => {
      renderInJapanese(
        <NodeTree
          nodes={sampleOverview.nodes}
          tree={sampleOverview.tree}
          selectedIndex={null}
          onSelect={vi.fn()}
        />,
      );
      const box = screen.getByRole('searchbox', { name: 'ノードを検索' });
      expect(box).toHaveAttribute('placeholder', '名前または NodeId');
      fireEvent.change(box, { target: { value: 'i=100' } });
      expect(screen.getByRole('status')).toHaveTextContent('3 件');
      fireEvent.change(box, { target: { value: 'pump' } });
      expect(screen.getByRole('status')).toHaveTextContent('一致するノードはありません');
    });
  });
});
