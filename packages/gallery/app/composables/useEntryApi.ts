import { useEntryContext, entryRequestPath } from './useEntryContext'
export function communitySessionHeaders() {
  const token =
    typeof window !== 'undefined'
      ? sessionStorage.getItem('gallery-dev-session')
      : null
  return token ? { Authorization: 'Bearer ' + token } : undefined
}

function useCommunityTransport(area: 'console' | 'presentation') {
  const gallery = useGalleryPaths()
  const prefix = gallery.prefix.value
  return {
    scope: gallery.scoped ? prefix + '/api/' + area : '',
    changed: () => gallery.scoped && gallery.prefix.value !== prefix,
    path(request: string) {
      if (!gallery.scoped) return request
      if (!request.startsWith('/api/'))
        throw new Error('Invalid gallery API path')
      return prefix + '/api/' + area + '/' + request.slice(5)
    },
  }
}

/** Bind to the creating scope; delayed handlers must never target a different Site/account. */
export function useEntryApi(
  baseURL: string,
  area: 'console' | 'presentation' = 'presentation',
) {
  const transport = useCommunityTransport(area)
  const context = useEntryContext()
  // Scoped paths are dynamic; avoid instantiating Nitro's route matcher here.
  const fetcher = useRequestFetch() as (
    request: string,
    options: Record<string, unknown>,
  ) => Promise<unknown>
  const snapshot = context.value
  return (async (request: string, options?: Record<string, unknown>) => {
    if (transport.changed()) throw new Error('Gallery account changed')
    if (context.value?.scope !== snapshot?.scope)
      throw new Error('Site context changed; discard the previous request')
    return fetcher(transport.path(entryRequestPath(request, snapshot)), {
      ...(transport.scope ? { headers: communitySessionHeaders() } : {}),
      ...options,
      baseURL,
    })
  }) as typeof $fetch
}
/** Keep reactive fetch paths and hydration-cache keys inside the active entry scope. */
export function useEntryFetch(
  request: unknown,
  options: Record<string, unknown> | undefined,
  baseURL: string,
  area: 'console' | 'presentation' = 'presentation',
) {
  // A mounted consumer belongs to its creating Site, including while leaving.
  const transport = useCommunityTransport(area)
  const snapshot = useEntryContext().value
  const path = computed(() =>
    transport.path(
      entryRequestPath(String(toValue(request as string)), snapshot),
    ),
  )
  const key = computed(
    () =>
      `${snapshot?.scope ?? (transport.scope || 'self-hosted')}:fetch:${String(toValue(options?.key as string) ?? path.value)}`,
  )
  const fetcher = useFetch as (
    request: unknown,
    options: Record<string, unknown>,
  ) => unknown
  return fetcher(path, {
    ...(transport.scope ? { headers: communitySessionHeaders() } : {}),
    ...options,
    baseURL,
    key,
  })
}
