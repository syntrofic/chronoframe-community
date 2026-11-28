import {
  createError,
  getQuery,
  getRequestHeaders,
  proxyRequest,
  readBody,
  sendNoContent,
  setResponseStatus,
  type H3Event,
} from 'h3'
import type {
  Album,
  AlbumDraft,
  Photo,
  TextDraft,
} from '../../composables/useGallery'
import { presentAlbum, presentPhoto } from '../../utils/presentation'

const resourcePath = /^([a-f0-9-]{36})$/

type CommunityProfile = {
  displayName: string
  author: string
  slogan: string
  homeView: 'photos' | 'albums'
  theme: 'light' | 'dark' | 'system'
  avatarUrl?: string | null
}

function settingField(
  key: string,
  type: 'string' | 'boolean' | 'json',
  value: unknown,
  extra: Record<string, unknown>,
) {
  const ui: Record<string, unknown> = { type: 'input' }
  if (key === 'homeView') {
    ui.type = 'tabs'
    ui.options = [
      {
        label: 'settings.app.homeView.photos',
        value: 'photos',
        icon: 'tabler:photo',
      },
      {
        label: 'settings.app.homeView.albums',
        value: 'albums',
        icon: 'tabler:folders',
      },
    ]
  } else if (key === 'appearance.theme') {
    ui.type = 'tabs'
    ui.options = [
      {
        label: 'settings.app.appearance.theme.light',
        value: 'light',
        icon: 'tabler:sun',
      },
      {
        label: 'settings.app.appearance.theme.dark',
        value: 'dark',
        icon: 'tabler:moon',
      },
      {
        label: 'settings.app.appearance.theme.system',
        value: 'system',
        icon: 'tabler:device-desktop',
      },
    ]
    ui.help = 'settings.app.appearance.theme.help'
  } else if (key === 'slogan') {
    ui.help = 'settings.app.slogan.help'
  }
  if (key === 'avatarUrl') {
    ui.type = 'avatar'
    ui.allowUrl = false
    ui.help = 'settings.app.avatarUrl.help'
  }
  if (key === 'title') {
    ui.required = true
    ui.placeholder = 'ChronoFrame'
  }
  return {
    namespace: 'app',
    key,
    type,
    value,
    defaultValue: '',
    label: `settings.app.${key.replace('appearance.', 'appearance.')}.label`,
    description: `settings.app.${key.replace('appearance.', 'appearance.')}.description`,
    isPublic: true,
    ui,
    ...extra,
  }
}

function profileFields(profile: CommunityProfile) {
  return [
    settingField('title', 'string', profile.displayName, {
      defaultValue: 'ChronoFrame',
    }),
    settingField('slogan', 'string', profile.slogan, {}),
    settingField('author', 'string', profile.author, {}),
    settingField('avatarUrl', 'string', profile.avatarUrl || '', {
      description: 'settings.app.avatarUrl.help',
    }),
    settingField('homeView', 'string', profile.homeView, {
      defaultValue: 'photos',
      enum: ['photos', 'albums'],
    }),
    settingField('appearance.theme', 'string', profile.theme, {
      defaultValue: 'system',
      enum: ['light', 'dark', 'system'],
    }),
  ]
}

export function managedPhoto(photo: Photo, base: string) {
  const item = presentPhoto(photo, base + '/photos', true)
  return {
    ...item,
    title: item.title ?? '名称审核中',
    description:
      item.description ??
      (photo.text.review_state === 'pending' ? '说明审核中' : null),
    community: {
      draft: photo.text.draft ?? photo.text.published,
      imageState: photo.state,
      thumbnailPending: photo.ready && !photo.thumbnail_ready,
      textState: photo.text.review_state,
      reason: photo.failure || photo.image_reason || photo.text.reason,
    },
  }
}

function managedAlbum(album: Album) {
  const draft = album.text.draft ?? album.text.published
  return {
    ...presentAlbum({ ...album, text: { ...album.text, published: draft } }),
    slug: draft?.slug ?? '',
    publishedSlug: album.text.published?.slug,
    title:
      album.text.published?.title ??
      (album.text.review_state === 'rejected'
        ? '名称未通过审核'
        : '名称审核中'),
    description:
      album.text.published?.description ??
      (album.text.review_state === 'pending' ? '说明审核中' : ''),
    isHidden: !draft?.public,
    community: {
      draft,
      textState: album.text.review_state,
      reason: album.text.reason,
    },
  }
}

function queueTask(photo: Photo, base: string) {
  let status = 'in-stages'
  if (photo.state === 'queued') status = 'pending'
  else if (
    photo.state === 'failed' ||
    photo.state === 'rejected' ||
    (!photo.ready && photo.text.review_state === 'rejected')
  )
    status = 'failed'
  else if (photo.ready && photo.text.review_state !== 'pending')
    status = 'completed'
  return {
    id: photo.id,
    status,
    type: 'photo',
    payload: { type: 'photo', photoId: photo.id },
    statusStage: null,
    communityStage: photo.state,
    createdAt: new Date(photo.created_at * 1000).toISOString(),
    updatedAt: new Date(photo.created_at * 1000).toISOString(),
    errorMessage: photo.failure || photo.image_reason || photo.text.reason,
    photo: photo.ready ? managedPhoto(photo, base) : null,
  }
}

export async function communityConsole(
  event: H3Event,
  origin: string,
  base: string,
  path: string,
) {
  const {
    cookie,
    authorization,
    origin: requestOrigin,
  } = getRequestHeaders(event)
  const headers: Record<string, string> = {}
  if (cookie) headers.cookie = cookie
  if (authorization) headers.authorization = authorization
  if (requestOrigin) headers.origin = requestOrigin
  const send = <T>(
    suffix: string,
    options?: {
      method?: 'PUT' | 'POST' | 'DELETE'
      query?: Record<string, unknown>
      body?: Record<string, unknown>
    },
  ) =>
    $fetch<T>(new URL(base + suffix, origin).toString(), {
      headers,
      ...options,
    })
  const method = event.method
  const [kind, id, action] = path.split('/')

  async function library() {
    const photos: Photo[] = []
    let after: string | null = null
    do {
      const page: { items: Photo[]; next: string | null } = await send(
        '/library',
        {
          query: after ? { after } : undefined,
        },
      )
      photos.push(...page.items)
      after = page.next
    } while (after)
    return photos
  }

  if (
    path === 'system/settings/avatar' &&
    (method === 'POST' || method === 'DELETE')
  ) {
    return proxyRequest(
      event,
      new URL(base + '/profile/avatar', origin).toString(),
      {
        streamRequest: true,
        fetchOptions: { redirect: 'manual' },
      },
    )
  }

  if (path === 'system/tours') {
    if (method === 'GET') return send('/tours')
    if (method === 'PUT')
      return send('/tours', { method, body: await readBody(event) })
    throw createError({ statusCode: 405 })
  }
  if (path === 'system/settings/fields' && method === 'GET') {
    const namespace = String(getQuery(event).namespace || '')
    if (namespace !== 'app') throw createError({ statusCode: 404 })
    const owner = await send<{ profile: CommunityProfile }>('/profile')
    return { namespace, fields: profileFields(owner.profile) }
  }
  if (path === 'system/settings/batch' && method === 'PUT') {
    const body = await readBody<{
      updates?: Array<{ namespace: string; key: string; value: unknown }>
    }>(event)
    const supported = new Set([
      'title',
      'slogan',
      'author',
      'homeView',
      'appearance.theme',
      'avatarUrl',
    ])
    const updates = body?.updates ?? []
    if (
      !updates.length ||
      updates.some(
        (update) => update.namespace !== 'app' || !supported.has(update.key),
      )
    )
      throw createError({
        statusCode: 422,
        statusMessage: 'Unsupported settings',
      })
    const owner = await send<{ profile: CommunityProfile }>('/profile')
    const { avatarUrl: _avatarUrl, ...profileDraft } = owner.profile
    const next: Omit<CommunityProfile, 'avatarUrl'> = { ...profileDraft }
    for (const update of updates) {
      if (update.key === 'avatarUrl') continue
      if (update.key === 'title') next.displayName = String(update.value ?? '')
      if (update.key === 'slogan') next.slogan = String(update.value ?? '')
      if (update.key === 'author') next.author = String(update.value ?? '')
      if (update.key === 'homeView')
        next.homeView = update.value === 'albums' ? 'albums' : 'photos'
      if (update.key === 'appearance.theme')
        next.theme = ['light', 'dark', 'system'].includes(String(update.value))
          ? (update.value as CommunityProfile['theme'])
          : 'system'
    }
    await send('/profile', { method: 'PUT', body: next })
    return { success: true, updated: updates.length }
  }
  if (method === 'GET') {
    if (path === 'library/version') return send('/library/version')
    if (path === 'queue/recent') {
      const { items } = await send<{ items: Photo[] }>('/library/recent')
      return { tasks: items.map((photo) => queueTask(photo, base)) }
    }
    if (path === 'library') {
      const [photos, quota] = await Promise.all([
        library(),
        send<{ used: number; limit: number }>('/quota'),
      ])
      return { photos: photos.map((photo) => managedPhoto(photo, base)), quota }
    }
    if (
      path === 'albums' ||
      path === 'albums/upload-options' ||
      (kind === 'albums' && id && resourcePath.test(id) && !action)
    ) {
      const { items } = await send<{ items: Album[] }>('/albums')
      const albums = items.map(managedAlbum)
      if (path === 'albums') return albums
      if (path === 'albums/upload-options') {
        return albums.map((album) => ({
          ...album,
          photoCount: album.photoIds.length,
        }))
      }
      const album = albums.find((album) => album.id === id)
      if (!album) throw createError({ statusCode: 404 })
      return { ...album, photos: album.photoIds.map((id) => ({ id })) }
    }
    if (path === 'queue/task/list') {
      const { status, type } = getQuery(event)
      const tasks = (await library())
        .sort((a, b) => b.created_at - a.created_at)
        .map((photo) => queueTask(photo, base))
      const relevant = tasks.filter(
        (task) =>
          (!status || status === task.status) && (!type || type === task.type),
      )
      return { data: relevant }
    }
  }

  if (
    kind === 'albums' &&
    id &&
    resourcePath.test(id) &&
    action === 'photos' &&
    method === 'POST'
  ) {
    return send('/albums/' + id + '/photos', {
      method,
      body: await readBody(event),
    })
  }
  if (
    (path === 'albums' && method === 'POST') ||
    (kind === 'albums' &&
      id &&
      resourcePath.test(id) &&
      !action &&
      method === 'PUT')
  ) {
    const draft = await readBody<{
      title: string
      description?: string
      photoIds: string[]
      coverPhotoId?: string
      slug?: string
      isHidden: boolean
    }>(event)
    if (
      !draft ||
      typeof draft.isHidden !== 'boolean' ||
      !Array.isArray(draft.photoIds)
    )
      throw createError({
        statusCode: 422,
        statusMessage: 'Invalid album data',
      })
    const ids = draft.photoIds
    const cover = draft.coverPhotoId
    const body: AlbumDraft = {
      title: draft.title,
      description: draft.description || '',
      public: !draft.isHidden,
      slug: draft.slug?.trim() || null,
      photo_ids:
        cover && ids.includes(cover)
          ? [cover, ...ids.filter((id) => id !== cover)]
          : ids,
    }
    const result = await send('/' + path, { method, body: { ...body } })
    setResponseStatus(event, 202)
    return result
  }
  if (id && resourcePath.test(id) && !action) {
    if (kind === 'photos' && method === 'PUT') {
      const body = await readBody<TextDraft>(event)
      if (
        !body ||
        typeof body.title !== 'string' ||
        typeof body.description !== 'string'
      )
        throw createError({
          statusCode: 422,
          statusMessage: 'Invalid photo text',
        })
      const { title, description, tags, rating } = body
      const result = await send('/photos/' + id, {
        method,
        body: { title, description, tags, rating },
      })
      setResponseStatus(event, 202)
      return result
    }
    if (method === 'DELETE' && (kind === 'photos' || kind === 'albums')) {
      await send('/' + (kind === 'photos' ? 'uploads' : 'albums') + '/' + id, {
        method,
      })
      return sendNoContent(event)
    }
  }
  throw createError({ statusCode: 404 })
}
