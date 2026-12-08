import { describe, expect, it } from 'vitest';
import {
  hiddenChildrenCounts,
  findAncestorPath,
  neighborsOf,
  reveal,
  toggleExpanded,
  visibleNodeIds,
} from '../network/hierarchy';
import { graph } from './networkFixtures';

describe('visibleNodeIds', () => {
  it('shows only the roots when nothing is expanded', () => {
    const g = graph(['A', 'B'], [['A', 'B', 'HasComponent']]);
    expect([...visibleNodeIds(g, ['A'], new Set())]).toEqual(['A']);
  });

  it('shows the hierarchical children of expanded nodes', () => {
    const g = graph(
      ['A', 'B', 'C'],
      [
        ['A', 'B', 'HasComponent'],
        ['B', 'C', 'HasProperty'],
      ],
    );
    expect(visibleNodeIds(g, ['A'], new Set(['A']))).toEqual(new Set(['A', 'B']));
    expect(visibleNodeIds(g, ['A'], new Set(['A', 'B']))).toEqual(new Set(['A', 'B', 'C']));
  });

  it('does not show the targets of non-hierarchical references', () => {
    const g = graph(['A', 'T'], [['A', 'T', 'HasTypeDefinition']]);
    expect(visibleNodeIds(g, ['A'], new Set(['A']))).toEqual(new Set(['A']));
  });

  it('stops on cycles', () => {
    const g = graph(
      ['A', 'B', 'C'],
      [
        ['A', 'B', 'HasComponent'],
        ['B', 'C', 'HasComponent'],
        ['C', 'A', 'HasComponent'],
      ],
    );
    expect(visibleNodeIds(g, ['A'], new Set(['A', 'B', 'C']))).toEqual(new Set(['A', 'B', 'C']));
  });

  it('shows a child reached from an expanded parent even if another parent is collapsed', () => {
    const g = graph(
      ['P1', 'P2', 'C', 'D'],
      [
        ['P1', 'C', 'HasComponent'],
        ['P2', 'C', 'Organizes'],
        ['C', 'D', 'HasComponent'],
      ],
    );
    expect(visibleNodeIds(g, ['P1', 'P2'], new Set(['P2']))).toEqual(new Set(['P1', 'P2', 'C']));
    // すでに見えている子も、展開されていればその先をたどる
    expect(visibleNodeIds(g, ['P1', 'P2', 'C'], new Set(['P2', 'C']))).toEqual(
      new Set(['P1', 'P2', 'C', 'D']),
    );
  });
});

describe('hiddenChildrenCounts', () => {
  it('counts the hidden hierarchical children of each node', () => {
    const g = graph(
      ['A', 'B', 'C', 'T'],
      [
        ['A', 'B', 'HasComponent'],
        ['A', 'C', 'HasProperty'],
        ['A', 'T', 'HasTypeDefinition'],
      ],
    );
    expect(hiddenChildrenCounts(g, new Set(['A'])).get('A')).toBe(2);
    expect(hiddenChildrenCounts(g, new Set(['A', 'B', 'C'])).get('A')).toBeUndefined();
  });
});

describe('findAncestorPath', () => {
  const g = graph(
    ['R', 'A', 'B', 'C', 'X'],
    [
      ['R', 'A', 'Organizes'],
      ['A', 'B', 'HasComponent'],
      ['B', 'C', 'HasProperty'],
      ['X', 'C', 'HasTypeDefinition'],
    ],
  );

  it('returns the ancestors from the root down to the parent', () => {
    expect(findAncestorPath(g, new Set(['R']), 'C')).toEqual(['R', 'A', 'B']);
  });

  it('is empty for a root', () => {
    expect(findAncestorPath(g, new Set(['R']), 'R')).toEqual([]);
  });

  it('is null when no root reaches the node', () => {
    expect(findAncestorPath(g, new Set(['R']), 'X')).toBeNull();
  });

  it('stops on cycles', () => {
    const cyclic = graph(
      ['R', 'A', 'B'],
      [
        ['R', 'A', 'HasComponent'],
        ['A', 'B', 'HasComponent'],
        ['B', 'A', 'HasComponent'],
      ],
    );
    expect(findAncestorPath(cyclic, new Set(['R']), 'B')).toEqual(['R', 'A']);
  });
});

describe('toggleExpanded', () => {
  const g = graph(
    ['R', 'A', 'B'],
    [
      ['R', 'A', 'HasComponent'],
      ['A', 'B', 'HasComponent'],
    ],
  );

  it('expands a collapsed node', () => {
    expect(toggleExpanded(g, ['R'], new Set(), 'R')).toEqual(new Set(['R']));
  });

  it('collapses a node and forgets the expansion of the nodes it hides', () => {
    expect(toggleExpanded(g, ['R'], new Set(['R', 'A']), 'R')).toEqual(new Set());
  });
});

describe('reveal', () => {
  const g = graph(
    ['R', 'A', 'B', 'X'],
    [
      ['R', 'A', 'HasComponent'],
      ['A', 'B', 'HasComponent'],
    ],
  );

  it('expands the ancestors of the node', () => {
    expect(reveal(g, ['R'], [], new Set(), 'B')).toEqual({
      expanded: new Set(['R', 'A']),
      extraRoots: [],
    });
  });

  it('shows a node no root reaches as an extra root, once', () => {
    const first = reveal(g, ['R'], [], new Set(), 'X');
    expect(first).toEqual({ expanded: new Set(), extraRoots: ['X'] });
    expect(reveal(g, ['R'], first.extraRoots, first.expanded, 'X').extraRoots).toEqual(['X']);
  });
});

describe('neighborsOf', () => {
  it('lists the node and the visible nodes it is connected to', () => {
    const g = graph(
      ['A', 'B', 'C', 'D'],
      [
        ['A', 'B', 'HasComponent'],
        ['C', 'A', 'HasTypeDefinition'],
        ['A', 'D', 'HasComponent'],
      ],
    );
    expect(neighborsOf(g, new Set(['A', 'B', 'C']), 'A')).toEqual(new Set(['A', 'B', 'C']));
  });
});
