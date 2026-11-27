export function useConsolePaths() {
  const gallery = useGalleryPaths()
  return {
    scoped: gallery.scoped,
    path: (suffix = '') =>
      gallery.scoped
        ? gallery.path('/manage' + (suffix || '/'))
        : '/dashboard' + suffix,
  }
}
