import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

export type OrchestrationOrigin =
  { kind: 'conversation'; sessionId: string } | { kind: 'workspace'; path: string }
export type OrchestrationModel = { provider: string; id: string }
export type OrchestrationTaskInput = {
  title: string
  instruction: string
  access: 'readOnly' | 'workspaceCopy'
}

export interface OrchestrationDraft {
  requestId: string
  origin: OrchestrationOrigin
  workspace: string
  goal: string
  model: OrchestrationModel
  tasks: OrchestrationTaskInput[]
}

export type OrchestrationTaskStatus =
  | 'draft'
  | 'queued'
  | 'running'
  | 'cancelling'
  | 'succeeded'
  | 'failed'
  | 'cancelled'
  | 'interrupted'

export interface OrchestrationCheck {
  label: string
  status: 'passed' | 'failed' | 'unavailable'
  detail: string
  execution?: 'local' | 'container'
}

export interface OrchestrationChanges {
  files: string[]
  checks: OrchestrationCheck[]
}

export interface OrchestrationReport {
  text: string
  sessionPath: string | null
  changes?: OrchestrationChanges
}

export type OrchestrationOutcome =
  | { kind: 'succeeded' | 'needsReview'; report: OrchestrationReport }
  | { kind: 'failed'; error: string }
  | { kind: 'cancelled' }
  | { kind: 'interrupted' }

export interface OrchestrationRun {
  id: number
  revision: number
  origin: OrchestrationOrigin
  workspace: string
  goal: string
  model: OrchestrationModel
  tasks: {
    id: number
    input: OrchestrationTaskInput
    status: OrchestrationTaskStatus
    attempt: number
    startedAt: number | null
    finishedAt: number | null
    outcome: OrchestrationOutcome | null
  }[]
}

export function createOrchestration(draft: OrchestrationDraft): Promise<OrchestrationRun> {
  return invoke('orchestration_create', { draft })
}

export function listOrchestrations(origin?: OrchestrationOrigin): Promise<number[]> {
  return invoke('orchestration_list', { origin: origin ?? null })
}

export function readOrchestration(runId: number): Promise<OrchestrationRun> {
  return invoke('orchestration_read', { runId })
}

export function hasActiveOrchestrationTasks(): Promise<boolean> {
  return invoke('orchestration_has_active_tasks')
}

export function approveOrchestration(runId: number): Promise<OrchestrationRun> {
  return invoke('orchestration_approve', { runId })
}

export function cancelOrchestrationTask(runId: number, taskId: number): Promise<OrchestrationRun> {
  return invoke('orchestration_cancel', { runId, taskId })
}

export function retryOrchestrationTask(
  runId: number,
  taskId: number,
  attempt: number,
): Promise<OrchestrationRun> {
  return invoke('orchestration_retry', { runId, taskId, attempt })
}

export function onOrchestrationChanged(callback: (runId: number) => void) {
  return listen<number>('orchestration://changed', ({ payload }) => callback(payload))
}

export function readOrchestrationPatch(runId: number, taskId: number, attempt: number) {
  return invoke<string>('orchestration_patch', { runId, taskId, attempt })
}

export function approveOrchestrationLocalTest(runId: number, taskId: number, attempt: number) {
  return invoke<OrchestrationRun>('orchestration_approve_local_test', { runId, taskId, attempt })
}
