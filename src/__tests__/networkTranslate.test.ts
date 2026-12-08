import { describe, expect, it } from 'vitest';
import { nodeClassJa, nodeLabel, referenceTypeJa, translationOf } from '../network/translate';
import { OBJECTS, pumpGraph, PUMP } from './networkFixtures';

const byId = (id: string) => pumpGraph.nodes.find((node) => node.id === id)!;

describe('network translations', () => {
  it('finds the Japanese name and description of a standard node', () => {
    expect(translationOf(byId(OBJECTS))).toEqual({
      ja: 'オブジェクト',
      description: 'サーバーのアドレス空間でオブジェクトを探す際の起点となるフォルダ。',
    });
    expect(translationOf(byId(PUMP))).toBeUndefined();
  });

  it('does not translate a node of another namespace with a standard name', () => {
    expect(translationOf({ ...byId(PUMP), browseName: 'Objects' })).toBeUndefined();
  });

  it('adds the Japanese name to the label in Japanese only', () => {
    expect(nodeLabel(byId(OBJECTS), 'ja')).toBe('Objects\n(オブジェクト)');
    expect(nodeLabel(byId(OBJECTS), 'en')).toBe('Objects');
    expect(nodeLabel(byId(PUMP), 'ja')).toBe('Pump');
  });

  it('translates reference types and NodeClasses', () => {
    expect(referenceTypeJa('HasComponent')).toBe('構成要素を持つ');
    expect(referenceTypeJa('MadeUp')).toBeUndefined();
    expect(nodeClassJa('Variable')).toBe('変数');
  });
});
