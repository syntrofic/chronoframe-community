<script setup lang="ts">
import { type AccountGallery, presentPhoto } from './utils/presentation'
import { communitySettings } from './utils/settings'
import { clearImageLoaderCache } from '#gallery/libs/image-loader-manager'
import type { Photo } from '@chronoframe/contracts/resources'

useResponseHeader('Cache-Control').value = 'private, no-store'

useGalleryLocale()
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
const mapStyle = useRuntimeConfig().public.gallery.mapStyle
const settings = useSettingsStore()
settings.isInitialized = true

const appTitle = useSettingRef('app:title')
useHead({
  titleTemplate: (title) => `${title ? title + ' | ' : ''}${appTitle.value}`,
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

watchEffect(() => {
  settings.data = communitySettings(
    user.value,
    mapStyle,
    gallery.value?.profile,
  )
})

watch(
  () => [state.value?.id, state.value?.initialized, route.path] as const,
  ([id, initialized, path]) => {
    if (id && initialized === false && path !== '/onboarding')
      navigateTo('/onboarding', { replace: true })
  },
  { immediate: true },
)

const origin = useRequestURL().origin
const share = computed(() => {
  if (
    !route.meta.accountGallery ||
    gallery.value?.username !== user.value.toLowerCase()
  )
    return
  const albums = gallery.value.albums.filter((album) => album.shared)
  const albumId = route.params.albumId
  const album = albums.find(
    (album) => (album.text.published?.slug || album.id) === albumId,
  )?.text.published
  const visibleIds = new Set(
    album?.photo_ids ??
      albums.flatMap((a) => a.text.published?.photo_ids ?? []),
  )
  const requestedId =
    route.params.slug ?? (album ? route.query.photo : undefined)
  const canShareImage = !albumId || Boolean(album)
  const photo =
    canShareImage && visibleIds.has(String(requestedId))
      ? gallery.value.photos.find((p) => p.ready && p.id === requestedId)
      : undefined
  const coverId =
    photo?.id ??
    (!requestedId && canShareImage
      ? visibleIds.values().next().value
      : undefined)
  const cover = gallery.value.photos.find(
    (p) => p.ready && p.thumbnail_ready && p.id === coverId,
  )
  const url = new URL(
    route.name === 'account-photos'
      ? '/' + encodeURIComponent(user.value) + '/'
      : route.path,
    origin,
  )
  if (album && photo) url.searchParams.set('photo', photo.id)
  const text = photo?.text.published ?? album
  const image = cover
    ? new URL(
        '/' +
          encodeURIComponent(user.value) +
          '/api/gallery/photos/' +
          cover.id +
          '?variant=thumbnail',
        origin,
      ).href
    : undefined
  return {
    url: url.href,
    title: text?.title || gallery.value.username,
    description: text?.description || undefined,
    image,
  }
})
useHead(() => ({
  link: share.value ? [{ rel: 'canonical', href: share.value.url }] : [],
}))
useSeoMeta({
  ogSiteName: () => (share.value ? user.value : undefined),
  ogTitle: () => share.value?.title,
  ogType: () =>
    share.value ? (route.params.slug ? 'article' : 'website') : undefined,
  ogDescription: () => share.value?.description,
  ogUrl: () => share.value?.url,
  ogImage: () => share.value?.image,
  twitterCard: () => (share.value?.image ? 'summary_large_image' : undefined),
})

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
watch([user, () => state.value?.id], () => {
  viewer.closeViewer()
  viewer.clearReturnRoute()
  viewer.scopedPhotos = null
  if (import.meta.client) clearImageLoaderCache()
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
      <NuxtLayout
        v-else
        :key="user"
      >
        <NuxtPage
          :page-key="(r) => String(r.name) + String(r.params.user ?? '')"
        />
      </NuxtLayout>
      <ClientOnly>
        <AdminTours
          v-if="user && state?.username === user.toLowerCase()"
          :key="user"
        />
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
