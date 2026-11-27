import type {
  Album as GalleryAlbum,
  Photo as GalleryPhoto,
} from '@chronoframe/contracts/resources'
import type { Album, Photo } from '../composables/useGallery'

export interface AccountGallery {
  username: string
  own: boolean
  photos: Photo[]
  albums: Album[]
}

export function presentPhoto(
  photo: Photo,
  base: string,
  ownerMedia = false,
): GalleryPhoto {
  const facts = photo.source
  const text = photo.text.published
  const date = new Date(photo.created_at * 1000).toISOString()
  const url =
    base + '/' + encodeURIComponent(photo.id) + (ownerMedia ? '/content' : '')
  return {
    id: photo.id,
    title: text?.title ?? null,
    description: text?.description ?? null,
    width: photo.width,
    height: photo.height,
    aspectRatio:
      photo.width && photo.height ? photo.height / photo.width : null,
    dateTaken: facts?.captured_at ?? date,
    lastModified: date,
    fileSize: photo.bytes,
    originalUrl: photo.ready ? url : '',
    thumbnailUrl: photo.ready
      ? photo.thumbnail_ready
        ? url + '?variant=thumbnail'
        : '/thumbnail-pending.svg'
      : null,
    thumbnailHash: null,
    tags: text?.tags ?? null,
    exif: facts
      ? {
          Rating: text?.rating ?? undefined,
          Model: facts.camera ?? undefined,
          LensModel: facts.lens ?? undefined,
          ExposureTime: facts.exposure_seconds ?? undefined,
          FNumber: facts.aperture ?? undefined,
          ISO: facts.iso ?? undefined,
          FocalLength: facts.focal_length_mm ?? undefined,
          MeteringMode: undefined,
          WhiteBalance: undefined,
          WBShiftAB: undefined,
          WBShiftGM: undefined,
          WhiteBalanceFineTune: undefined,
          SensingMethod: undefined,
          FocalPlaneXResolution: undefined,
          FocalPlaneYResolution: undefined,
          FocalPlaneResolutionUnit: undefined,
          GPSAltitude: undefined,
          GPSLatitude: facts.gps_latitude ?? undefined,
          GPSLongitude: facts.gps_longitude ?? undefined,
          GPSAltitudeRef: undefined,
          GPSLatitudeRef: undefined,
          GPSLongitudeRef: undefined,
        }
      : null,
    latitude: facts?.gps_latitude ?? null,
    longitude: facts?.gps_longitude ?? null,
    country: null,
    city: null,
    locationName: null,
    geocoding: null,
    isLivePhoto: 0,
    livePhotoVideoUrl: null,
  }
}

export function presentAlbum(
  album: Album,
  position = 0,
): Omit<GalleryAlbum, 'id'> & {
  id: string
  photoIds: string[]
} {
  const text = album.text.published
  const date = new Date(album.created_at * 1000).toISOString()
  return {
    id: album.id,
    slug: text?.slug ?? undefined,
    title: text?.title || '待审核相册',
    description: text?.description ?? null,
    coverPhotoId: text?.photo_ids[0] ?? null,
    photoIds: text?.photo_ids ?? [],
    isHidden: !album.shared,
    position,
    createdAt: date,
    updatedAt: date,
    hasPassword: false,
  }
}
