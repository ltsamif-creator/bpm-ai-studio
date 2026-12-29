/**
 * Клиент внутреннего UI API (/api/*).
 * Используется только интерфейсом приложения; контракт MCP не затрагивается.
 */

import type { Idef0Document } from './types';

const API_BASE_URL =
  import.meta.env.VITE_MCP_URL || (import.meta.env.DEV ? 'http://127.0.0.1:3100' : '');

export interface ProcessInfo {
  diagramId: string;
  processId: string;
  name: string;
  type: string;
  elementCount: number;
  flowCount: number;
  taskCount: number;
  callActivityCount: number;
  parentIds: string[];
  childCount: number;
  createdAt: string;
  updatedAt: string;
}

export interface ProcessEdge {
  parentDiagramId: string;
  childDiagramId: string;
  elementId: string;
  elementName: string;
  elementType: string;
}

export interface ProcessRegistryResponse {
  processes: ProcessInfo[];
  edges: ProcessEdge[];
  count: number;
}

export interface OrgUnit {
  id: string;
  name: string;
  parentId: string | null;
  description: string | null;
  sortOrder: number;
  createdAt: string;
  updatedAt: string;
}

export interface OrgPosition {
  id: string;
  unitId: string;
  name: string;
  roleCode: string | null;
  ratePerHour: number;
  monthlyHours: number;
  headcount: number;
  description: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface OrgResponse {
  units: OrgUnit[];
  positions: OrgPosition[];
  unitCount: number;
  positionCount: number;
}

export interface AddChildResponse {
  success: boolean;
  parentDiagramId: string;
  childDiagramId: string;
  elementId: string;
  childName: string;
  created: boolean;
  message: string;
}

export interface FcaParams {
  diagramId: string;
  frequencyMonth: number;
  includeChildren: boolean;
}

export interface FcaSummary {
  diagramId: string;
  processName: string;
  frequencyMonth: number;
  includeChildren: boolean;
  taskCount: number;
  durationPerInstanceMin: number;
  durationPerInstanceHours: number;
  durationMonthMin: number;
  durationMonthHours: number;
  laborCostPerInstance: number;
  laborCostMonth: number;
  fte: number;
  monthlyNormHours: number;
  vaShare: number;
  bvaShare: number;
  nvaShare: number;
  vaDurationShare: number;
  bvaDurationShare: number;
  nvaDurationShare: number;
  automatedTaskCount: number;
  unassignedTaskCount: number;
  missingDurationTaskCount: number;
  warningCount: number;
}

export interface FcaTask {
  elementId: string;
  diagramId: string;
  processName: string;
  elementType: string;
  name: string;
  depth: number;
  role: string;
  assigneePositionId: string | null;
  positionName: string;
  unitId: string | null;
  unitName: string;
  durationMin: number;
  valueType: 'VA' | 'BVA' | 'NVA' | string;
  ratePerHour: number;
  costPerInstance: number;
  costMonth: number;
  automated: boolean;
  functionFormula?: string;
  functionFormulaProvided?: boolean;
  functionalType?: 'main' | 'auxiliary' | 'excessive' | 'missing' | string;
  functionalTypeSource?: string;
  significance?: number | null;
  costShare?: number;
  significanceShare?: number | null;
  coefficient?: number | null;
  coefficientPercent?: number | null;
  diagnosis?: string;
  functionalRecommendation?: string;
  warnings: string[];
}

export interface FcaFunctionalZone {
  elementId: string;
  name: string;
  functionFormula: string;
  functionalType: string;
  significance: number | null;
  costPerInstance: number;
  costMonth: number;
  costShare: number;
  significanceShare: number | null;
  coefficient: number | null;
  coefficientPercent: number | null;
  diagnosis: string;
  recommendation: string;
}

export interface FcaFunctional {
  theory: string;
  functionCount: number;
  explicitFormulaCount: number;
  missingFormulaCount: number;
  missingFormulaTasks: Array<{ elementId: string; name: string }>;
  significanceAssessedCount: number;
  totalSignificance: number;
  byType: Record<string, number>;
  overpricedCount: number;
  underfundedCount: number;
  balancedCount: number;
  insufficientDataCount: number;
  excessiveCount: number;
  missingFunctionCount: number;
  excessiveCostPerInstance: number;
  excessiveCostMonth: number;
  problemZoneCount: number;
  problemZones: FcaFunctionalZone[];
  recommendations: string[];
}

export interface FcaByPosition {
  positionId: string | null;
  positionName: string;
  unitId: string | null;
  unitName: string;
  ratePerHour: number;
  headcount: number;
  taskCount: number;
  durationPerInstanceMin: number;
  durationMonthMin: number;
  costPerInstance: number;
  costMonth: number;
  fte: number;
}

export interface FcaByUnit {
  unitId: string | null;
  unitName: string;
  taskCount: number;
  durationPerInstanceMin: number;
  durationMonthMin: number;
  costPerInstance: number;
  costMonth: number;
}

export interface FcaByValue {
  valueType: 'VA' | 'BVA' | 'NVA' | string;
  label: string;
  taskCount: number;
  durationMin: number;
  durationMonthMin: number;
  costPerInstance: number;
  costMonth: number;
  costShare: number;
  durationShare: number;
}

export interface FcaByProcess {
  diagramId: string;
  processName: string;
  depth: number;
  taskCount: number;
  directTaskCount: number;
  durationPerInstanceMin: number;
  durationMonthMin: number;
  costPerInstance: number;
  costMonth: number;
  directDurationMin: number;
  directCostPerInstance: number;
}

export interface FcaWarning {
  code: string;
  message: string;
  elementId?: string;
  elementName?: string;
  diagramId?: string;
  processName?: string;
}

export interface FcaReport {
  diagramId: string;
  processName: string;
  params: FcaParams;
  summary: FcaSummary;
  functional?: FcaFunctional;
  tasks: FcaTask[];
  byPosition: FcaByPosition[];
  byUnit: FcaByUnit[];
  byValue: FcaByValue[];
  byProcess: FcaByProcess[];
  warnings: FcaWarning[];
}

export type ConventionSeverity = 'error' | 'warning' | 'info';

export interface NamingParams {
  language: string;
  processPattern: string;
  taskPattern: string;
  eventPattern: string;
  gatewayPattern: string;
}

export interface NotationParams {
  requireStartEvent: boolean;
  requireEndEvent: boolean;
  allowedGatewayTypes: string[];
  forbiddenElements: string[];
}

export interface StructureParams {
  maxDecompositionDepth: number;
  requireCallActivity: boolean;
  laneRequired: boolean;
}

export interface ConventionOrgParams {
  laneMustReferencePosition: boolean;
  forbidUnnamedRoles: boolean;
}

export interface ConventionFsaParams {
  requireFunctionFormula: boolean;
  requireFunctionalType: boolean;
  requireSignificance: boolean;
}

export interface LayoutParams {
  flowDirection: string;
  snapToGrid: boolean;
}

export interface InvariantsParams {
  enforceCompetencyLogic: boolean;
  enforceTransferredInformation: boolean;
}

export interface ConventionParams {
  naming: NamingParams;
  notation: NotationParams;
  structure: StructureParams;
  org: ConventionOrgParams;
  fsa: ConventionFsaParams;
  layout: LayoutParams;
  invariants: InvariantsParams;
  strictness: ConventionSeverity;
}

export interface ModelingConvention {
  id: number;
  projectId: number;
  name: string;
  description: string | null;
  isActive: boolean;
  params: ConventionParams;
  updatedAt?: string | null;
  message?: string;
}

export interface ConventionPreset {
  id: number;
  code: string;
  name: string;
  description: string | null;
  params: ConventionParams;
}

export interface ConventionPresetsResponse {
  presets: ConventionPreset[];
  count: number;
}

async function apiRequest<T>(path: string, options: RequestInit = {}): Promise<T> {
  const headers: Record<string, string> = {
    ...(options.headers as Record<string, string> | undefined),
  };
  if (options.body && !headers['Content-Type']) {
    headers['Content-Type'] = 'application/json';
  }
  const response = await fetch(`${API_BASE_URL}${path}`, { ...options, headers });
  let payload: unknown = null;
  const text = await response.text();
  if (text) {
    try {
      payload = JSON.parse(text);
    } catch {
      payload = null;
    }
  }
  if (!response.ok) {
    const message =
      payload && typeof payload === 'object' && typeof (payload as { error?: unknown }).error === 'string'
        ? (payload as { error: string }).error
        : `Ошибка запроса (${response.status})`;
    throw new Error(message);
  }
  return payload as T;
}

export const apiClient = {
  fetchProcesses: () => apiRequest<ProcessRegistryResponse>('/api/processes'),

  renameProcess: (diagramId: string, name: string) =>
    apiRequest<{ success: boolean; diagramId: string; name: string; message: string }>(
      `/api/processes/${encodeURIComponent(diagramId)}`,
      { method: 'PATCH', body: JSON.stringify({ name }) }
    ),

  deleteProcess: (diagramId: string) =>
    apiRequest<{ success: boolean; diagramId: string; message: string }>(
      `/api/processes/${encodeURIComponent(diagramId)}`,
      { method: 'DELETE' }
    ),

  addChildProcess: (parentDiagramId: string, payload: { childDiagramId?: string; name?: string }) =>
    apiRequest<AddChildResponse>(
      `/api/processes/${encodeURIComponent(parentDiagramId)}/children`,
      { method: 'POST', body: JSON.stringify(payload) }
    ),

  restoreDiagramContent: (
    diagramId: string,
    payload: { elements: unknown[]; flows: unknown[] }
  ) =>
    apiRequest<{
      success: boolean;
      diagramId: string;
      elementCount: number;
      flowCount: number;
      message: string;
    }>(`/api/processes/${encodeURIComponent(diagramId)}/content`, {
      method: 'PUT',
      body: JSON.stringify(payload),
    }),

  saveIdef0: (
    diagramId: string,
    payload: Pick<Idef0Document, 'name' | 'inputs' | 'outputs' | 'controls' | 'mechanisms'>
  ) =>
    apiRequest<{
      success: boolean;
      diagramId: string;
      name: string;
      idef0Json: Idef0Document;
      message: string;
    }>(`/api/processes/${encodeURIComponent(diagramId)}/idef0`, {
      method: 'PUT',
      body: JSON.stringify(payload),
    }),

  fetchOrg: () => apiRequest<OrgResponse>('/api/org'),

  createUnit: (payload: { name: string; parentId?: string | null; description?: string }) =>
    apiRequest<{ success: boolean; unit: OrgUnit; message: string }>('/api/org/units', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),

  updateUnit: (
    unitId: string,
    payload: { name?: string; parentId?: string | null; description?: string | null }
  ) =>
    apiRequest<{ success: boolean; unit: OrgUnit; message: string }>(
      `/api/org/units/${encodeURIComponent(unitId)}`,
      { method: 'PATCH', body: JSON.stringify(payload) }
    ),

  deleteUnit: (unitId: string) =>
    apiRequest<{ success: boolean; message: string }>(
      `/api/org/units/${encodeURIComponent(unitId)}`,
      { method: 'DELETE' }
    ),

  createPosition: (payload: {
    unitId: string;
    name: string;
    roleCode?: string;
    ratePerHour: number;
    monthlyHours: number;
    headcount: number;
    description?: string;
  }) =>
    apiRequest<{ success: boolean; position: OrgPosition; message: string }>('/api/org/positions', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),

  updatePosition: (
    positionId: string,
    payload: Partial<{
      unitId: string;
      name: string;
      roleCode: string | null;
      ratePerHour: number;
      monthlyHours: number;
      headcount: number;
      description: string | null;
    }>
  ) =>
    apiRequest<{ success: boolean; position: OrgPosition; message: string }>(
      `/api/org/positions/${encodeURIComponent(positionId)}`,
      { method: 'PATCH', body: JSON.stringify(payload) }
    ),

  deletePosition: (positionId: string) =>
    apiRequest<{ success: boolean; clearedAssignments: number; message: string }>(
      `/api/org/positions/${encodeURIComponent(positionId)}`,
      { method: 'DELETE' }
    ),

  fetchFcaReport: (diagramId: string) =>
    apiRequest<FcaReport>(`/api/fca/report?diagramId=${encodeURIComponent(diagramId)}`),

  saveFcaParams: (
    diagramId: string,
    payload: { frequencyMonth: number; includeChildren: boolean }
  ) =>
    apiRequest<{ success: boolean; params: FcaParams; message: string }>(
      `/api/fca/params/${encodeURIComponent(diagramId)}`,
      { method: 'PUT', body: JSON.stringify(payload) }
    ),

  fetchConvention: () => apiRequest<ModelingConvention>('/api/convention/get'),

  fetchConventionPresets: () =>
    apiRequest<ConventionPresetsResponse>('/api/convention/list_presets'),

  updateConvention: (payload: {
    name?: string;
    description?: string | null;
    isActive?: boolean;
    params: ConventionParams;
  }) =>
    apiRequest<ModelingConvention>('/api/convention/update', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),

  applyConventionPreset: (code: string) =>
    apiRequest<ModelingConvention>('/api/convention/apply_preset', {
      method: 'POST',
      body: JSON.stringify({ code }),
    }),
};
