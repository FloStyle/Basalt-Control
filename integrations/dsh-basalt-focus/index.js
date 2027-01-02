// File handoff from the local launcher only. No listener or agent prompt.
import { randomUUID } from 'node:crypto'
import { homedir } from 'node:os'
import { isAbsolute, join } from 'node:path'
import { watch } from 'node:fs'
import { lstat, mkdir, readFile, realpath, rename, stat, writeFile } from 'node:fs/promises'

export const name = 'basalt-focus'
export const inject = [
  'sessionController', 'connection', 'agentDefaultModel', 'agents', 'attachments',
  'fileUploads', 'llm', 'remoteAccess', 'sessions', 'sessionProjections',
  'sessionQuery', 'typert', 'typertGateway', 'workspaceRegistry'
]

const choices = new Map([
  ['basalt', ['Qwen4-35B-A3B-NVFP4', 'xhigh']],
  ['basalt-256', ['Qwen4-35B-A3B-NVFP4', 'xhigh']],
  ['basalt-nano', ['nano', 'low']]
])

async function createSession(ctx, { cwd, provider, model, reasoningEffort }) {
  const match = choices.get(provider)
  if (!match || match[0] !== model || match[1] !== reasoningEffort)
    throw Error('Unsupported Basalt profile')
  if (typeof cwd !== 'string' || !isAbsolute(cwd) || /^[\\/]{2}/.test(cwd))
    throw Error('Choose a local absolute project directory')
  const dir = await realpath(cwd)
  if (!(await stat(dir)).isDirectory()) throw Error('Invalid project directory')
  const selection = { provider, model, reasoningEffort }
  await ctx.llm.resolveCallConfig(selection)
  const workspace = await ctx.workspaceRegistry.create(dir)
  const { sessionId } = await ctx.sessionController.create({ workspaceId: workspace.id })
  const agent = ctx.agents.get(sessionId)
  if (!agent) throw Error('The local session is unavailable')
  // sessionController.selectModel also persists a global default. Only switch
  // this freshly created session, retaining the configured 512K default.
  await agent.model.select(selection)
  return sessionId
}

export async function apply(ctx) {
  const dir = join(process.env.BASALT_DSH_HOME || join(homedir(), '.dsh'), 'basalt-control')
  const input = join(dir, 'request.json')
  const output = join(dir, 'reply.json')
  await mkdir(dir, { recursive: true })
  let last, pending, disposed = false
  let queue = Promise.resolve()
  const waiters = new Set()
  const notify = () => { for (const resolve of [...waiters]) resolve() }
  async function reply(value) {
    const tmp = join(dir, randomUUID()+'.tmp')
    await writeFile(tmp, JSON.stringify(value), { flag: 'wx', mode: 0o600 })
    await rename(tmp, output)
  }
  try { last = JSON.parse(await readFile(output,'utf8')).id } catch {}
  async function scan() {
    if (disposed) return
    const info = await lstat(input)
    if (!info.isFile() || info.size > 32768 || Math.abs(Date.now()-info.mtimeMs) > 90000) return
    const req = JSON.parse(await readFile(input,'utf8'))
    const id = req.id
    if (typeof id !== 'string' || !/^[a-zA-Z0-9_-]{8,80}$/.test(id) || id === last) return
    last = id
    pending = undefined
    try {
      const sessionId = await createSession(ctx,req)
      pending = { id, sessionId, expires: info.mtimeMs+90000 }
      notify()
    } catch (e) {
      // Do not surface internal provider configuration or keys.
      const error = /^(Unsupported Basalt profile|Choose a local absolute project directory|Invalid project directory|The local session is unavailable)$/.test(e?.message) ? e.message : 'DSH could not configure the local model or workspace. Check the Basalt provider and folder.'
      await reply({ id, ok: false, error })
    }
  }
  function enqueue() {
    queue = queue.then(scan).catch(e => {
      if (e?.code !== 'ENOENT') ctx.logger.warn('Basalt Control handoff could not read or write the local request.')
    })
  }
  ctx.effect(() => {
    const watcher = watch(dir, { persistent: false }, (_,file) => {
      if (!file || file === 'request.json') enqueue()
    })
    watcher.on('error', () => ctx.logger.warn('Basalt Control handoff watch stopped.'))
    enqueue()
    return () => { disposed = true; watcher.close(); notify() }
  }, 'basalt-focus: local request file')

  ctx.effect(() => ctx.connection.fetch.register({
    path: '/api/basalt-focus', methods: ['GET','POST'], requestBody: 'buffered',
    async fetch(request) {
      const respond = data => Response.json(data, { headers: { 'cache-control': 'no-store' } })
      if (pending && Date.now() > pending.expires) pending = undefined
      if (request.method === 'POST') {
        const {id,sessionId} = await request.json()
        if (!pending || pending.id !== id || pending.sessionId !== sessionId) return respond({ok:false})
        await reply({id,sessionId,ok:true})
        if (pending?.id === id) pending = undefined
        return respond({ok:true})
      }
      if (!pending && !disposed && !request.signal.aborted) {
        await new Promise(resolve => {
          const done = () => {
            clearTimeout(timer)
            request.signal.removeEventListener('abort', done)
            waiters.delete(done)
            resolve()
          }
          const timer = setTimeout(done,15000)
          waiters.add(done)
          request.signal.addEventListener('abort',done,{once:true})
        })
      }
      return respond(pending ?? {})
    }
  }), 'basalt-focus: authenticated UI handoff')
}
