export function useLibraryRefresh(
  refresh: () => Promise<unknown>,
  active: () => boolean = () => true,
) {
  const api = useConsoleApi()
  let revision: number | undefined
  let loading = false
  useIntervalFn(async () => {
    if (loading || document.hidden || !active()) return
    loading = true
    try {
      const current = await api<{ revision: number }>('/api/library/version')
      if (current.revision !== revision) {
        await refresh()
        revision = current.revision
      }
    } catch {
      // A later tick will retry after transient network failures.
    } finally {
      loading = false
    }
  }, 1000)
}
