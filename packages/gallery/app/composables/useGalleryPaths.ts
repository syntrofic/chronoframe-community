/** The self-hosted gallery stays at /; hosted galleries live below an account. */
export function useGalleryPaths() {
  const route = useRoute()
  const context = useEntryContext()
  const scoped = useRuntimeConfig().public.gallery.accountPaths === true
  const prefix = computed(() =>
    scoped && typeof route.params.user === 'string'
      ? '/' + encodeURIComponent(route.params.user)
      : '',
  )

  return {
    scoped,
    prefix,
    get stateScope() {
      return scoped
        ? prefix.value.toLowerCase()
        : (context.value?.scope ?? 'self-hosted')
    },
    path: (suffix = '/') => prefix.value + suffix,
    photo: (id: string) =>
      prefix.value + (scoped ? '/photos/' : '/') + encodeURIComponent(id),
  }
}
