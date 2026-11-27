import {
  createError,
  defineEventHandler,
  getRequestHeaders,
  getRequestURL,
  getRouterParam,
  proxyRequest,
  setResponseHeader,
} from 'h3'
import { useRuntimeConfig } from 'nitropack/runtime'
import { communityConsole } from '../../../utils/community-console'
import type { Album, Photo } from '../../../../composables/useGallery'
import {
  type AccountGallery,
  presentAlbum,
  presentPhoto,
} from '../../../../utils/presentation'

export default defineEventHandler(async (event) => {
  const user = getRouterParam(event, 'user')
  const path = getRouterParam(event, 'path')
  if (!user || !/^[a-z0-9][a-z0-9_-]{0,47}$/i.test(user) || !path)
    throw createError({ statusCode: 404 })

  const base = '/' + encodeURIComponent(user) + '/api'
  const origin = useRuntimeConfig(event).communityApiOrigin
  const original = getRequestURL(event)
  setResponseHeader(event, 'cache-control', 'private, no-store')
  setResponseHeader(event, 'referrer-policy', 'no-referrer')

  if (path.startsWith('console/'))
    return communityConsole(event, origin, base, path.slice(8))

  if (path.startsWith('presentation/')) {
    if (event.method !== 'GET') throw createError({ statusCode: 405 })
    if (path === 'presentation/system/settings/all') {
      return {
        data: {
          app: { title: user, homeView: 'photos', reactionsEnabled: false },
          map: { provider: 'maplibre' },
        },
      }
    }
    const { cookie, authorization } = getRequestHeaders(event)
    const headers: Record<string, string> = {}
    if (cookie) headers.cookie = cookie
    if (authorization) headers.authorization = authorization

    const photoAlbums = /^presentation\/photos\/([a-f0-9-]{36})\/albums$/.exec(
      path,
    )
    if (path === 'presentation/albums' || photoAlbums) {
      const gallery = await $fetch<AccountGallery>(
        new URL(base + '/gallery', origin).toString(),
        { headers },
      )
      return gallery.albums
        .filter(
          (album) =>
            album.text.published &&
            (!photoAlbums ||
              album.text.published.photo_ids.includes(photoAlbums[1]!)),
        )
        .map(presentAlbum)
    }
    const resolution =
      /^presentation\/albums\/resolve\/([a-z0-9-]{1,80})$/.exec(path)
    if (resolution) {
      return $fetch(
        new URL(
          base + '/gallery/albums/resolve/' + resolution[1],
          origin,
        ).toString(),
        { headers },
      )
    }
    const albumId = /^presentation\/albums\/([a-f0-9-]{36})$/.exec(path)?.[1]
    if (albumId) {
      const result = await $fetch<{
        album: Album
        photos: Photo[]
        pending: { images: number; text: number }
      }>(new URL(base + '/gallery/albums/' + albumId, origin).toString(), {
        headers,
      })
      return {
        ...presentAlbum(result.album),
        pendingReview: result.pending,
        photos: result.photos
          .filter((photo) => photo.ready)
          .map((photo) => presentPhoto(photo, base + '/gallery/photos')),
      }
    }
    throw createError({ statusCode: 404 })
  }

  const target = new URL(origin)
  target.pathname = original.pathname
  target.search = original.search
  return proxyRequest(event, target.toString(), {
    streamRequest: true,
    fetchOptions: { redirect: 'manual' },
  })
})
