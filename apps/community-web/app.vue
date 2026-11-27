<script setup lang="ts">
import { type AccountGallery, presentPhoto } from './utils/presentation'
import type { Photo } from '@chronoframe/contracts/resources'

useResponseHeader('Cache-Control').value = 'private, no-store'

const route = useRoute()
const { headers } = useGallery()
const { state, fetch: fetchSession } = useUserSession()
const requestFetch = useRequestFetch()
try {
  await fetchSession()
} catch {
  state.value = null
}

const user = computed(() =>
  typeof route.params.user === 'string' ? route.params.user : '',
)
const settings = useSettingsStore()
settings.isInitialized = true
watchEffect(() => {
  settings.data = {
    app: {
      reactionsEnabled: false,
      title: user.value || 'ChronoFrame',
      homeView: 'photos',
    },
    map: { provider: 'maplibre' },
    system: { 'upload.maxFileSize': 20 },
  }
})

const {
  data: gallery,
  status,
  error,
  refresh,
} = await useAsyncData(
  () => 'community-gallery:' + user.value,
  () =>
    user.value && !route.meta.accountConsole
      ? requestFetch<AccountGallery>(
          '/' + encodeURIComponent(user.value) + '/api/gallery',
          { headers: headers() },
        )
      : Promise.resolve(null),
  { default: () => null, watch: [() => Boolean(route.meta.accountConsole)] },
)

const isOwnerConsole = computed(() =>
  Boolean(
    route.meta.accountConsole &&
    user.value &&
    state.value?.username === user.value.toLowerCase(),
  ),
)
const consoleLibrary = await useAsyncData(
  () => 'community-console:' + user.value,
  () =>
    isOwnerConsole.value
      ? requestFetch<{
          photos: Photo[]
          quota: { used: number; limit: number }
        }>('/' + encodeURIComponent(user.value) + '/api/console/library', {
          headers: headers(),
        })
      : Promise.resolve(null),
  { default: () => null, watch: [isOwnerConsole] },
)
const providerPhotos = computed(() =>
  isOwnerConsole.value
    ? (consoleLibrary.data.value?.photos ?? [])
    : photos.value,
)
const providerStatus = computed(() =>
  isOwnerConsole.value ? consoleLibrary.status.value : status.value,
)
const refreshProvider = () =>
  isOwnerConsole.value ? consoleLibrary.refresh() : refresh()
provide(
  'communityPhotoQuota',
  computed(() =>
    isOwnerConsole.value ? consoleLibrary.data.value?.quota : undefined,
  ),
)

const photos = computed(() =>
  gallery.value?.username === user.value.toLowerCase()
    ? gallery.value.photos.map((photo) =>
        presentPhoto(
          photo,
          '/' + encodeURIComponent(user.value) + '/api/gallery/photos',
        ),
      )
    : [],
)
const {
  viewerPhotos,
  currentPhotoIndex,
  isViewerOpen,
  handleClose,
  handleIndexChange,
} = useGalleryViewer(photos)
const viewer = useViewerState()
watch(user, () => {
  viewer.closeViewer()
  viewer.clearReturnRoute()
})
provide(
  'photosFiltering',
  reactive({
    activeFilters: {
      tags: [],
      cameras: [],
      lenses: [],
      cities: [],
      ratings: [],
    },
  }),
)

const galleryError = computed(() => route.meta.accountGallery && error.value)
</script>

<template>
  <UApp>
    <NuxtLoadingIndicator />
    <PhotosProvider
      :photos="providerPhotos"
      :status="providerStatus"
      :refresh="refreshProvider"
    >
      <UContainer
        v-if="galleryError"
        class="py-20"
      >
        <UAlert
          color="neutral"
          variant="soft"
          icon="tabler:photo-off"
          title="这个个人图库暂不可访问。"
        />
        <UButton
          to="/"
          variant="ghost"
          class="mt-3"
          >返回站点</UButton
        >
      </UContainer>
      <NuxtLayout v-else>
        <NuxtPage
          :page-key="(r) => String(r.name) + String(r.params.user ?? '')"
        />
      </NuxtLayout>
      <ClientOnly>
        <PhotoViewer
          :photos="viewerPhotos"
          :current-index="currentPhotoIndex"
          :is-open="isViewerOpen"
          @close="handleClose"
          @index-change="handleIndexChange"
        />
      </ClientOnly>
    </PhotosProvider>
  </UApp>
</template>
