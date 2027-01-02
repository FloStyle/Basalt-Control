window.__ModuleLoader__.load({
  id: 'dsh-basalt-focus',
  factory: () => ({
    name: 'dsh-basalt-focus',
    inject: ['uiWorkspace', 'sessions', 'layout'],
    apply(ctx) {
      ctx.effect(() => {
        const controller = new AbortController()
        const signal = controller.signal
        const url = '/api/basalt-focus'
        const wait = delay => new Promise(resolve => setTimeout(resolve,delay))
        async function listen() {
          while (!signal.aborted) {
            try {
              const res = await fetch(url,{ signal, cache:'no-store' })
              if (!res.ok) throw Error()
              const {id,sessionId,expires} = await res.json()
              if (!sessionId || Date.now()>expires) continue
              if (!ctx.sessions.list.getSnapshot().byId[sessionId]) await ctx.sessions.refresh()
              if (signal.aborted) return
              // Supersede an in-flight restore of the last session on cold start.
              ctx.layout.beginNavigation()
              ctx.uiWorkspace.openSession(sessionId)
              await wait(100)
              if (ctx.uiWorkspace.selection.getSnapshot()?.sessionId !== sessionId) throw Error()
              await fetch(url, {
                signal, method: 'POST', headers: { 'content-type':'application/json' },
                body: JSON.stringify({id,sessionId})
              })
            } catch {
              if (!signal.aborted) await wait(1000)
            }
          }
        }
        void listen()
        return () => controller.abort()
      },'basalt-focus: select workspace session')
    }
  })
})
