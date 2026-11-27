/** The self-hosted gallery stays at /; hosted galleries live below an account. */
export function useGalleryPaths() {
  const route = useRoute()
  const scoped = useRuntimeConfig().public.gallery.accountPaths === true
  const prefix = computed(() =>
    scoped && typeof route.params.user === 'string'
      ? '/' + encodeURIComponent(route.params.user)
      : '',
  )

  return {
    scoped,
    prefix,
    path: (suffix = '/') => prefix.value + suffix,
    photo: (id: string) =>
      prefix.value + (scoped ? '/photos/' : '/') + encodeURIComponent(id),
  }
}
