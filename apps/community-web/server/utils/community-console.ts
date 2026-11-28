import {
  createError,
  getQuery,
  getRequestHeaders,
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

  if (path === 'system/tours') {
    if (method === 'GET') return send('/tours')
    if (method === 'PUT')
      return send('/tours', { method, body: await readBody(event) })
    throw createError({ statusCode: 405 })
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
