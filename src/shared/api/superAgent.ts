import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import type { OrchestrationModel } from './orchestration'

export interface AgentChat {
  id: string
  workspace: string
  title: string
}

export interface AgentSuggestion {
  label: string
  prompt: string
}

export interface AgentTurn {
  id: number
  message: string
  state: 'planning' | 'ready' | 'failed'
  reply: string | null
  runId: number | null
  error: string | null
  suggestions: AgentSuggestion[]
  delivery: { reply: string; suggestions: AgentSuggestion[] } | null
  deliveryAfter: number | null
  targetTaskId: number | null
}

export interface AgentMessage {
  chatId: string
  requestId: string
  workspace: string
  text: string
  model: OrchestrationModel
  targetTaskId?: number
}

export type AgentLiveReply = {
  chatId: string
  text: string
} & ({ kind: 'reply'; turnId: number } | { kind: 'delivery'; runId: number; revision: number })

export const listAgentChats = () => invoke<AgentChat[]>('super_agent_chats')

export const readAgentTurns = (chatId: string) =>
  invoke<AgentTurn[]>('super_agent_turns', { chatId })

export const sendAgentMessage = (message: AgentMessage) =>
  invoke<void>('super_agent_send', { message })

export const onAgentChatChanged = (callback: (id: string) => void) =>
  listen<string>('super-agent://chat-changed', ({ payload }) => callback(payload))

export const readAgentLiveReplies = (chatId: string) =>
  invoke<AgentLiveReply[]>('super_agent_live_replies', { chatId })

export const onAgentLiveReply = (callback: (reply: AgentLiveReply) => void) =>
  listen<AgentLiveReply>('super-agent://live-reply', ({ payload }) => callback(payload))
