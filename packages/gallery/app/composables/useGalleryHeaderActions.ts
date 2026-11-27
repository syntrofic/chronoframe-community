export function useGalleryHeaderActions() {
  const gallery = useGalleryPaths()
  const { user } = useUserSession()
  return {
    managePath: computed(() =>
      gallery.scoped
        ? user.value?.isAdmin
          ? gallery.path('/manage/')
          : undefined
        : '/dashboard',
    ),
  }
}
