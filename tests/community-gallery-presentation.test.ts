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

test('old and new camera metadata and EXIF wall-clock dates survive presentation', () => {
  const source: NonNullable<Photo['source']> = {
    bytes: 12000,
    width: 960,
    height: 630,
    captured_at: '2025:10:09 16:30:00',
    camera: 'Nikon Z 6',
    lens: '40mm',
    exposure_seconds: null,
    aperture: null,
    iso: 200,
    focal_length_mm: 40,
    gps_latitude: null,
    gps_longitude: null,
  }
  const legacy = presentPhoto({ ...photo, source }, '/alice/api/gallery/photos')
  assert.equal(legacy.exif?.Model, 'Nikon Z 6')
  assert.equal(legacy.exif?.DateTimeOriginal, '2025-10-09T16:30:00')
  assert.equal(legacy.dateTaken, legacy.exif?.DateTimeOriginal)
  assert.equal(legacy.exif?.FocalLength, '40 mm')
  const current = presentPhoto(
    {
      ...photo,
      source: {
        ...source,
        captured_at: null,
        camera_make: 'Nikon',
        camera_model: 'Z 6',
      },
    },
    '/alice/api/gallery/photos',
  )
  assert.equal(current.exif?.Make, 'Nikon')
  assert.equal(current.exif?.Model, 'Z 6')
  assert.equal(current.exif?.DateTimeOriginal, undefined)
  assert.equal(current.dateTaken, current.lastModified)
})

test('only approved ready thumbnails carry a color placeholder', () => {
  const withHash = { ...photo, thumbnail_hash: '1234567890' }
  const base = '/alice/api/gallery/photos'
  assert.equal(
    presentPhoto(withHash, base).thumbnailHash,
    withHash.thumbnail_hash,
  )
  assert.equal(
    presentPhoto({ ...withHash, ready: false }, base).thumbnailHash,
    null,
  )
  assert.equal(
    presentPhoto({ ...withHash, thumbnail_ready: false }, base).thumbnailHash,
    null,
  )
})
