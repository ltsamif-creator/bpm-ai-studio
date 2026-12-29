import { create } from 'zustand';
import { persist } from 'zustand/middleware';
import type { Idef0Document } from '../types';

export interface DiagramElement {
  id: string;
  elementType: string;
  name: string;
  x: number;
  y: number;
  width: number;
  height: number;
  parentId?: string | null;
  properties: Record<string, unknown>;
}

export interface DiagramFlow {
  id: string;
  sourceId: string;
  targetId: string;
  flowType: 'sequenceFlow' | 'messageFlow' | string;
  conditionExpression?: string | null;
  waypoints?: Array<{ x: number; y: number }>;
}

export interface DiagramState {
  diagramId: string | null;
  processId: string | null;
  name: string;
  diagramType: string;
  elements: DiagramElement[];
  flows: DiagramFlow[];
  idef0: Idef0Document | null;
  isLoading: boolean;
  error: string | null;

  setDiagram: (
    diagramId: string,
    processId: string,
    name: string,
    elements: DiagramElement[],
    flows: DiagramFlow[],
    diagramType?: string,
    idef0?: Idef0Document | null
  ) => void;
  setIdef0: (document: Idef0Document, name?: string) => void;
  setContent: (elements: DiagramElement[], flows: DiagramFlow[]) => void;
  addElement: (element: DiagramElement) => void;
  updateElement: (id: string, patch: Partial<DiagramElement>) => void;
  deleteElement: (id: string) => void;
  addFlow: (flow: DiagramFlow) => void;
  removeFlowsForElement: (elementId: string) => void;
  setLoading: (loading: boolean) => void;
  setError: (error: string | null) => void;
  clearDiagram: () => void;
}

export const useDiagramStore = create<DiagramState>()(
  persist(
    (set) => ({
      diagramId: null,
      processId: null,
      name: '',
      diagramType: 'bpmn',
      elements: [],
      flows: [],
      idef0: null,
      isLoading: false,
      error: null,

      setDiagram: (diagramId, processId, name, elements, flows, diagramType, idef0) =>
        set({
          diagramId,
          processId,
          name,
          diagramType: diagramType === 'idef0' ? 'idef0' : 'bpmn',
          elements,
          flows,
          idef0: diagramType === 'idef0' ? idef0 ?? null : null,
          error: null,
        }),

      setIdef0: (document, name) =>
        set((state) => ({
          idef0: document,
          name: name ?? state.name,
          diagramType: 'idef0',
        })),

      setContent: (elements, flows) => set({ elements, flows }),

      addElement: (element) =>
        set((state) => ({ elements: [...state.elements, element] })),

      updateElement: (id, patch) =>
        set((state) => ({
          elements: state.elements.map((e) => (e.id === id ? { ...e, ...patch } : e)),
        })),

      deleteElement: (id) =>
        set((state) => ({
          elements: state.elements.filter((e) => e.id !== id),
          flows: state.flows.filter((f) => f.sourceId !== id && f.targetId !== id),
        })),

      addFlow: (flow) => set((state) => ({ flows: [...state.flows, flow] })),

      removeFlowsForElement: (elementId) =>
        set((state) => ({
          flows: state.flows.filter(
            (f) => f.sourceId !== elementId && f.targetId !== elementId
          ),
        })),

      setLoading: (isLoading) => set({ isLoading }),
      setError: (error) => set({ error }),

      clearDiagram: () =>
        set({
          diagramId: null,
          processId: null,
          name: '',
          diagramType: 'bpmn',
          elements: [],
          flows: [],
          idef0: null,
          error: null,
        }),
    }),
    {
      name: 'bpm-diagram-store',
      version: 2,
      partialize: (state) => ({
        diagramId: state.diagramId,
        processId: state.processId,
        name: state.name,
      }),
      migrate: (persisted: unknown) => {
        const p = (persisted || {}) as Record<string, unknown>;
        return {
          diagramId: typeof p.diagramId === 'string' ? p.diagramId : null,
          processId: typeof p.processId === 'string' ? p.processId : null,
          name: typeof p.name === 'string' ? p.name : '',
        };
      },
    }
  )
);
