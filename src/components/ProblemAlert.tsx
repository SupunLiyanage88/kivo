import { useState } from 'react';
import { AlertTriangle, Copy, RotateCw } from 'lucide-react';
import type { Problem } from '../services/types';

interface ProblemAlertProps {
  problem: Problem;
  onRetry?: () => void;
  retryLabel?: string;
}

/** Persistent inline failure with a copyable diagnostic ID and optional retry. */
export function ProblemAlert({ problem, onRetry, retryLabel = 'Retry' }: ProblemAlertProps) {
  const [copied, setCopied] = useState(false);

  const copyDiagnostic = async () => {
    try {
      if (navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(problem.correlationId);
        setCopied(true);
        window.setTimeout(() => setCopied(false), 2000);
      }
    } catch {
      setCopied(false);
    }
  };

  return (
    <div className="alert" role="alert">
      <AlertTriangle size={16} aria-hidden="true" style={{ flexShrink: 0, marginTop: 1 }} />
      <div className="alert-body">
        <span>{problem.message}</span>
        <span className="secondary">
          Diagnostic ID <span className="mono">{problem.correlationId}</span>
          {copied ? ' · Copied' : ''}
        </span>
      </div>
      <div className="action-row">
        {onRetry ? (
          <button type="button" className="btn btn-compact" onClick={onRetry}>
            <RotateCw size={14} aria-hidden="true" />
            {retryLabel}
          </button>
        ) : null}
        <button
          type="button"
          className="btn btn-compact"
          onClick={copyDiagnostic}
          aria-label="Copy diagnostic ID"
        >
          <Copy size={14} aria-hidden="true" />
          Copy ID
        </button>
      </div>
    </div>
  );
}
