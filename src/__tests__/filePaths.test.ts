import { describe, it, expect } from 'vitest';
import { baseName, exportPathFor, nodeIdCsvPathFor, withExtension } from '../filePaths';

describe('filePaths', () => {
  it('takes the file name from a macOS or Windows path', () => {
    expect(baseName('/models/Boiler.xml')).toBe('Boiler.xml');
    expect(baseName('C:\\models\\Pump.xml')).toBe('Pump.xml');
    expect(baseName('Plain.xml')).toBe('Plain.xml');
  });

  it('replaces only the last extension of the file name', () => {
    expect(withExtension('/models/Boiler.NodeSet2.xml', 'csv')).toBe('/models/Boiler.NodeSet2.csv');
    expect(withExtension('/models.v2/README', 'md')).toBe('/models.v2/README.md');
    expect(withExtension('/models/.hidden', 'csv')).toBe('/models/.hidden.csv');
  });

  it('puts exports next to the open file, or names them nodes when unsaved', () => {
    expect(exportPathFor('/models/model.xml', 'nodeSet')).toBe('/models/model.subset.xml');
    expect(exportPathFor('/models/model.xml', 'binarySchema')).toBe('/models/model.Types.bsd');
    expect(exportPathFor(null, 'markdown')).toBe('nodes.md');
    expect(nodeIdCsvPathFor('/models/model.xml')).toBe('/models/model.NodeIds.csv');
    expect(nodeIdCsvPathFor(null)).toBe('NodeIds.csv');
  });
});
