import type { Edge, XYPosition } from '@xyflow/react';
import {
  clipToBox,
  NODE_CLASS_STYLES,
  NODE_HEIGHT,
  NODE_WIDTH,
  type NetworkFlowNode,
  type NodeShape,
} from './elements';

/** 図の絵（SVG の中身）と、その大きさ */
export interface NetworkImage {
  width: number;
  height: number;
  content: string;
}

const MARGIN = 40;
const LINE_HEIGHT = 14;
const MAX_LABEL = 22;
const ARROW_LENGTH = 10;
const ARROW_HALF_WIDTH = 4.5;
const FONT = "-apple-system, 'Helvetica Neue', 'Hiragino Sans', sans-serif";
/** 大きすぎる canvas は描けないので、辺の長さと面積を抑える */
const MAX_SIDE = 8192;
const MAX_AREA = 32_000_000;

/** 多角形の頂点（幅と高さに対する割合）。画面の CSS（clip-path）と同じ形 */
const POLYGONS: Partial<Record<NodeShape, [number, number][]>> = {
  diamond: [
    [0.5, 0],
    [1, 0.5],
    [0.5, 1],
    [0, 0.5],
  ],
  hexagon: [
    [0.09, 0],
    [0.91, 0],
    [1, 0.5],
    [0.91, 1],
    [0.09, 1],
    [0, 0.5],
  ],
  octagon: [
    [0.08, 0],
    [0.92, 0],
    [1, 0.28],
    [1, 0.72],
    [0.92, 1],
    [0.08, 1],
    [0, 0.72],
    [0, 0.28],
  ],
  tag: [
    [0, 0],
    [0.88, 0],
    [1, 0.5],
    [0.88, 1],
    [0, 1],
  ],
};

const escapeXml = (text: string) =>
  text
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');

const shorten = (text: string) =>
  text.length > MAX_LABEL ? `${text.slice(0, MAX_LABEL - 1)}…` : text;

/** 小数点以下 2 桁までの数 */
const n = (value: number) => String(Math.round(value * 100) / 100);

const points = (list: XYPosition[]) => list.map(({ x, y }) => `${n(x)},${n(y)}`).join(' ');

function nodeMarkup({ position: { x, y }, data }: NetworkFlowNode): string {
  const { shape, color } = NODE_CLASS_STYLES[data.nodeClass];
  // 参照用 NodeSet のノードは色を抑える
  const fill = `fill="${color}" fill-opacity="${data.own ? 1 : 0.6}"`;
  const polygon = POLYGONS[shape];
  const outline = polygon
    ? `<polygon class="shape" points="${points(
        polygon.map(([px, py]) => ({ x: x + px * NODE_WIDTH, y: y + py * NODE_HEIGHT })),
      )}" ${fill}/>`
    : shape === 'ellipse'
      ? `<ellipse cx="${n(x + NODE_WIDTH / 2)}" cy="${n(y + NODE_HEIGHT / 2)}" rx="${NODE_WIDTH / 2}" ry="${NODE_HEIGHT / 2}" ${fill}/>`
      : `<rect x="${n(x)}" y="${n(y)}" width="${NODE_WIDTH}" height="${NODE_HEIGHT}" rx="10" ${fill}/>`;

  const lines = data.label.split('\n');
  const firstLine = y + NODE_HEIGHT / 2 - ((lines.length - 1) * LINE_HEIGHT) / 2;
  const label = lines
    .map(
      (line, index) =>
        `<text x="${n(x + NODE_WIDTH / 2)}" y="${n(firstLine + index * LINE_HEIGHT)}" class="name">${escapeXml(shorten(line))}</text>`,
    )
    .join('');

  const badge =
    data.hidden > 0
      ? `<rect x="${n(x + NODE_WIDTH - 28)}" y="${n(y - 8)}" width="34" height="16" rx="8" fill="#ffffff" stroke="#475569"/>` +
        `<text x="${n(x + NODE_WIDTH - 11)}" y="${n(y)}" class="badge">＋${data.hidden}</text>`
      : '';
  return outline + label + badge;
}

function edgeMarkup(edge: Edge, centers: ReadonlyMap<string, XYPosition>): string {
  const source = centers.get(edge.source)!;
  const target = centers.get(edge.target)!;
  const from = clipToBox(target, source);
  const to = clipToBox(source, target);
  const length = Math.hypot(to.x - from.x, to.y - from.y) || 1;
  const direction = { x: (to.x - from.x) / length, y: (to.y - from.y) / length };
  // 矢印の底辺の中央。線はここで止める
  const base = { x: to.x - direction.x * ARROW_LENGTH, y: to.y - direction.y * ARROW_LENGTH };
  const side = { x: -direction.y * ARROW_HALF_WIDTH, y: direction.x * ARROW_HALF_WIDTH };

  const color = String(edge.style?.stroke);
  const dash = edge.style?.strokeDasharray;
  const line =
    `<line x1="${n(from.x)}" y1="${n(from.y)}" x2="${n(base.x)}" y2="${n(base.y)}" ` +
    `stroke="${color}" stroke-width="${edge.style?.strokeWidth}"` +
    `${dash ? ` stroke-dasharray="${dash}"` : ''}/>`;
  const arrow = `<polygon class="arrow" points="${points([
    to,
    { x: base.x + side.x, y: base.y + side.y },
    { x: base.x - side.x, y: base.y - side.y },
  ])}" fill="${color}"/>`;
  const label =
    typeof edge.label === 'string'
      ? `<text x="${n((from.x + to.x) / 2)}" y="${n((from.y + to.y) / 2)}" class="reference">${escapeXml(edge.label)}</text>`
      : '';
  return line + arrow + label;
}

/** 見えているノードと参照を、1 枚の絵にする（画面に入っていない部分も含む） */
export function networkImage(nodes: readonly NetworkFlowNode[], edges: readonly Edge[]): NetworkImage {
  const xs = nodes.map((node) => node.position.x);
  const ys = nodes.map((node) => node.position.y);
  const left = Math.min(...xs);
  const top = Math.min(...ys);
  const width = nodes.length === 0 ? 0 : Math.max(...xs) + NODE_WIDTH - left;
  const height = nodes.length === 0 ? 0 : Math.max(...ys) + NODE_HEIGHT - top;
  const image = { width: width + MARGIN * 2, height: height + MARGIN * 2 };
  const centers = new Map(
    nodes.map((node) => [
      node.id,
      { x: node.position.x + NODE_WIDTH / 2, y: node.position.y + NODE_HEIGHT / 2 },
    ]),
  );
  const style =
    `<style>text{font-family:${FONT};text-anchor:middle;dominant-baseline:central}` +
    '.name{font-size:11px;font-weight:600;fill:#ffffff}' +
    '.badge{font-size:10px;fill:#334155}' +
    '.reference{font-size:10px;fill:#57606a;paint-order:stroke;stroke:#ffffff;stroke-width:3px}</style>';
  const content =
    style +
    `<rect width="${image.width}" height="${image.height}" fill="#ffffff"/>` +
    (nodes.length === 0
      ? ''
      : `<g transform="translate(${n(MARGIN - left)} ${n(MARGIN - top)})">` +
        edges.map((edge) => edgeMarkup(edge, centers)).join('') +
        nodes.map(nodeMarkup).join('') +
        '</g>');
  return { ...image, content };
}

/** 絵を、scale 倍の大きさの SVG 文書にする */
export function svgDocument({ width, height, content }: NetworkImage, scale: number): string {
  return (
    `<svg xmlns="http://www.w3.org/2000/svg" width="${n(width * scale)}" height="${n(height * scale)}" ` +
    `viewBox="0 0 ${width} ${height}">${content}</svg>`
  );
}

/** PNG にするときの倍率。ふつうは 2 倍で、大きすぎる図は canvas に収まるように縮める */
export function exportScale(width: number, height: number): number {
  return Math.min(2, MAX_SIDE / width, MAX_SIDE / height, Math.sqrt(MAX_AREA / (width * height)));
}

const FAILED = 'The image could not be drawn';

/** 絵を PNG にする（ブラウザの画像読み込みと canvas を使う） */
export async function renderPng(image: NetworkImage): Promise<Uint8Array> {
  const scale = exportScale(image.width, image.height);
  const picture = new Image();
  await new Promise<void>((resolve, reject) => {
    picture.onload = () => resolve();
    picture.onerror = () => reject(new Error(FAILED));
    picture.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svgDocument(image, scale))}`;
  });
  const canvas = document.createElement('canvas');
  canvas.width = Math.round(image.width * scale);
  canvas.height = Math.round(image.height * scale);
  canvas.getContext('2d')?.drawImage(picture, 0, 0, canvas.width, canvas.height);
  const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, 'image/png'));
  if (!blob) {
    throw new Error(FAILED);
  }
  return new Uint8Array(await blob.arrayBuffer());
}
