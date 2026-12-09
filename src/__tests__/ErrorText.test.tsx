import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { ErrorText } from '../components/ErrorText';

describe('ErrorText', () => {
  it('announces the message as an alert', () => {
    render(<ErrorText message="The file could not be read" />);
    const alert = screen.getByRole('alert');
    expect(alert).toHaveTextContent('The file could not be read');
    expect(alert).toHaveAttribute('class', 'error-text');
  });

  it('adds the given class after error-text', () => {
    render(<ErrorText message="Failed" className="network-error" />);
    expect(screen.getByRole('alert')).toHaveAttribute('class', 'error-text network-error');
  });

  it('renders nothing without a message', () => {
    const { container } = render(<ErrorText message={undefined} />);
    expect(container).toBeEmptyDOMElement();
    render(<ErrorText message="" />);
    expect(screen.queryByRole('alert')).toBeNull();
  });
});
