import type { FieldLayout, Rank, TypeLayout, Value } from '../types/nodeset';

/** 編集できる多次元配列の要素数の上限（要素ごとに入力欄を作るので、多すぎると画面が固まる） */
export const MAX_MATRIX_ITEMS = 1000;

/** 1 つの次元の大きさの上限（Int32 の最大） */
const MAX_DIMENSION = 2 ** 31 - 1;

/** 型の表示名（組み込み型は型名、列挙型・Structure は DataType の名前） */
export function typeName(layout: TypeLayout): string {
  return layout.kind === 'scalar' ? layout.typeName : layout.name;
}

/** 新しく作る値（列挙型は最初の選択肢、Structure は省略できないフィールドだけを持つ） */
export function defaultValue(layout: TypeLayout): Value {
  switch (layout.kind) {
    case 'scalar':
      return { kind: 'scalar', text: '' };
    case 'enum':
      return { kind: 'scalar', text: String(layout.choices[0]?.value ?? '') };
    case 'structure':
      return {
        kind: 'structure',
        fields: layout.fields.map((field) => (field.optional ? null : defaultFieldValue(field))),
      };
  }
}

/** フィールドの新しい値（配列なら空の配列） */
export function defaultFieldValue(field: FieldLayout): Value {
  return field.isArray ? { kind: 'array', items: [] } : defaultValue(field.layout);
}

/**
 * 値を設定し始めるときの値。多次元配列の大きさは、ValueRank と次元の数が合う
 * ArrayDimensions があればそれを使い、無ければ（要素が多すぎるときも）すべて 0 から始める
 */
export function startingValue(
  layout: TypeLayout,
  rank: Rank,
  valueRank: number,
  arrayDimensions?: string,
): Value {
  switch (rank) {
    case 'scalar':
      return defaultValue(layout);
    case 'array':
      return { kind: 'array', items: [] };
    case 'matrix': {
      const count = Math.max(valueRank, 2);
      const sizes = (arrayDimensions ?? '').split(',').map(parseSize);
      const usable = sizes.length === count && !hasTooManyItems(sizes);
      const dimensions = usable ? sizes : new Array<number>(count).fill(0);
      return resizeMatrix(layout, { dimensions: [], items: [] }, dimensions);
    }
  }
}

/** 次元の大きさの入力を数にする（数でなければ 0） */
export function parseSize(text: string): number {
  const size = Math.floor(Number(text));
  return size > 0 ? Math.min(size, MAX_DIMENSION) : 0;
}

/** 多次元配列の要素が、編集できる数より多いか */
export function hasTooManyItems(dimensions: number[]): boolean {
  return product(dimensions) > MAX_MATRIX_ITEMS;
}

/** 多次元配列の大きさを変える。残る位置の要素はそのまま、新しい位置は新しい値にする */
export function resizeMatrix(
  layout: TypeLayout,
  matrix: { dimensions: number[]; items: Value[] },
  dimensions: number[],
): Value {
  const items = Array.from({ length: product(dimensions) }, (_, index) => {
    const position = matrixPosition(index, dimensions);
    const inside = position.every((p, k) => p < (matrix.dimensions[k] ?? 0));
    return inside ? matrix.items[matrixIndex(position, matrix.dimensions)] : defaultValue(layout);
  });
  return { kind: 'matrix', dimensions, items };
}

/** 要素の並び順（最後の次元が最も速く変わる）での位置を、各次元の添字にする */
export function matrixPosition(index: number, dimensions: number[]): number[] {
  const position = new Array<number>(dimensions.length);
  for (let k = dimensions.length - 1; k >= 0; k--) {
    position[k] = index % dimensions[k];
    index = Math.floor(index / dimensions[k]);
  }
  return position;
}

function matrixIndex(position: number[], dimensions: number[]): number {
  return position.reduce((index, p, k) => index * dimensions[k] + p, 0);
}

function product(dimensions: number[]): number {
  return dimensions.reduce((total, size) => total * size, 1);
}

/** 値の短い表記（配列は `[1, 2]`、Structure は `X=1, Y={A=2}`、省略したフィールドは出さない） */
export function typedValueText(layout: TypeLayout, value: Value): string {
  switch (value.kind) {
    case 'scalar':
      return layout.kind === 'enum'
        ? (layout.choices.find((choice) => String(choice.value) === value.text)?.name ?? value.text)
        : value.text;
    case 'array':
      return listText(value.items.map((item) => itemText(layout, item)));
    case 'matrix':
      return nestedText(
        value.items.map((item) => itemText(layout, item)),
        value.dimensions,
      );
    case 'structure': {
      const fields = layout.kind === 'structure' ? layout.fields : [];
      return fields
        .flatMap((field, index) => {
          const fieldValue = value.fields[index];
          return fieldValue ? [`${field.name}=${itemText(field.layout, fieldValue)}`] : [];
        })
        .join(', ');
    }
  }
}

/** 入れ子の値の表記（Structure は `{…}` で囲む） */
function itemText(layout: TypeLayout, value: Value): string {
  const text = typedValueText(layout, value);
  return value.kind === 'structure' ? `{${text}}` : text;
}

function listText(items: string[]): string {
  return `[${items.join(', ')}]`;
}

function nestedText(items: string[], dimensions: number[]): string {
  const [size, ...rest] = dimensions;
  if (rest.length === 0) {
    return listText(items);
  }
  const step = product(rest);
  return listText(
    Array.from({ length: size }, (_, i) => nestedText(items.slice(i * step, (i + 1) * step), rest)),
  );
}
