export interface ValidationIssue {
  elementId?: string | null;
  elementType?: string;
  message: string;
  severity: 'error' | 'warning' | 'info' | string;
  rule?: string;
  source?: string;
}

export interface ConventionValidationMeta {
  name: string;
  strictness: string;
}

export interface ValidationResult {
  valid: boolean;
  errors: ValidationIssue[];
  warnings: ValidationIssue[];
  conventions?: ValidationIssue[];
  convention?: ConventionValidationMeta | null;
}

export interface Bottleneck {
  location?: string;
  elementId?: string;
  description: string;
  severity: 'low' | 'medium' | 'high' | string;
  rootCause?: string;
}

export interface AnalystQuestion {
  id?: string;
  question: string;
  context?: string;
  elementId?: string | null;
  suggestedAnswer?: string | null;
}

export interface Suggestion {
  type?: string;
  description: string;
  principle?: string;
}

export interface ProcessMetrics {
  timeAxis?: number | null;
  costAxis?: number | null;
  throughputAxis?: number | null;
  qualityAxis?: number | null;
}

export interface AnalysisResult {
  bottlenecks: Bottleneck[];
  questions: AnalystQuestion[];
  suggestions: Suggestion[];
  metrics?: ProcessMetrics;
  reportId?: string;
}

export interface ToastMessage {
  id: number;
  kind: 'success' | 'error' | 'info' | 'warning';
  title?: string;
  message: string;
}

export interface TemplateInfo {
  id: string;
  name: string;
  description: string;
}

export interface Idef0Document {
  functionId?: string;
  name: string;
  type: string;
  inputs: string[];
  outputs: string[];
  controls: string[];
  mechanisms: string[];
  parentDiagramId?: string;
  parentFunctionId?: string;
  [key: string]: unknown;
}
