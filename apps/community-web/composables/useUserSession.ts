import type { Session } from './useGallery'

/** Connect the shared gallery components to Casdoor's application session. */
export function useUserSession() {
  const state = useState<Session | null>('community-user-session', () => null)
  const requestFetch = useRequestFetch()
  const route = useRoute()
  const { headers } = useGallery()

  const fetch = async () => {
    state.value = await requestFetch<Session>('/api/auth/session', {
      headers: headers(),
    })
  }
  const clear = async () => {
    await $fetch('/api/auth/logout', { method: 'POST', headers: headers() })
    if (import.meta.client) sessionStorage.removeItem('gallery-dev-session')
    state.value = null
    await navigateTo('/')
  }
  const user = computed(() =>
    state.value?.id
      ? {
          username: state.value.username,
          avatar: null,
          isAdmin:
            state.value.username !== null &&
            String(route.params.user ?? '').toLowerCase() ===
              state.value.username,
        }
      : null,
  )

  return {
    state,
    user,
    loggedIn: computed(() => Boolean(user.value)),
    ready: computed(() => state.value !== null),
    fetch,
    clear,
  }
}
