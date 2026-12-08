import { afterEach, describe, expect, it, vi } from 'vitest';
import type { XYPosition } from '@xyflow/react';
import { flowElements, NODE_HEIGHT, NODE_WIDTH } from '../network/elements';
import { exportScale, networkImage, renderPng, svgDocument } from '../network/exportImage';
import { graph, OBJECTS, PUMP, pumpGraph, ROOT, SPEED } from './networkFixtures';

const elements = (positions: [string, XYPosition][], g = pumpGraph) =>
  flowElements(g, new Set(positions.map(([id]) => id)), new Map(positions), { language: 'ja' });

describe('networkImage', () => {
  const { nodes, edges } = elements([
    [ROOT, { x: 100, y: 50 }],
    [OBJECTS, { x: 100, y: 250 }],
    [PUMP, { x: -200, y: 250 }],
    [SPEED, { x: -200, y: 450 }],
  ]);
  const image = networkImage(nodes, edges);

  it('is as large as the nodes plus a margin, with the nodes moved into it', () => {
    expect(image.width).toBe(300 + NODE_WIDTH + 80);
    expect(image.height).toBe(400 + NODE_HEIGHT + 80);
    // 左上のノード（Pump の x、Root の y）が余白の内側に来る
    expect(image.content).toContain('<g transform="translate(240 -10)">');
    expect(image.content).toContain(`<rect width="${image.width}" height="${image.height}" fill="#ffffff"/>`);
  });

  it('draws each node in the shape and colour of its NodeClass with its name', () => {
    expect(image.content.match(/<ellipse /g)).toHaveLength(3);
    expect(image.content).toContain(
      `<ellipse cx="${100 + NODE_WIDTH / 2}" cy="${50 + NODE_HEIGHT / 2}" rx="${NODE_WIDTH / 2}" ry="${NODE_HEIGHT / 2}" fill="#3b82f6" fill-opacity="0.6"/>`,
    );
    // 編集中の NodeSet のノードは濃く描く
    expect(image.content).toContain('rx="10" fill="#10b981" fill-opacity="1"/>');
    expect(image.content).toContain('>Root</text>');
    expect(image.content).toContain('>(ルート)</text>');
    expect(image.content).toContain('>Speed</text>');
  });

  it('draws the references as lines with an arrow head and their name', () => {
    expect(image.content.match(/<line /g)).toHaveLength(3);
    expect(image.content.match(/<polygon class="arrow" /g)).toHaveLength(3);
    expect(image.content).toContain('stroke="#2563eb" stroke-width="2"');
    expect(image.content).toContain('>Organizes</text>');
    expect(image.content).toContain('>HasComponent</text>');
  });

  it('shows how many children are hidden', () => {
    const collapsed = elements([[ROOT, { x: 0, y: 0 }]]);
    expect(networkImage(collapsed.nodes, collapsed.edges).content).toContain('>＋2</text>');
    // Root の子の Types だけが隠れている
    expect(image.content.match(/＋/g)).toHaveLength(1);
  });

  it('draws the other shapes, dashed lines, and escapes and shortens names', () => {
    const g = graph(['A', 'B', 'C', 'D', 'E'], [['A', 'B', 'HasProperty']]);
    g.nodes[0] = { ...g.nodes[0], nodeClass: 'Method', displayName: 'a<b>&"c"' };
    g.nodes[1] = { ...g.nodes[1], nodeClass: 'ObjectType', displayName: 'N'.repeat(40) };
    g.nodes[2].nodeClass = 'DataType';
    g.nodes[3].nodeClass = 'ReferenceType';
    g.nodes[4].nodeClass = 'VariableType';
    const many = elements(
      g.nodes.map((node, i) => [node.id, { x: i * 200, y: 0 }]),
      g,
    );
    const { content } = networkImage(many.nodes, many.edges);
    expect(content.match(/<polygon class="shape" /g)).toHaveLength(5);
    expect(content).toContain('>a&lt;b&gt;&amp;&quot;c&quot;</text>');
    expect(content).toContain(`>${'N'.repeat(21)}…</text>`);
    expect(content).toContain('stroke-dasharray="6 4"');
  });

  it('is an empty picture when nothing is shown', () => {
    expect(networkImage([], [])).toMatchObject({ width: 80, height: 80 });
  });
});

describe('svgDocument', () => {
  it('wraps the picture in an SVG of the scaled size', () => {
    const svg = svgDocument({ width: 100, height: 50, content: '<g/>' }, 2);
    expect(svg).toBe(
      '<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100" viewBox="0 0 100 50"><g/></svg>',
    );
  });
});

describe('exportScale', () => {
  it('doubles small pictures and shrinks ones too large for a canvas', () => {
    expect(exportScale(1000, 800)).toBe(2);
    expect(exportScale(16384, 100)).toBe(0.5);
    expect(exportScale(100, 16384)).toBe(0.5);
    const scale = exportScale(8000, 8000);
    expect(8000 * 8000 * scale * scale).toBeCloseTo(32_000_000);
  });
});

describe('renderPng', () => {
  afterEach(() => vi.unstubAllGlobals());

  /** jsdom は画像を読み込まず canvas も描けないので、どちらも置き換える */
  function stubDrawing({ loads = true, blob = true } = {}) {
    const sources: string[] = [];
    class FakeImage {
      onload: (() => void) | null = null;
      onerror: (() => void) | null = null;
      set src(value: string) {
        sources.push(value);
        queueMicrotask(() => (loads ? this.onload : this.onerror)?.());
      }
    }
    vi.stubGlobal('Image', FakeImage);
    const drawImage = vi.fn();
    const canvas = {
      width: 0,
      height: 0,
      getContext: () => ({ drawImage }),
      toBlob: (done: (blob: unknown) => void) =>
        done(blob ? { arrayBuffer: async () => new Uint8Array([1, 2, 3]).buffer } : null),
    };
    vi.spyOn(document, 'createElement').mockReturnValueOnce(canvas as unknown as HTMLElement);
    return { sources, drawImage, canvas };
  }

  it('draws the SVG on a canvas at twice the size and returns the PNG bytes', async () => {
    const { sources, drawImage, canvas } = stubDrawing();
    const png = await renderPng({ width: 100, height: 50, content: '<g id="図"/>' });
    expect([...png]).toEqual([1, 2, 3]);
    expect(canvas).toMatchObject({ width: 200, height: 100 });
    expect(drawImage).toHaveBeenCalledWith(expect.anything(), 0, 0, 200, 100);
    expect(sources[0]).toMatch(/^data:image\/svg\+xml;charset=utf-8,/);
    expect(decodeURIComponent(sources[0])).toContain('<g id="図"/>');
  });

  it('fails when the picture cannot be drawn', async () => {
    stubDrawing({ loads: false });
    await expect(renderPng({ width: 1, height: 1, content: '' })).rejects.toThrow(/image/i);
    vi.restoreAllMocks();
    stubDrawing({ blob: false });
    await expect(renderPng({ width: 1, height: 1, content: '' })).rejects.toThrow(/image/i);
  });
});
