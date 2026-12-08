/**
 * Rust 側 `commands::CommandError` のシリアライズ結果。
 * `code` ごとの値から Frontend が表示言語の文を組み立てる。`message` は英語の文（未知の `code` 用）
 */
export type CommandError = { message: string } & (
  | {
      code: 'readFailed' | 'writeFailed';
      path: string;
      reason: 'notFound' | 'permissionDenied' | 'other';
      detail: string;
    }
  | {
      code:
        | 'noDocument'
        | 'noImportSource'
        | 'nothingCopied'
        | 'cloudNoApiKey'
        | 'cloudUnauthorized'
        | 'csvEmpty'
        | 'noNodesToAdd'
        | 'noNodeIdsToAssign'
        | 'notSavedYet'
        | 'emptyContent'
        | 'nothingToUndo'
        | 'nothingToRedo'
        | 'emptyDataType'
        | 'emptyReferenceType'
        | 'emptySelection'
        | 'emptyNamespaceUri'
        | 'emptyArgumentName'
        | 'emptyFieldName'
        | 'emptyModelUri'
        | 'enumStringsNeedSequentialValues';
    }
  | {
      code:
        | 'nodeNotFound'
        | 'duplicateNodeId'
        | 'parentNotFound'
        | 'notAVariable'
        | 'notAType'
        | 'abstractType'
        | 'supertypeCycle'
        | 'notAnInstance'
        | 'notAnObject'
        | 'notAnEventType'
        | 'notAStateMachine'
        | 'notAState'
        | 'initialStateExists'
        | 'noDefaultBrowseName'
        | 'notAMethod'
        | 'notADataType'
        | 'noDefinition'
        | 'targetNotFound'
        | 'cannotMove'
        | 'moveIntoOwnSubtree'
        | 'cannotPasteInto'
        | 'nodeIdOutsideModel'
        | 'notNumericNodeId'
        | 'noFreeNumbers'
        | 'notATypeNode'
        | 'noModellingRule'
        | 'symmetricWithInverseName';
      nodeId: string;
    }
  | { code: 'supertypeClassMismatch'; nodeId: string; supertype: string }
  | { code: 'memberNotFound' | 'memberAlreadyExists'; nodeId: string; browseName: string }
  | { code: 'placeholderNeedsName'; browseName: string }
  | { code: 'translationNeedsLocale' }
  | { code: 'noOwnNamespace' }
  | { code: 'duplicateLocale'; locale: string }
  | { code: 'invalidSamplingInterval'; value: string }
  | { code: 'invalidRole'; role: string }
  | { code: 'duplicateRole'; role: string }
  | { code: 'numberInUse'; number: string }
  | { code: 'childNameInUse'; browseName: string }
  | { code: 'lowAboveHigh'; name: string; low: string; high: string }
  | { code: 'menuFailed' | 'windowFailed' | 'malformedXml'; detail: string }
  | { code: 'cloudConnection' | 'cloudInvalidResponse' | 'cloudKeyStore'; detail: string }
  | { code: 'cloudNotFound' | 'cloudNoNodeSetXml'; identifier: string }
  | { code: 'cloudStatus'; status: string }
  | { code: 'unexpectedRoot'; element: string }
  | { code: 'notModelDesign'; element: string }
  | { code: 'missingAttribute'; element: string; attribute: string }
  | {
      code: 'invalidAttribute';
      element: string;
      attribute: string;
      value: string;
    }
  | {
      code:
        | 'invalidNodeId'
        | 'invalidQualifiedName'
        | 'invalidArrayDimensions'
        | 'invalidPublicationDate';
      value: string;
    }
  | { code: 'noTopLevelPlacement'; nodeClass: string }
  | { code: 'referenceNotLoaded'; uri: string }
  | { code: 'csvMissingColumn'; column: string }
  | { code: 'csvUnterminatedQuote'; line: string }
  | { code: 'invalidValueRank'; valueRank: string }
  | { code: 'unsupportedValue'; dataType: string }
  | { code: 'invalidValue'; typeName: string; value: string }
  | {
      code: 'duplicateReference' | 'referenceNotFound';
      nodeId: string;
      referenceType: string;
      target: string;
    }
  | {
      code:
        | 'reservedNamespaceUri'
        | 'duplicateNamespaceUri'
        | 'unknownModelUri'
        | 'duplicateModelUri'
        | 'namespaceNotInModel';
      uri: string;
    }
  | { code: 'namespaceInUse'; index: string; uri: string }
  | { code: 'duplicateArgumentName' | 'duplicateFieldName' | 'missingFieldValue'; name: string }
  | { code: 'duplicateFieldValue'; value: string }
  | { code: 'invalidDataType'; dataType: string }
);

/** Backend から届いたエラーか（Tauri の引数エラーなどは文字列で届く） */
export function isCommandError(value: unknown): value is CommandError {
  return (
    typeof value === 'object' &&
    value !== null &&
    typeof (value as { code?: unknown }).code === 'string' &&
    typeof (value as { message?: unknown }).message === 'string'
  );
}
