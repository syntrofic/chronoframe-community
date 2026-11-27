export function useHomeView() {
  const { path } = useGalleryPaths()
  const preference = useSettingRef('app:homeView')
  const homeView = computed(() =>
    preference.value === 'albums' ? 'albums' : 'photos',
  )

  return {
    homeView,
    photoWallPath: computed(() =>
      path(homeView.value === 'albums' ? '/photos' : '/'),
    ),
    albumListPath: computed(() =>
      path(homeView.value === 'albums' ? '/' : '/albums'),
    ),
  }
}
