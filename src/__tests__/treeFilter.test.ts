import { describe, it, expect } from 'vitest';
import { filterTree, matchRange } from '../components/treeFilter';
import { sampleOverview } from './fixtures';

const { nodes, tree } = sampleOverview;

describe('filterTree', () => {
  it('keeps the whole tree and no matches for an empty query', () => {
    expect(filterTree(nodes, tree, '   ')).toEqual({ tree, matches: [] });
  });

  it('keeps matching nodes with their ancestors, in tree order', () => {
    // Unit (index 2) は SampleDevice > Temperature の下にある
    expect(filterTree(nodes, tree, 'unit')).toEqual({
      tree: [{ index: 0, children: [{ index: 1, children: [{ index: 2, children: [] }] }] }],
      matches: [2],
    });
  });

  it('matches DisplayName, BrowseName and NodeId, ignoring case and surrounding spaces', () => {
    expect(filterTree(nodes, tree, ' TEMPERATURE ').matches).toEqual([1]);
    expect(filterTree(nodes, tree, '1:Res').matches).toEqual([3]);
    expect(filterTree(nodes, tree, 'i=100').matches).toEqual([0, 1, 2]);
    expect(filterTree(nodes, tree, 'ns=1;i=2000').tree).toEqual([{ index: 3, children: [] }]);
  });

  it('keeps an ancestor that matches together with its matching descendants only', () => {
    // SampleDevice と Temperature が一致し、Unit は一致しない
    expect(filterTree(nodes, tree, 'e')).toEqual({
      tree: [
        { index: 0, children: [{ index: 1, children: [] }] },
        { index: 3, children: [] },
      ],
      matches: [0, 1, 3],
    });
  });

  it('is empty when nothing matches', () => {
    expect(filterTree(nodes, tree, 'pump')).toEqual({ tree: [], matches: [] });
  });
});

describe('matchRange', () => {
  it('finds where the query appears in a label, ignoring case', () => {
    expect(matchRange('SampleDevice', 'dev')).toEqual([6, 9]);
    expect(matchRange('SampleDevice', ' ')).toBeNull();
    expect(matchRange('SampleDevice', 'pump')).toBeNull();
  });
});
