import { screen, fireEvent } from '@testing-library/react';
import { renderInEnglish, renderInJapanese } from './i18n';
import { describe, it, expect, vi } from 'vitest';
import { ModellingRuleForm, TypeAttributesForm } from '../components/TypeAttributesForm';
import type { UANode } from '../types/nodeset';

const pumpType: UANode = {
  nodeClass: 'ObjectType',
  nodeId: 'ns=1;i=1',
  browseName: '1:PumpType',
  displayName: { text: 'PumpType' },
  references: [],
  isAbstract: false,
};

const feeds: UANode = {
  nodeClass: 'ReferenceType',
  nodeId: 'ns=1;i=4',
  browseName: '1:Feeds',
  displayName: { text: 'Feeds' },
  references: [],
  isAbstract: false,
  symmetric: false,
  inverseName: { locale: 'en', text: 'FedBy' },
};

describe('ModellingRuleForm', () => {
  it('changes the ModellingRule of an instance declaration', () => {
    const onUpdate = vi.fn();
    renderInEnglish(<ModellingRuleForm rule="Mandatory" onUpdate={onUpdate} />);
    const select = screen.getByLabelText('ModellingRule');
    expect(select).toHaveValue('Mandatory');
    const apply = screen.getByRole('button', { name: 'Apply' });
    expect(apply).toBeDisabled();

    fireEvent.change(select, { target: { value: 'OptionalPlaceholder' } });
    fireEvent.click(apply);
    expect(onUpdate).toHaveBeenCalledWith('OptionalPlaceholder');
  });

  it('removes the ModellingRule', () => {
    const onUpdate = vi.fn();
    renderInEnglish(<ModellingRuleForm rule="Optional" onUpdate={onUpdate} />);
    fireEvent.change(screen.getByLabelText('ModellingRule'), { target: { value: '' } });
    fireEvent.click(screen.getByRole('button', { name: 'Apply' }));
    expect(onUpdate).toHaveBeenCalledWith(null);
  });

  it('offers no ModellingRule in Japanese', () => {
    renderInJapanese(<ModellingRuleForm rule={null} onUpdate={vi.fn()} />);
    expect(screen.getByRole('option', { name: 'なし' })).toHaveProperty('selected', true);
    expect(screen.getByRole('button', { name: '適用' })).toBeDisabled();
  });
});

describe('TypeAttributesForm', () => {
  it('makes a type abstract', () => {
    const onUpdate = vi.fn();
    renderInEnglish(<TypeAttributesForm node={pumpType} onUpdate={onUpdate} />);
    expect(screen.getByRole('heading', { name: 'Type attributes' })).toBeInTheDocument();
    expect(screen.queryByLabelText('Symmetric')).not.toBeInTheDocument();
    const apply = screen.getByRole('button', { name: 'Apply' });
    expect(apply).toBeDisabled();

    fireEvent.click(screen.getByLabelText('IsAbstract'));
    fireEvent.click(apply);
    expect(onUpdate).toHaveBeenCalledWith({ isAbstract: true });
  });

  it('edits the InverseName of a reference type and keeps its locale', () => {
    const onUpdate = vi.fn();
    renderInEnglish(<TypeAttributesForm node={feeds} onUpdate={onUpdate} />);
    const inverse = screen.getByLabelText('InverseName');
    expect(inverse).toHaveValue('FedBy');
    fireEvent.change(inverse, { target: { value: ' SuppliedBy ' } });
    fireEvent.click(screen.getByRole('button', { name: 'Apply' }));
    expect(onUpdate).toHaveBeenCalledWith({
      isAbstract: false,
      symmetric: false,
      inverseName: { locale: 'en', text: 'SuppliedBy' },
    });
  });

  it('drops the InverseName of a symmetric reference type', () => {
    const onUpdate = vi.fn();
    renderInEnglish(<TypeAttributesForm node={feeds} onUpdate={onUpdate} />);
    fireEvent.click(screen.getByLabelText('Symmetric'));
    expect(screen.getByLabelText('InverseName')).toBeDisabled();
    fireEvent.click(screen.getByRole('button', { name: 'Apply' }));
    expect(onUpdate).toHaveBeenCalledWith({ isAbstract: false, symmetric: true });
  });

  it('adds an InverseName without a locale', () => {
    const onUpdate = vi.fn();
    const plain: UANode = { ...feeds, inverseName: undefined };
    renderInEnglish(<TypeAttributesForm node={plain} onUpdate={onUpdate} />);
    const apply = screen.getByRole('button', { name: 'Apply' });
    fireEvent.change(screen.getByLabelText('InverseName'), { target: { value: '   ' } });
    expect(apply).toBeDisabled();
    fireEvent.change(screen.getByLabelText('InverseName'), { target: { value: 'FedBy' } });
    fireEvent.click(apply);
    expect(onUpdate).toHaveBeenCalledWith({
      isAbstract: false,
      symmetric: false,
      inverseName: { text: 'FedBy' },
    });
  });

  it('is labelled in Japanese', () => {
    renderInJapanese(<TypeAttributesForm node={feeds} onUpdate={vi.fn()} />);
    expect(screen.getByRole('heading', { name: '型の属性' })).toBeInTheDocument();
  });

  it('shows nothing for nodes that are not types', () => {
    const { container } = renderInEnglish(
      <TypeAttributesForm
        node={{
          nodeClass: 'Method',
          nodeId: 'ns=1;i=9',
          browseName: '1:Start',
          displayName: { text: 'Start' },
          references: [],
          executable: true,
        }}
        onUpdate={vi.fn()}
      />,
    );
    expect(container).toBeEmptyDOMElement();
  });
});
