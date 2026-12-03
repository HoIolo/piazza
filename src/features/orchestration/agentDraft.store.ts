import { create } from 'zustand'

type Target = { id: number; title: string }
type Draft = { text?: string; target?: Target | null; workspace?: string | null }

interface AgentDraftState {
  drafts: Record<string, Draft>
  update: (chatId: string, patch: Draft) => void
}

export const useAgentDraftStore = create<AgentDraftState>((set) => ({
  drafts: {},
  update: (chatId, patch) =>
    set((state) => {
      const draft = { ...state.drafts[chatId], ...patch }
      const drafts = { ...state.drafts }
      if (draft.text || draft.target) drafts[chatId] = draft
      else delete drafts[chatId]
      return { drafts }
    }),
}))
