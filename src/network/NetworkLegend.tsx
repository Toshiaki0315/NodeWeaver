import { useI18n } from '../i18n/I18nProvider';
import type { NodeClass } from '../types/nodeset';
import {
  NODE_CLASS_STYLES,
  OTHER_REFERENCE_STYLE,
  REFERENCE_STYLES,
  type ReferenceStyle,
} from './elements';
import { nodeClassJa, referenceTypeJa } from './translate';

function Line({ style }: { style: ReferenceStyle }) {
  return (
    <svg className="network-legend-line" width="28" height="8" aria-hidden="true">
      <line
        x1="0"
        y1="4"
        x2="28"
        y2="4"
        stroke={style.color}
        strokeWidth={style.width}
        strokeDasharray={style.dash}
      />
    </svg>
  );
}

/** ノードの形と色、参照の線の凡例（図に重なるので畳める） */
export function NetworkLegend() {
  const { t, language } = useI18n();
  const withJa = (name: string, ja: string | undefined) =>
    language === 'ja' && ja ? `${name}（${ja}）` : name;

  return (
    <details className="network-legend" aria-label={t.network.legend} open>
      <summary>{t.network.legend}</summary>
      <h4>{t.network.nodeClasses}</h4>
      <ul>
        {(Object.keys(NODE_CLASS_STYLES) as NodeClass[]).map((nodeClass) => {
          const { shape, color } = NODE_CLASS_STYLES[nodeClass];
          return (
            <li key={nodeClass}>
              <span
                className={`network-legend-swatch network-shape-${shape}`}
                aria-hidden="true"
              >
                <span className="network-node-shape" style={{ backgroundColor: color }} />
              </span>
              {withJa(nodeClass, nodeClassJa(nodeClass))}
            </li>
          );
        })}
      </ul>
      <h4>{t.network.referenceTypes}</h4>
      <ul>
        {Object.entries(REFERENCE_STYLES).map(([referenceType, style]) => (
          <li key={referenceType}>
            <Line style={style} />
            {withJa(referenceType, referenceTypeJa(referenceType))}
          </li>
        ))}
        <li>
          <Line style={OTHER_REFERENCE_STYLE} />
          {t.network.otherReferences}
        </li>
      </ul>
      <p className="network-legend-hint">{t.network.legendHint}</p>
    </details>
  );
}
