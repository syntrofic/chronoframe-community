<script lang="ts" setup>
const consoleApi = useConsoleApi()
const consolePaths = useConsolePaths()
const gallery = useGalleryPaths()

import type { Album, Photo } from '@chronoframe/contracts/resources'
import { isValidAlbumSlug } from '@chronoframe/contracts/album-slug'
import type { FormSubmitEvent, FormError } from '@nuxt/ui'
import {
  ALBUM_PASSWORD_MAX_LENGTH,
  ALBUM_PASSWORD_MIN_LENGTH,
  isValidAlbumPasswordLength,
} from '@chronoframe/gallery/shared/utils/album'
import { albumPagePath } from '@chronoframe/gallery/shared/utils/albumPath'
import { resolveUploadContentType } from '@chronoframe/contracts/upload'
import {
  UploadQueueStatus,
  isActiveUploadStatus,
} from '@chronoframe/gallery/shared/utils/upload-status'
import { useCommunityPhotoUpload } from '../../composables/useCommunityPhotoUpload'
import {
  reviewColor,
  textReviewLabel,
  type ConsolePhoto,
  type TextReviewState,
} from '../../utils/communityReview'

definePageMeta({
  layout: 'dashboard',
})

useHead({
  title: () => $t('title.albums'),
})

interface AlbumItem extends Omit<Album, 'id'> {
  id: Album['id'] | string
  community?: {
    textState: TextReviewState
    reason?: string
    draft?: { title: string; description: string }
  }
  slug?: string
  publishedSlug?: string
  photoCount?: number
  photoIds?: string[]
  coverPhoto?: Photo | null
}

interface AlbumFormState {
  title: string
  slug: string
  description: string
  isHidden: boolean
  password: string
  passwordEnabled: boolean
}

const locationLabel = useLocationLabel()

const { data: currentStorageProvider } = await useConsoleFetch<{
  namespace: string
  key: string
  value: SettingValue
}>('/api/system/settings/storage/provider', { immediate: !consolePaths.scoped })
const { data: availableStorage } = await useConsoleFetch<
  SettingStorageProvider[]
>('/api/system/settings/storage-config', { immediate: !consolePaths.scoped })

const isCurrentStorageNonLocal = computed(() => {
  const provider = availableStorage.value?.find(
    (item) => item.id === currentStorageProvider.value?.value,
  )
  return Boolean(provider && provider.provider !== 'local')
})

const { photos: libraryPhotos, refresh: refreshPhotos } = usePhotos()
const albums = ref<AlbumItem[]>([])
const isLoadingAlbums = ref(false)
const allPhotos = computed(() =>
  consolePaths.scoped
    ? libraryPhotos.value.filter(
        (photo: ConsolePhoto) =>
          !['failed', 'deleting'].includes(photo.community?.imageState || ''),
      )
    : libraryPhotos.value,
)
const albumRows = computed(() => {
  const byId = new Map(allPhotos.value.map((photo) => [photo.id, photo]))
  return albums.value.map((album) => ({
    ...album,
    photoCount: album.photoIds?.length ?? 0,
    coverPhoto: byId.get(album.coverPhotoId || album.photoIds?.[0] || ''),
  }))
})

const isAlbumSlideoverOpen = ref(false)
const isDeleteConfirmOpen = ref(false)
const isPhotoSelectorOpen = ref(false)

const currentAlbum = ref<AlbumItem | null>(null)
const initialSlug = ref('')

const formData = reactive<AlbumFormState>({
  title: '',
  slug: '',
  description: '',
  isHidden: false,
  password: '',
  passwordEnabled: false,
})

const formRef = ref()
const isSubmittingForm = ref(false)

const selectedPhotoIds = ref<string[]>([])
const coverPhotoId = ref('')

const draftSelectedPhotoIds = ref<string[]>([])
const draftCoverPhotoId = ref('')
const {
  filteredPhotos: unifiedFilteredPhotos,
  selectedCounts,
  hasActiveFilters,
  clearAllFilters,
} = usePhotoFilters()

const isSelectorFilterOpen = ref(false)
const selectorUpload = useCommunityPhotoUpload(6)
const selectorFileInput = ref<HTMLInputElement | null>(null)
const isSelectorDragOver = ref(false)
const selectorUploadMaxSizeMB = computed(() => {
  const value = getSetting('system:upload.maxFileSize')
  return typeof value === 'number' ? value : 20
})
const selectorUploadItems = computed(() =>
  Array.from(selectorUpload.uploadingFiles.value.values()).slice(-4).reverse(),
)
const selectorUploadActive = computed(
  () =>
    selectorUploadItems.value.length > 0 &&
    Array.from(selectorUpload.uploadingFiles.value.values()).some((item) =>
      isActiveUploadStatus(item.status),
    ),
)

function selectorUploadStatus(item: { status: UploadQueueStatus }) {
  return (
    {
      [UploadQueueStatus.Waiting]: '等待上传',
      [UploadQueueStatus.Preparing]: '准备中',
      [UploadQueueStatus.Uploading]: '上传中',
      [UploadQueueStatus.Finalizing]: '收尾中',
      [UploadQueueStatus.Processing]: '处理与审核中',
      [UploadQueueStatus.Completed]: '已完成',
      [UploadQueueStatus.Error]: '失败',
      [UploadQueueStatus.Skipped]: '已跳过',
      [UploadQueueStatus.Blocked]: '已阻止',
    }[item.status] || '处理中'
  )
}

function openSelectorFilePicker() {
  selectorFileInput.value?.click()
}

function addUploadedPhotoToDraft(photoId: string) {
  if (!draftSelectedPhotoIds.value.includes(photoId))
    draftSelectedPhotoIds.value.push(photoId)
}

function enqueueSelectorFiles(files: File[]) {
  if (!files.length) return
  const maxSize = selectorUploadMaxSizeMB.value * 1_000_000
  const valid: File[] = []
  let skipped = 0
  for (const file of files) {
    if (
      resolveUploadContentType(file.name, file.type).startsWith('image/') &&
      file.size <= maxSize
    )
      valid.push(file)
    else skipped += 1
  }
  if (skipped)
    useToast().add({
      title: '部分文件未加入上传',
      description: `已跳过 ${skipped} 个格式不支持或超过 ${selectorUploadMaxSizeMB.value} MB 的文件。`,
      color: 'warning',
    })
  if (!valid.length) return
  void selectorUpload.enqueue(valid, undefined, addUploadedPhotoToDraft)
}

function handleSelectorFiles(event: Event) {
  const input = event.target as HTMLInputElement
  const files = Array.from(input.files || [])
  input.value = ''
  enqueueSelectorFiles(files)
}

function handleSelectorDrop(event: DragEvent) {
  isSelectorDragOver.value = false
  enqueueSelectorFiles(Array.from(event.dataTransfer?.files || []))
}

function selectorThumb(photo?: Photo | null) {
  return photo?.thumbnailUrl || '/thumbnail-pending.svg'
}

function selectorPhotoProcessing(photo: Photo) {
  return !photo.thumbnailUrl || photo.thumbnailUrl === '/thumbnail-pending.svg'
}

function selectorPhotoStatusLabel(photo: Photo) {
  if (!selectorPhotoProcessing(photo)) return ''
  const review = (photo as ConsolePhoto).community
  if (
    review &&
    (review.imageState === 'rejected' ||
      review.imageState === 'failed' ||
      review.textState === 'rejected')
  )
    return '暂不可用'
  return '处理与审核中'
}

const totalSelectedFilters = computed(() => {
  return Object.values(selectedCounts.value).reduce(
    (total, count) => total + count,
    0,
  )
})

const validateForm = (state: any): FormError[] => {
  const errors: FormError[] = []
  if (!state.title?.trim()) {
    errors.push({
      name: 'title',
      message: $t('dashboard.albums.form.titleRequired'),
    })
  }
  if (state.slug?.trim() && !isValidAlbumSlug(state.slug.trim())) {
    errors.push({
      name: 'slug',
      message: $t('dashboard.albums.form.slugInvalid'),
    })
  }
  if (state.passwordEnabled) {
    if (!state.password) {
      if (!currentAlbum.value?.hasPassword) {
        errors.push({
          name: 'password',
          message: $t('dashboard.albums.form.passwordRequired'),
        })
      }
    } else if (!isValidAlbumPasswordLength(state.password)) {
      if (state.password.length < ALBUM_PASSWORD_MIN_LENGTH) {
        errors.push({
          name: 'password',
          message: $t('dashboard.albums.form.passwordTooShort', {
            min: ALBUM_PASSWORD_MIN_LENGTH,
          }),
        })
      } else {
        errors.push({
          name: 'password',
          message: $t('dashboard.albums.form.passwordTooLong', {
            max: ALBUM_PASSWORD_MAX_LENGTH,
          }),
        })
      }
    }
  }
  return errors
}

const loadAlbums = async () => {
  isLoadingAlbums.value = true
  try {
    const response = await consoleApi('/api/albums')
    albums.value = response as AlbumItem[]
  } catch (error) {
    console.error('Failed to load albums:', error)
    useToast().add({
      title: $t('dashboard.albums.messages.loadError'),
      color: 'error',
    })
  } finally {
    isLoadingAlbums.value = false
  }
}

const openCreateSlideover = () => {
  currentAlbum.value = null
  initialSlug.value = ''
  formData.title = ''
  formData.slug = ''
  formData.description = ''
  formData.isHidden = consolePaths.scoped
  formData.password = ''
  formData.passwordEnabled = false
  selectedPhotoIds.value = []
  coverPhotoId.value = ''
  formRef.value?.clear()
  isAlbumSlideoverOpen.value = true
}

const openEditSlideover = async (album: AlbumItem) => {
  currentAlbum.value = album
  formData.title = album.community?.draft?.title ?? album.title
  formData.slug = album.slug ?? ''
  initialSlug.value = formData.slug
  formData.description =
    album.community?.draft?.description ?? album.description ?? ''
  formData.isHidden = album.isHidden || false
  formData.password = ''
  formData.passwordEnabled = Boolean(album.hasPassword)
  selectedPhotoIds.value = []
  coverPhotoId.value = album.coverPhotoId || ''
  formRef.value?.clear()
  try {
    const albumDetail = (await consoleApi(`/api/albums/${album.id}`)) as any
    formData.slug = typeof albumDetail.slug === 'string' ? albumDetail.slug : ''
    initialSlug.value = formData.slug
    selectedPhotoIds.value = (albumDetail.photos || []).map((p: Photo) => p.id)
  } catch (error) {
    console.error('Failed to load album details:', error)
    useToast().add({
      title: $t('dashboard.albums.messages.loadDetailError'),
      color: 'error',
    })
  }
  isAlbumSlideoverOpen.value = true
}

const openDeleteConfirm = (album: AlbumItem) => {
  currentAlbum.value = album
  isDeleteConfirmOpen.value = true
}

const onFormSubmit = async (event: FormSubmitEvent<AlbumFormState>) => {
  isSubmittingForm.value = true
  try {
    if (currentAlbum.value) {
      await consoleApi(`/api/albums/${currentAlbum.value.id}`, {
        method: 'PUT',
        body: {
          title: event.data.title,
          ...(consolePaths.scoped || event.data.slug !== initialSlug.value
            ? { slug: event.data.slug }
            : {}),
          description: event.data.description || undefined,
          coverPhotoId: coverPhotoId.value || undefined,
          photoIds: selectedPhotoIds.value,
          isHidden: event.data.isHidden,
          password: event.data.passwordEnabled
            ? event.data.password || undefined
            : '',
        },
      })

      useToast().add({
        title: consolePaths.scoped
          ? '相册内容已提交审核'
          : $t('dashboard.albums.messages.updateSuccess'),
        color: 'success',
      })

      isAlbumSlideoverOpen.value = false
    } else {
      await consoleApi('/api/albums', {
        method: 'POST',
        body: {
          title: event.data.title,
          slug: event.data.slug,
          description: event.data.description || undefined,
          coverPhotoId: coverPhotoId.value || undefined,
          photoIds: selectedPhotoIds.value,
          isHidden: event.data.isHidden,
          password: event.data.passwordEnabled
            ? event.data.password
            : undefined,
        },
      })

      useToast().add({
        title: consolePaths.scoped
          ? '相册已提交审核'
          : $t('dashboard.albums.messages.createSuccess'),
        color: 'success',
      })

      isAlbumSlideoverOpen.value = false
    }

    await loadAlbums()
  } catch (error) {
    const status =
      (error as { statusCode?: number; status?: number })?.statusCode ??
      (error as { status?: number })?.status
    const message =
      (error as { statusMessage?: string; message?: string })?.statusMessage ??
      (error as { message?: string })?.message ??
      ''
    if (status === 409 || (status === 400 && /slug/i.test(message))) {
      formRef.value?.setErrors([
        {
          name: 'slug',
          message: $t(
            status === 409
              ? 'dashboard.albums.form.slugConflict'
              : 'dashboard.albums.form.slugInvalid',
          ),
        },
      ])
      return
    }
    console.error('Failed to save album:', error)
    useToast().add({
      title: currentAlbum.value
        ? $t('dashboard.albums.messages.updateError')
        : $t('dashboard.albums.messages.createError'),
      color: 'error',
    })
  } finally {
    isSubmittingForm.value = false
  }
}

const deleteAlbum = async () => {
  if (!currentAlbum.value) return

  try {
    await consoleApi(`/api/albums/${currentAlbum.value.id}`, {
      method: 'DELETE',
    })

    useToast().add({
      title: $t('dashboard.albums.messages.deleteSuccess'),
      color: 'success',
    })

    isDeleteConfirmOpen.value = false
    await loadAlbums()
  } catch (error) {
    console.error('Failed to delete album:', error)
    useToast().add({
      title: $t('dashboard.albums.messages.deleteError'),
      color: 'error',
    })
  }
}

// Move an album one step up (-1) or down (+1) and persist the new order.
// Optimistic update: revert and toast on failure. Only one reorder request
// runs at a time so a failed revert cannot clobber a later move.
const isReorderingAlbums = ref(false)
const moveAlbum = async (index: number, direction: -1 | 1) => {
  if (isReorderingAlbums.value) return
  const target = index + direction
  if (target < 0 || target >= albums.value.length) return
  isReorderingAlbums.value = true

  const previous = albums.value
  const next = [...albums.value]
  ;[next[index], next[target]] = [next[target]!, next[index]!]
  albums.value = next

  try {
    await consoleApi('/api/albums/reorder', {
      method: 'PUT',
      body: { albumIds: next.map((album) => album.id) },
    })
  } catch (error) {
    console.error('Failed to reorder albums:', error)
    albums.value = previous
    useToast().add({
      title: $t('dashboard.albums.messages.reorderError'),
      color: 'error',
    })
  } finally {
    isReorderingAlbums.value = false
  }
}

// Move a selected photo one step up (-1) or down (+1) within the album.
// Persisted on save via PUT /api/albums/:id (order = selectedPhotoIds order).
const movePhoto = (index: number, direction: -1 | 1) => {
  const target = index + direction
  if (target < 0 || target >= selectedPhotoIds.value.length) return

  const next = [...selectedPhotoIds.value]
  ;[next[index], next[target]] = [next[target]!, next[index]!]
  selectedPhotoIds.value = next
}

const togglePhotoSelection = (photoId: string) => {
  const index = selectedPhotoIds.value.indexOf(photoId)
  if (index > -1) {
    selectedPhotoIds.value.splice(index, 1)
    if (coverPhotoId.value === photoId) {
      coverPhotoId.value = ''
    }
  } else {
    selectedPhotoIds.value.push(photoId)
  }
}

const selectorRangeSelection = useShiftRangeSelection()

watch(
  () => draftSelectedPhotoIds.value.length === 0,
  (isEmpty) => {
    if (isEmpty) selectorRangeSelection.resetAnchor()
  },
)

const openPhotoSelector = () => {
  draftSelectedPhotoIds.value = [...selectedPhotoIds.value]
  draftCoverPhotoId.value =
    coverPhotoId.value && selectedPhotoIds.value.includes(coverPhotoId.value)
      ? coverPhotoId.value
      : ''
  isSelectorFilterOpen.value = false
  selectorRangeSelection.resetAnchor()
  isPhotoSelectorOpen.value = true
}

const closePhotoSelector = () => {
  isSelectorFilterOpen.value = false
  isPhotoSelectorOpen.value = false
}

const confirmPhotoSelection = () => {
  selectedPhotoIds.value = [...draftSelectedPhotoIds.value]
  coverPhotoId.value = draftSelectedPhotoIds.value.includes(
    draftCoverPhotoId.value,
  )
    ? draftCoverPhotoId.value
    : ''
  isPhotoSelectorOpen.value = false
}

const toggleDraftPhotoSelection = (photoId: string, event: MouseEvent) => {
  const shouldSelect = !draftSelectedPhotoIds.value.includes(photoId)
  const rangeIds = selectorRangeSelection.getRangeIds(
    selectorFilteredPhotos.value.map((photo) => photo.id),
    photoId,
    event.shiftKey,
  )

  if (shouldSelect) {
    const selected = new Set(draftSelectedPhotoIds.value)
    for (const id of rangeIds) {
      if (!selected.has(id)) {
        draftSelectedPhotoIds.value.push(id)
      }
    }
    return
  }

  const removed = new Set(rangeIds)
  draftSelectedPhotoIds.value = draftSelectedPhotoIds.value.filter(
    (id) => !removed.has(id),
  )
  if (removed.has(draftCoverPhotoId.value)) {
    draftCoverPhotoId.value = ''
  }
}

const setDraftCoverPhoto = (photoId: string) => {
  if (!draftSelectedPhotoIds.value.includes(photoId)) {
    draftSelectedPhotoIds.value.push(photoId)
  }
  draftCoverPhotoId.value = photoId
}

const getDraftPhotoOrder = (photoId: string) => {
  const index = draftSelectedPhotoIds.value.indexOf(photoId)
  return index >= 0 ? index + 1 : null
}

const areAllFilteredPhotosSelected = computed(() => {
  return (
    selectorFilteredPhotos.value.length > 0 &&
    selectorFilteredPhotos.value.every((photo) =>
      draftSelectedPhotoIds.value.includes(photo.id),
    )
  )
})

const areSomeFilteredPhotosSelected = computed(() => {
  const selectedInFiltered = selectorFilteredPhotos.value.filter((photo) =>
    draftSelectedPhotoIds.value.includes(photo.id),
  ).length
  return (
    selectedInFiltered > 0 &&
    selectedInFiltered < selectorFilteredPhotos.value.length
  )
})

const toggleAllFilteredPhotos = () => {
  if (areAllFilteredPhotosSelected.value) {
    draftSelectedPhotoIds.value = draftSelectedPhotoIds.value.filter(
      (id) => !selectorFilteredPhotos.value.some((photo) => photo.id === id),
    )
    if (
      draftCoverPhotoId.value &&
      !draftSelectedPhotoIds.value.includes(draftCoverPhotoId.value)
    ) {
      draftCoverPhotoId.value = ''
    }
    return
  }

  const merged = new Set(draftSelectedPhotoIds.value)
  for (const photo of selectorFilteredPhotos.value) {
    merged.add(photo.id)
  }
  draftSelectedPhotoIds.value = [...merged]
}

const selectorFilteredPhotos = computed(() => {
  if (allPhotos.value.length === 0) return []

  const ids = new Set(allPhotos.value.map((photo) => photo.id))
  return unifiedFilteredPhotos.value.filter((photo) => ids.has(photo.id))
})

const selectedPhotoObjects = computed(() => {
  return draftSelectedPhotoIds.value
    .map((id) => allPhotos.value.find((photo) => photo.id === id))
    .filter((photo): photo is Photo => Boolean(photo))
})

const effectiveDraftCoverPhotoId = computed(() =>
  draftSelectedPhotoIds.value.includes(draftCoverPhotoId.value)
    ? draftCoverPhotoId.value
    : draftSelectedPhotoIds.value[0] || '',
)

onMounted(loadAlbums)
if (consolePaths.scoped) {
  useLibraryRefresh(
    () => Promise.all([refreshPhotos(), loadAlbums()]),
    () => !isReorderingAlbums.value && !isLoadingAlbums.value,
  )
}

const dayjs = useDayjs()

const slideoverTitle = computed(() => {
  return currentAlbum.value
    ? $t('dashboard.albums.slideover.edit.title')
    : $t('dashboard.albums.slideover.create.title')
})

const slideoverDescription = computed(() => {
  return currentAlbum.value
    ? $t('dashboard.albums.slideover.edit.description')
    : $t('dashboard.albums.slideover.create.description')
})

const submitButtonLabel = computed(() => {
  return currentAlbum.value
    ? $t('dashboard.albums.slideover.submitEdit')
    : $t('dashboard.albums.slideover.submitCreate')
})

const albumUploadLabel = (album: AlbumItem) =>
  $t('dashboard.albums.actions.uploadToAlbum', { title: album.title })

const columns = computed<any[]>(() => [
  {
    id: 'coverPhoto',
    accessorKey: 'coverPhoto',
    header: $t('dashboard.albums.table.columns.cover'),
  },
  {
    id: 'title',
    accessorKey: 'title',
    header: $t('dashboard.albums.table.columns.title'),
  },
  {
    id: 'description',
    accessorKey: 'description',
    header: $t('dashboard.albums.table.columns.description'),
  },
  {
    id: 'photoCount',
    accessorKey: 'photoCount',
    header: $t('dashboard.albums.table.columns.photoCount'),
  },
  {
    id: 'createdAt',
    accessorKey: 'createdAt',
    header: $t('dashboard.albums.table.columns.createdAt'),
  },
  {
    id: 'actions',
    header: $t('dashboard.albums.table.columns.actions'),
  },
])
</script>

<template>
  <UDashboardPanel>
    <template #header>
      <UDashboardNavbar :title="$t('title.albums')">
        <template #right>
          <UButton
            icon="tabler:plus"
            variant="soft"
            data-tour="album-create"
            @click="openCreateSlideover"
          >
            {{ $t('dashboard.albums.createButton') }}
          </UButton>
        </template>
      </UDashboardNavbar>
    </template>

    <template #body>
      <div class="flex flex-col gap-6">
        <div
          v-if="albums.length > 0"
          class="bg-white dark:bg-neutral-900 rounded-lg border border-gray-200 dark:border-neutral-800"
        >
          <ConsoleMediaTable
            :data="albumRows"
            :columns="columns"
          >
            <template #coverPhoto-cell="{ row }">
              <div
                class="w-16 h-12 rounded-lg overflow-hidden bg-gray-100 dark:bg-neutral-800 shrink-0"
              >
                <img
                  v-if="
                    (row.original as unknown as AlbumItem).coverPhoto
                      ?.thumbnailUrl
                  "
                  :src="
                    (row.original as unknown as AlbumItem).coverPhoto
                      ?.thumbnailUrl || ''
                  "
                  :alt="(row.original as unknown as AlbumItem).title"
                  class="w-full h-full object-cover"
                />
                <div
                  v-else
                  class="w-full h-full flex items-center justify-center text-gray-400 dark:text-gray-600"
                >
                  <Icon
                    name="tabler:photo"
                    size="20"
                  />
                </div>
              </div>
            </template>

            <template #title-cell="{ row }">
              <NuxtLink
                :to="
                  gallery.scoped
                    ? gallery.path(
                        '/albums/' +
                          (row.original.publishedSlug || row.original.id),
                      )
                    : albumPagePath(row.original as AlbumItem, true)
                "
                target="_blank"
                class="font-medium text-primary-600 dark:text-primary-400 hover:underline cursor-pointer inline-flex items-center gap-2"
              >
                {{ (row.original as unknown as AlbumItem).title }}
                <Icon
                  name="tabler:external-link"
                  size="16"
                  class="shrink-0 opacity-60 hover:opacity-100 transition-opacity"
                />
              </NuxtLink>
              <div
                v-if="row.original.community"
                class="mt-1 flex flex-wrap items-center gap-1"
              >
                <UBadge
                  :label="textReviewLabel(row.original.community.textState)"
                  :color="reviewColor(row.original.community.textState)"
                  size="sm"
                  variant="soft"
                />
                <span
                  v-if="row.original.community.reason"
                  class="text-xs text-muted"
                >
                  {{ row.original.community.reason }}
                </span>
              </div>
            </template>

            <template #description-cell="{ row }">
              <div
                v-if="(row.original as unknown as AlbumItem).description"
                class="max-w-xs truncate text-sm text-gray-600 dark:text-gray-400"
                :title="(row.original as unknown as AlbumItem).description"
              >
                {{ (row.original as unknown as AlbumItem).description }}
              </div>
              <div
                v-else
                class="text-sm text-gray-400 dark:text-gray-600"
              >
                -
              </div>
            </template>

            <template #photoCount-cell="{ row }">
              <UBadge
                variant="soft"
                color="neutral"
              >
                {{
                  $t('dashboard.albums.photoCount', {
                    count:
                      (row.original as unknown as AlbumItem).photoCount || 0,
                  })
                }}
              </UBadge>
            </template>

            <template #createdAt-cell="{ row }">
              <div class="text-sm text-gray-600 dark:text-gray-400">
                {{
                  dayjs(
                    (row.original as unknown as AlbumItem).createdAt,
                  ).format('YYYY-MM-DD')
                }}
              </div>
            </template>

            <template #actions-cell="{ row }">
              <div
                class="flex gap-1"
                data-tour="album-actions"
              >
                <UButton
                  variant="ghost"
                  color="primary"
                  size="xs"
                  icon="tabler:cloud-upload"
                  :aria-label="
                    albumUploadLabel(row.original as unknown as AlbumItem)
                  "
                  :title="
                    albumUploadLabel(row.original as unknown as AlbumItem)
                  "
                  :to="{
                    path: consolePaths.path('/photos'),
                    query: {
                      uploadAlbumId: String(
                        (row.original as unknown as AlbumItem).id,
                      ),
                    },
                  }"
                />
                <UButton
                  v-if="!consolePaths.scoped"
                  variant="ghost"
                  color="neutral"
                  size="xs"
                  icon="tabler:chevron-up"
                  :disabled="row.index === 0 || isReorderingAlbums"
                  :aria-label="$t('dashboard.albums.actions.moveUp')"
                  @click="moveAlbum(row.index, -1)"
                />
                <UButton
                  v-if="!consolePaths.scoped"
                  variant="ghost"
                  color="neutral"
                  size="xs"
                  icon="tabler:chevron-down"
                  :disabled="
                    row.index === albums.length - 1 || isReorderingAlbums
                  "
                  :aria-label="$t('dashboard.albums.actions.moveDown')"
                  @click="moveAlbum(row.index, 1)"
                />
                <UButton
                  variant="ghost"
                  color="primary"
                  size="xs"
                  icon="tabler:edit"
                  @click="
                    openEditSlideover(row.original as unknown as AlbumItem)
                  "
                />
                <UButton
                  variant="ghost"
                  color="error"
                  size="xs"
                  icon="tabler:trash"
                  @click="
                    openDeleteConfirm(row.original as unknown as AlbumItem)
                  "
                />
              </div>
            </template>
          </ConsoleMediaTable>
        </div>

        <div
          v-else-if="!isLoadingAlbums"
          class="flex flex-col items-center justify-center py-12 text-center"
        >
          <Icon
            name="tabler:album"
            size="48"
            class="text-gray-400 dark:text-gray-600 mb-4"
          />
          <h3 class="text-lg font-semibold text-gray-700 dark:text-gray-300">
            {{ $t('dashboard.albums.noAlbums') }}
          </h3>
          <p class="text-sm text-gray-500 dark:text-gray-400 mt-2 mb-4">
            {{ $t('dashboard.albums.noAlbumsTip') }}
          </p>
          <UButton
            icon="tabler:plus"
            @click="openCreateSlideover"
          >
            {{ $t('dashboard.albums.createButton') }}
          </UButton>
        </div>
        <div
          v-else
          class="flex items-center justify-center py-12"
        >
          <Icon
            name="tabler:loader"
            size="32"
            class="animate-spin text-primary-500"
          />
        </div>

        <USlideover
          v-model:open="isAlbumSlideoverOpen"
          :title="slideoverTitle"
          :description="slideoverDescription"
          :ui="{ footer: 'justify-end', body: 'p-0 sm:p-0 space-y-4' }"
        >
          <template #body>
            <div
              v-if="coverPhotoId"
              class="relative w-full aspect-video bg-gray-100 dark:bg-neutral-800 overflow-hidden"
            >
              <ThumbImage
                :src="
                  selectorThumb(allPhotos.find((p) => p.id === coverPhotoId))
                "
                :alt="coverPhotoId"
                class="absolute inset-0 w-full h-full object-cover"
              />
              <button
                class="absolute inset-0 bg-black/50 opacity-0 hover:opacity-100 transition-opacity flex items-center justify-center"
                @click="coverPhotoId = ''"
              >
                <Icon
                  name="tabler:x"
                  class="text-white"
                />
              </button>
            </div>
            <button
              v-else
              class="w-full h-48 bg-gray-100 dark:bg-neutral-800 flex flex-col items-center justify-center text-gray-500 hover:text-gray-600 dark:hover:text-gray-400 hover:bg-gray-200 dark:hover:bg-neutral-700 transition-colors cursor-pointer"
              @click="openPhotoSelector"
            >
              <Icon
                name="tabler:photo"
                size="40"
                class="mb-2"
              />
              <p class="text-sm font-medium">
                {{ $t('dashboard.albums.form.addCoverPhoto') }}
              </p>
            </button>
            <div class="space-y-4 px-4">
              <UForm
                ref="formRef"
                :state="formData"
                :validate="validateForm"
                class="space-y-4"
                @submit="onFormSubmit"
              >
                <ConsoleAlbumDetailsFields
                  v-model:title="formData.title"
                  v-model:description="formData.description"
                  v-model:slug="formData.slug"
                  show-slug
                  :current-slug="currentAlbum?.slug"
                />

                <UFormField name="isHidden">
                  <UCheckbox
                    v-model="formData.isHidden"
                    :label="
                      consolePaths.scoped
                        ? '仅自己可见'
                        : $t('dashboard.albums.form.isHidden')
                    "
                    :description="
                      consolePaths.scoped
                        ? '设为私有后立即停止分享。开启访客访问需要审核。'
                        : $t('dashboard.albums.form.isHiddenHint')
                    "
                  />
                </UFormField>

                <UFormField
                  v-if="!consolePaths.scoped"
                  name="passwordEnabled"
                >
                  <UCheckbox
                    v-model="formData.passwordEnabled"
                    :label="$t('dashboard.albums.form.passwordProtection')"
                    :description="
                      $t('dashboard.albums.form.passwordProtectionHint')
                    "
                  />
                </UFormField>
                <AlbumProtectionWarning
                  v-if="formData.passwordEnabled && isCurrentStorageNonLocal"
                />
                <UFormField
                  v-if="formData.passwordEnabled"
                  :label="$t('dashboard.albums.form.password')"
                  name="password"
                  :hint="
                    currentAlbum?.hasPassword
                      ? $t('dashboard.albums.form.passwordKeepHint')
                      : $t('dashboard.albums.form.passwordLengthHint', {
                          min: ALBUM_PASSWORD_MIN_LENGTH,
                          max: ALBUM_PASSWORD_MAX_LENGTH,
                        })
                  "
                >
                  <UInput
                    v-model="formData.password"
                    type="password"
                    autocomplete="new-password"
                    class="w-full"
                    :minlength="ALBUM_PASSWORD_MIN_LENGTH"
                    :maxlength="ALBUM_PASSWORD_MAX_LENGTH"
                    :placeholder="
                      $t('dashboard.albums.form.passwordPlaceholder')
                    "
                  />
                </UFormField>
              </UForm>

              <!-- 照片选择部分 -->
              <div class="space-y-3">
                <UButton
                  variant="outline"
                  color="primary"
                  icon="tabler:photo-plus"
                  size="lg"
                  class="w-full"
                  @click="openPhotoSelector"
                >
                  {{
                    selectedPhotoIds.length > 0
                      ? $t('dashboard.albums.form.editPhotos')
                      : $t('dashboard.albums.form.selectPhotos')
                  }}
                </UButton>

                <div
                  v-if="selectedPhotoIds.length > 0"
                  class="space-y-2"
                >
                  <div class="flex items-center justify-between">
                    <label
                      class="text-sm font-medium text-gray-700 dark:text-gray-300"
                      >{{
                        $t('dashboard.albums.form.selectedCount', {
                          count: selectedPhotoIds.length,
                        })
                      }}</label
                    >
                    <UButton
                      variant="ghost"
                      color="neutral"
                      size="xs"
                      icon="tabler:trash"
                      @click="selectedPhotoIds = []"
                    >
                      {{ $t('dashboard.albums.form.clearAll') }}
                    </UButton>
                  </div>

                  <div
                    class="grid grid-cols-4 gap-2 p-3 bg-gray-50 dark:bg-neutral-800/50 rounded-lg border border-gray-200 dark:border-neutral-700"
                  >
                    <div
                      v-for="(photoId, index) in selectedPhotoIds"
                      :key="photoId"
                      class="relative group aspect-square rounded-lg overflow-hidden bg-gray-200 dark:bg-neutral-700"
                    >
                      <ThumbImage
                        :src="
                          selectorThumb(allPhotos.find((p) => p.id === photoId))
                        "
                        :alt="photoId"
                        class="w-full h-full object-cover"
                      />

                      <div
                        v-if="coverPhotoId === photoId"
                        class="absolute top-1 left-1 bg-primary-500 text-white px-1.5 py-0.5 rounded text-xs font-medium"
                      >
                        {{ $t('dashboard.albums.modal.setCover') }}
                      </div>

                      <div
                        class="absolute top-1 right-1 flex h-5 min-w-5 items-center justify-center rounded-full bg-black/60 px-1 text-[10px] font-semibold text-white"
                      >
                        {{ index + 1 }}
                      </div>

                      <div
                        class="absolute inset-0 bg-black/50 opacity-0 group-hover:opacity-100 transition-opacity flex flex-wrap items-center justify-center gap-1"
                      >
                        <UButton
                          size="xs"
                          color="neutral"
                          variant="solid"
                          icon="tabler:chevron-up"
                          :disabled="index === 0"
                          :aria-label="$t('dashboard.albums.form.movePhotoUp')"
                          @click="movePhoto(index, -1)"
                        />
                        <UButton
                          size="xs"
                          color="neutral"
                          variant="solid"
                          icon="tabler:chevron-down"
                          :disabled="index === selectedPhotoIds.length - 1"
                          :aria-label="
                            $t('dashboard.albums.form.movePhotoDown')
                          "
                          @click="movePhoto(index, 1)"
                        />
                        <UButton
                          size="xs"
                          color="error"
                          variant="solid"
                          icon="tabler:x"
                          :aria-label="$t('dashboard.albums.form.removePhoto')"
                          @click="togglePhotoSelection(photoId)"
                        />
                      </div>
                    </div>
                  </div>
                </div>
              </div>
            </div>
          </template>

          <template #footer="{ close }">
            <UButton
              variant="ghost"
              color="neutral"
              @click="close"
            >
              {{ $t('dashboard.albums.slideover.cancel') }}
            </UButton>
            <UButton
              icon="tabler:check"
              :loading="isSubmittingForm"
              @click="formRef?.submit()"
            >
              {{ submitButtonLabel }}
            </UButton>
          </template>
        </USlideover>

        <UModal
          v-model:open="isPhotoSelectorOpen"
          portal
          scrollable
          :ui="{
            wrapper: 'z-220',
            overlay: 'z-220',
            content: 'z-221 w-full max-w-6xl overflow-hidden',
          }"
        >
          <template #content>
            <div class="flex h-[88vh] max-h-[88vh] flex-col">
              <div
                class="shrink-0 border-b border-gray-200 bg-white/80 p-4 backdrop-blur-sm dark:border-neutral-700 dark:bg-neutral-900/80 sm:p-5"
              >
                <div class="flex items-center justify-between gap-2">
                  <div>
                    <h2 class="text-lg font-semibold sm:text-xl">
                      {{ $t('dashboard.albums.modal.selectPhotos') }}
                    </h2>
                  </div>
                  <UButton
                    icon="tabler:x"
                    color="neutral"
                    variant="ghost"
                    @click="closePhotoSelector"
                  />
                </div>

                <div class="mt-4 space-y-3">
                  <div class="flex flex-wrap items-center gap-2">
                    <OverlayFilterPopover
                      v-model:open="isSelectorFilterOpen"
                      :content="{
                        side: 'bottom',
                        align: 'start',
                        sideOffset: 8,
                      }"
                      :ui="{ content: 'z-230' }"
                    >
                      <UButton
                        icon="tabler:filter"
                        :color="hasActiveFilters ? 'info' : 'neutral'"
                        :variant="hasActiveFilters ? 'soft' : 'outline'"
                        size="sm"
                      >
                        {{ $t('ui.action.filter.title') }}
                        <UBadge
                          v-if="totalSelectedFilters > 0"
                          size="xs"
                          color="info"
                          variant="solid"
                          class="ml-1"
                        >
                          {{ totalSelectedFilters }}
                        </UBadge>
                      </UButton>
                    </OverlayFilterPopover>

                    <UButton
                      v-if="hasActiveFilters"
                      icon="tabler:filter-x"
                      color="neutral"
                      variant="ghost"
                      size="sm"
                      @click="clearAllFilters()"
                    >
                      {{ $t('ui.action.filter.clearAll') }}
                    </UButton>

                    <UButton
                      color="neutral"
                      variant="soft"
                      size="sm"
                      class="justify-center"
                      :icon="
                        areAllFilteredPhotosSelected
                          ? 'tabler:checkbox'
                          : areSomeFilteredPhotosSelected
                            ? 'tabler:minus'
                            : 'tabler:square'
                      "
                      @click="toggleAllFilteredPhotos"
                    >
                      {{ $t('dashboard.albums.modal.selectAll') }}
                    </UButton>

                    <input
                      ref="selectorFileInput"
                      type="file"
                      multiple
                      accept="image/*,.heic,.heif,.jxl"
                      class="pointer-events-none absolute h-px w-px opacity-0"
                      @change="handleSelectorFiles"
                    />

                    <div class="ml-auto flex flex-wrap items-center gap-1.5">
                      <UBadge
                        color="primary"
                        variant="soft"
                      >
                        {{
                          $t('dashboard.albums.modal.selectedPhotos', {
                            count: draftSelectedPhotoIds.length,
                          })
                        }}
                      </UBadge>
                      <UBadge
                        v-if="effectiveDraftCoverPhotoId"
                        color="warning"
                        variant="soft"
                        icon="tabler:star-filled"
                      >
                        {{ $t('dashboard.albums.modal.coverSetInfo') }}
                      </UBadge>
                    </div>
                  </div>

                  <p
                    class="hidden items-center gap-1.5 text-xs text-neutral-500 pointer-fine:flex dark:text-neutral-400"
                  >
                    <Icon
                      name="tabler:info-circle"
                      class="size-3.5 shrink-0"
                    />
                    {{ $t('ui.action.select.rangeTip') }}
                  </p>

                  <div class="flex flex-wrap gap-1">
                    <UBadge
                      v-if="selectedCounts.tags"
                      size="xs"
                      color="neutral"
                      variant="outline"
                    >
                      {{ $t('ui.action.filter.tabs.tags') }}:
                      {{ selectedCounts.tags }}
                    </UBadge>
                    <UBadge
                      v-if="selectedCounts.cameras"
                      size="xs"
                      color="neutral"
                      variant="outline"
                    >
                      {{ $t('ui.action.filter.tabs.cameras') }}:
                      {{ selectedCounts.cameras }}
                    </UBadge>
                    <UBadge
                      v-if="selectedCounts.lenses"
                      size="xs"
                      color="neutral"
                      variant="outline"
                    >
                      {{ $t('ui.action.filter.tabs.lenses') }}:
                      {{ selectedCounts.lenses }}
                    </UBadge>
                    <UBadge
                      v-if="selectedCounts.cities"
                      size="xs"
                      color="neutral"
                      variant="outline"
                    >
                      {{ $t('ui.action.filter.tabs.cities') }}:
                      {{ selectedCounts.cities }}
                    </UBadge>
                    <UBadge
                      v-if="selectedCounts.ratings"
                      size="xs"
                      color="neutral"
                      variant="outline"
                    >
                      {{ $t('ui.action.filter.tabs.ratings') }}
                    </UBadge>
                  </div>

                  <section
                    v-if="consolePaths.scoped"
                    role="button"
                    tabindex="0"
                    aria-label="上传照片到当前相册"
                    class="group rounded-xl border border-dashed px-4 py-4 transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary-400/70"
                    :class="
                      isSelectorDragOver
                        ? 'border-primary-500 bg-primary-50/90 dark:border-primary-400 dark:bg-primary-950/30'
                        : 'border-neutral-300 bg-neutral-50/80 hover:border-primary-400 hover:bg-primary-50/50 dark:border-neutral-700 dark:bg-neutral-900/60 dark:hover:border-primary-600 dark:hover:bg-primary-950/20'
                    "
                    @click="openSelectorFilePicker"
                    @keydown.enter.prevent="openSelectorFilePicker"
                    @keydown.space.prevent="openSelectorFilePicker"
                    @dragenter.prevent="isSelectorDragOver = true"
                    @dragover.prevent="isSelectorDragOver = true"
                    @dragleave.prevent="isSelectorDragOver = false"
                    @drop.prevent="handleSelectorDrop"
                  >
                    <div class="flex items-start gap-3">
                      <div
                        class="flex size-10 shrink-0 items-center justify-center rounded-full transition"
                        :class="
                          isSelectorDragOver
                            ? 'bg-primary-500 text-white'
                            : 'bg-primary-100 text-primary-700 group-hover:bg-primary-200 dark:bg-primary-900/60 dark:text-primary-300'
                        "
                      >
                        <Icon
                          name="tabler:cloud-upload"
                          class="size-5"
                        />
                      </div>
                      <div class="min-w-0 flex-1">
                        <p
                          class="text-sm font-semibold text-neutral-900 dark:text-neutral-100"
                        >
                          点击选择照片，或直接把照片拖到这里
                        </p>
                        <p
                          class="mt-0.5 text-xs leading-5 text-neutral-600 dark:text-neutral-400"
                        >
                          支持一次上传多张；新照片处理完成后会自动加入当前相册，也可以继续勾选下方已有照片。
                        </p>

                        <div
                          v-if="selectorUploadItems.length"
                          class="mt-3 space-y-2 border-t border-neutral-200 pt-3 dark:border-neutral-700"
                          @click.stop
                        >
                          <div
                            v-for="item in selectorUploadItems"
                            :key="item.fileId"
                            class="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-3 text-xs"
                          >
                            <div class="min-w-0">
                              <p
                                class="truncate font-medium text-neutral-700 dark:text-neutral-200"
                              >
                                {{ item.fileName }}
                              </p>
                              <div
                                class="mt-1 h-1 overflow-hidden rounded-full bg-neutral-200 dark:bg-neutral-700"
                              >
                                <div
                                  class="h-full rounded-full transition-all"
                                  :class="
                                    item.status === UploadQueueStatus.Error
                                      ? 'bg-error-500'
                                      : item.status ===
                                          UploadQueueStatus.Completed
                                        ? 'bg-success-500'
                                        : 'bg-primary-500'
                                  "
                                  :style="{
                                    width: `${Math.round(item.progress ?? (item.status === UploadQueueStatus.Processing ? 100 : 0))}%`,
                                  }"
                                />
                              </div>
                            </div>
                            <span
                              class="shrink-0"
                              :class="
                                item.status === UploadQueueStatus.Error
                                  ? 'text-error-500'
                                  : 'text-neutral-500 dark:text-neutral-400'
                              "
                              :title="item.error"
                              >{{ selectorUploadStatus(item) }}</span
                            >
                          </div>
                        </div>
                      </div>
                    </div>
                  </section>

                  <section
                    class="rounded-xl border border-neutral-200 bg-white px-4 py-3 dark:border-neutral-800 dark:bg-neutral-950/70"
                  >
                    <div
                      class="flex flex-wrap items-start justify-between gap-3"
                    >
                      <div>
                        <h3
                          class="text-sm font-semibold text-neutral-900 dark:text-neutral-100"
                        >
                          相册封面
                        </h3>
                        <p
                          class="mt-0.5 text-xs leading-5 text-neutral-600 dark:text-neutral-400"
                        >
                          封面在这里单独指定，不影响下方照片选择；未指定时使用第一张照片。
                        </p>
                      </div>
                      <UBadge
                        v-if="effectiveDraftCoverPhotoId"
                        color="warning"
                        variant="soft"
                        icon="tabler:star-filled"
                      >
                        已选择封面
                      </UBadge>
                    </div>

                    <div
                      v-if="selectedPhotoObjects.length"
                      class="mt-3 flex gap-2 overflow-x-auto pb-1"
                    >
                      <button
                        v-for="photo in selectedPhotoObjects"
                        :key="photo.id"
                        type="button"
                        class="relative h-14 w-14 shrink-0 overflow-hidden rounded-lg border-2 transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-warning-400/70"
                        :class="
                          effectiveDraftCoverPhotoId === photo.id
                            ? 'border-warning-500'
                            : 'border-transparent hover:border-neutral-300 dark:hover:border-neutral-600'
                        "
                        :aria-label="`将 ${photo.title || photo.storageKey || photo.id} 设为相册封面`"
                        @click="setDraftCoverPhoto(photo.id)"
                      >
                        <ThumbImage
                          :src="selectorThumb(photo)"
                          :alt="photo.title || $t('ui.photo.altFallback')"
                          class="h-full w-full object-cover"
                        />
                        <span
                          v-if="effectiveDraftCoverPhotoId === photo.id"
                          class="absolute inset-x-0 bottom-0 flex items-center justify-center bg-warning-500/95 py-0.5 text-white"
                        >
                          <Icon
                            name="tabler:star-filled"
                            class="size-3"
                          />
                        </span>
                      </button>
                    </div>
                    <div
                      v-else
                      class="mt-3 flex h-14 items-center rounded-lg border border-dashed border-neutral-300 px-3 text-xs text-neutral-500 dark:border-neutral-700 dark:text-neutral-400"
                    >
                      先在下方选择照片，然后回到这里指定封面。
                    </div>
                  </section>
                </div>
              </div>

              <div class="flex-1 overflow-y-auto p-3 sm:p-5">
                <div
                  v-if="selectorFilteredPhotos.length > 0"
                  class="grid grid-cols-3 gap-1.5 sm:grid-cols-4 sm:gap-2 lg:grid-cols-5 xl:grid-cols-6"
                >
                  <button
                    v-for="photo in selectorFilteredPhotos"
                    :key="photo.id"
                    class="group text-left rounded-lg focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary-400/60"
                    @mousedown="
                      selectorRangeSelection.preventShiftTextSelection
                    "
                    @click="toggleDraftPhotoSelection(photo.id, $event)"
                  >
                    <div
                      class="relative aspect-square overflow-hidden rounded-lg border bg-gray-200/90 transition-all duration-200 dark:bg-neutral-700/80"
                      :class="{
                        'border-primary-400 ring-1 ring-primary-300/60 dark:ring-primary-700/50':
                          draftSelectedPhotoIds.includes(photo.id),
                        'border-gray-200/70 hover:border-gray-300/90 dark:border-neutral-700 dark:hover:border-neutral-500':
                          !draftSelectedPhotoIds.includes(photo.id),
                      }"
                    >
                      <ThumbImage
                        :src="selectorThumb(photo)"
                        :alt="photo.title || $t('ui.photo.altFallback')"
                        class="h-full w-full object-cover transition-transform duration-300 group-hover:scale-[1.02]"
                      />

                      <div
                        v-if="selectorPhotoStatusLabel(photo)"
                        class="absolute inset-0 flex flex-col items-center justify-center gap-1.5 bg-neutral-900/28 text-white backdrop-blur-[1px]"
                      >
                        <Icon
                          :name="
                            selectorPhotoStatusLabel(photo) === '暂不可用'
                              ? 'tabler:photo-off'
                              : 'tabler:loader-2'
                          "
                          class="size-5"
                          :class="
                            selectorPhotoStatusLabel(photo) === '暂不可用'
                              ? ''
                              : 'animate-spin'
                          "
                        />
                        <span class="text-[10px] font-medium">
                          {{ selectorPhotoStatusLabel(photo) }}
                        </span>
                      </div>

                      <div
                        class="absolute inset-x-0 bottom-0 h-10 bg-linear-to-t from-black/55 via-black/10 to-transparent"
                      />

                      <div
                        class="absolute inset-x-2 bottom-1.5 flex items-end justify-between gap-2"
                      >
                        <div class="min-w-0">
                          <p
                            class="truncate text-[10px] font-medium text-white/92"
                          >
                            {{
                              photo.title ||
                              photo.storageKey ||
                              $t('ui.photo.untitled')
                            }}
                          </p>
                          <p
                            v-if="photo.dateTaken"
                            class="truncate text-[9px] text-white/72"
                          >
                            {{
                              locationLabel(photo)
                                ? `${locationLabel(photo)} · ${dayjs(photo.dateTaken).format('MM-DD')}`
                                : dayjs(photo.dateTaken).format('YYYY-MM-DD')
                            }}
                          </p>
                        </div>
                      </div>

                      <div
                        v-if="draftSelectedPhotoIds.includes(photo.id)"
                        class="absolute left-1.5 top-1.5 flex h-5 min-w-5 items-center justify-center rounded-full border border-white/85 bg-primary-500 px-1 text-white shadow-sm"
                      >
                        <span
                          v-if="getDraftPhotoOrder(photo.id)"
                          class="text-[10px] font-semibold"
                        >
                          {{ getDraftPhotoOrder(photo.id) }}
                        </span>
                        <Icon
                          v-else
                          name="tabler:check"
                          size="14"
                        />
                      </div>
                    </div>
                  </button>
                </div>

                <div
                  v-else
                  class="flex h-64 flex-col items-center justify-center text-gray-500"
                >
                  <Icon
                    name="tabler:image-off"
                    size="48"
                    class="mb-3 opacity-50"
                  />
                  <p class="font-medium">
                    {{
                      hasActiveFilters
                        ? $t('dashboard.albums.modal.noResults')
                        : $t('dashboard.albums.modal.noPhotos')
                    }}
                  </p>
                  <p
                    v-if="hasActiveFilters"
                    class="mt-1 text-sm"
                  >
                    {{ $t('dashboard.albums.modal.tryOtherKeywords') }}
                  </p>
                  <p
                    v-if="consolePaths.scoped && !hasActiveFilters"
                    class="mt-3 text-sm text-neutral-500 dark:text-neutral-400"
                  >
                    使用上方区域选择或拖入照片上传。
                  </p>
                </div>
              </div>

              <div
                class="shrink-0 border-t border-gray-200 bg-white p-3 dark:border-neutral-700 dark:bg-neutral-900 sm:p-4"
              >
                <div
                  class="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-end"
                >
                  <UButton
                    variant="outline"
                    color="neutral"
                    class="w-full sm:w-auto"
                    @click="closePhotoSelector"
                  >
                    {{ $t('dashboard.albums.slideover.cancel') }}
                  </UButton>
                  <UButton
                    icon="tabler:check"
                    color="primary"
                    class="w-full sm:w-auto"
                    @click="confirmPhotoSelection"
                  >
                    {{
                      $t('dashboard.albums.modal.confirm', {
                        count: draftSelectedPhotoIds.length,
                      })
                    }}
                  </UButton>
                </div>
              </div>
            </div>
          </template>
        </UModal>

        <UModal v-model:open="isDeleteConfirmOpen">
          <template #content>
            <div class="p-6 space-y-4">
              <div class="flex items-center gap-3">
                <div
                  class="shrink-0 w-10 h-10 bg-error-100 dark:bg-error-900/30 rounded-full flex items-center justify-center"
                >
                  <Icon
                    name="tabler:alert-circle"
                    class="text-error-500"
                  />
                </div>
                <div>
                  <h3 class="text-lg font-semibold">
                    {{ $t('dashboard.albums.delete.title') }}
                  </h3>
                  <p class="text-sm text-gray-600 dark:text-gray-400 mt-1">
                    {{
                      $t('dashboard.albums.delete.message', {
                        title: currentAlbum?.title,
                      })
                    }}
                  </p>
                </div>
              </div>

              <div class="flex justify-end gap-2 pt-4">
                <UButton
                  variant="ghost"
                  color="neutral"
                  @click="isDeleteConfirmOpen = false"
                >
                  {{ $t('dashboard.albums.delete.cancel') }}
                </UButton>
                <UButton
                  color="error"
                  icon="tabler:trash"
                  @click="deleteAlbum"
                >
                  {{ $t('dashboard.albums.delete.confirm') }}
                </UButton>
              </div>
            </div>
          </template>
        </UModal>
      </div>
    </template>
  </UDashboardPanel>
</template>

<style scoped></style>
