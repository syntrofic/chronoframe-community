import assert from 'node:assert/strict'
import test from 'node:test'
import { presentPhoto } from '../apps/community-web/utils/presentation.ts'
import type { Photo } from '../apps/community-web/composables/useGallery.ts'

const photo: Photo = {
  id: 'lake',
  state: 'approved',
  created_at: 0,
  ready: true,
  thumbnail_ready: true,
  bytes: 8000,
  width: 640,
  height: 420,
  failure: null,
  image_reason: null,
  source: null,
  text: { published: { title: '', description: '' }, review_state: 'approved' },
}

test('community photo cards preserve landscape and portrait ratios with separate thumbnails', () => {
  const base = '/alice/api/gallery/photos'
  for (const [width, height] of [
    [640, 420],
    [420, 640],
  ] as const) {
    const card = presentPhoto({ ...photo, width, height }, base)
    assert.equal(card.aspectRatio, width / height)
    assert.equal(card.thumbnailUrl, base + '/lake?variant=thumbnail')
    assert.equal(card.originalUrl, base + '/lake')
  }
  assert.equal(presentPhoto({ ...photo, width: null }, base).aspectRatio, null)
  assert.equal(
    presentPhoto({ ...photo, ready: false }, base).thumbnailUrl,
    null,
  )
  assert.equal(
    presentPhoto({ ...photo, thumbnail_ready: false }, base).thumbnailUrl,
    '/thumbnail-pending.svg',
  )
})
