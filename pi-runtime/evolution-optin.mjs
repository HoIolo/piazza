import { join } from 'node:path'
import { readJSON } from './evolution-storage.mjs'
import { pickWorkflow } from './evolution-workflow.mjs'

export function optedIn(settings) {
  return settings?.rsiEnabled === true && settings.memory?.enabled !== false
}

export function globalOptIn(agentDir) {
  return !!agentDir && optedIn(readJSON(join(agentDir, 'settings.json')))
}

// SettingsManager has already reloaded global preferences before this turn.
// No per-project setting or experiment environment variable can opt a user in.
export function gate(agentDir, manager) {
  return {
    before() {
      try { return optedIn(manager?.getGlobalSettings?.()) } catch { return false }
    },
    // Re-check after the turn in case the user opted out while it was running.
    after: () => globalOptIn(agentDir),
  }
}

export function matchWorkflow(catalog, query, now, session) {
  const stored = catalog?.workflows
  if (!Array.isArray(stored)) return
  const choices = stored.slice(0, 48).filter(x => x?.session && x.session !== session &&
    x.at >= now - 14 * 86400000 && x.at <= now)
  return pickWorkflow(choices, query)?.id
}
