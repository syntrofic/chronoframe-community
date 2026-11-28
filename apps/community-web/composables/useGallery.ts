export interface Session {
  id: string | null
  username: string | null
  initialized: boolean
  casdoor_available: boolean
  dev_sessions: boolean
}

export interface GalleryProfile {
  displayName: string
  author: string
  slogan: string
  homeView: 'photos' | 'albums'
  theme: 'light' | 'dark' | 'system'
  avatarUrl?: string | null
}

export interface TextDraft {
  title: string
  description: string
  tags?: string[]
  rating?: number | null
}

export interface AlbumDraft extends TextDraft {
  slug?: string | null
  public: boolean
  photo_ids: string[]
}

export interface Review<T> {
  published: T | null
  draft?: T
  review_state: 'pending' | 'approved' | 'rejected'
  reason?: string
}

export interface Photo {
  id: string
  state: string
  created_at: number
  ready: boolean
  thumbnail_ready: boolean
  thumbnail_hash?: string | null
  bytes: number | null
  width: number | null
  height: number | null
  failure: string | null
  image_reason: string | null
  text: Review<TextDraft>
  source: {
    bytes: number | null
    width: number | null
    height: number | null
    orientation?: number | null
    captured_at: string | null
    camera: string | null
    camera_make?: string | null
    camera_model?: string | null
    lens_make?: string | null
    lens: string | null
    exposure_seconds: number | null
    aperture: number | null
    iso: number | null
    focal_length_mm: number | null
    gps_latitude: number | null
    gps_longitude: number | null
  } | null
}

export interface Album {
  id: string
  shared: boolean
  created_at: number
  text: Review<AlbumDraft>
}

export function useGallery() {
  function headers() {
    const token = import.meta.client
      ? sessionStorage.getItem('gallery-dev-session')
      : null
    return token ? { Authorization: `Bearer ${token}` } : undefined
  }
  return { headers }
}
