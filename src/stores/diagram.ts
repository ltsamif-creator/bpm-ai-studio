import { create } from 'zustand';
import { persist, devtools } from 'zustand/middleware';

export interface DiagramElement {
  id: string;
  elementType: string;
  name: string;
  x: number;
  y: number;
  width: number;
  height: number;
  parentId?: string;
  properties: Record<string, unknown>;
}

export interface DiagramFlow {
  id: string;
  sourceId: string;
  targetId: string;
  flowType: 'sequenceFlow' | 'messageFlow';
  conditionExpression?: string;
  waypoints: Array<{ x: number; y: number }>;
}

export interface DiagramState {
  diagramId: string | null;
  processId: string | null;
  name: string;
  elements: DiagramElement[];
  flows: DiagramFlow[];
  pools: DiagramElement[];
  lanes: DiagramElement[];
  isLoading: boolean;
  error: string | null;

  setDiagram: (diagramId: string, processId: string, name: string, elements: DiagramElement[], flows: DiagramFlow[]) => void;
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
  devtools(
    persist(
      (set) => ({
        diagramId: null,
        processId: null,
        name: '',
        elements: [],
        flows: [],
        pools: [],
        lanes: [],
        isLoading: false,
        error: null,

        setDiagram: (diagramId, processId, name, elements, flows) => {
          const pools = elements.filter((e) => e.elementType === 'pool');
          const lanes = elements.filter((e) => e.elementType === 'lane');
          set({
            diagramId,
            processId,
            name,
            elements,
            flows,
            pools,
            lanes,
            error: null,
          });
        },

        addElement: (element) =>
          set((state) => {
            const elements = [...state.elements, element];
            const pools = elements.filter((e) => e.elementType === 'pool');
            const lanes = elements.filter((e) => e.elementType === 'lane');
            return { elements, pools, lanes };
          }),

        updateElement: (id, patch) =>
          set((state) => {
            const elements = state.elements.map((e) =>
              e.id === id ? { ...e, ...patch } : e
            );
            const pools = elements.filter((e) => e.elementType === 'pool');
            const lanes = elements.filter((e) => e.elementType === 'lane');
            return { elements, pools, lanes };
          }),

        deleteElement: (id) =>
          set((state) => {
            const elements = state.elements.filter((e) => e.id !== id);
            const flows = state.flows.filter(
              (f) => f.sourceId !== id && f.targetId !== id
            );
            const pools = elements.filter((e) => e.elementType === 'pool');
            const lanes = elements.filter((e) => e.elementType === 'lane');
            return { elements, flows, pools, lanes };
          }),

        addFlow: (flow) =>
          set((state) => ({ flows: [...state.flows, flow] })),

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
            elements: [],
            flows: [],
            pools: [],
            lanes: [],
            error: null,
          }),
      }),
      { name: 'bpm-diagram-store' }
    )
  )
);
