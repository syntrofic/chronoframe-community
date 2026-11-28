import { PUBLIC_GALLERY_DEFAULTS } from '@chronoframe/contracts/gallery-settings'
import type { GalleryProfile } from '../composables/useGallery'

export function communitySettings(
  username: string,
  mapStyle: string,
  profile?: GalleryProfile | null,
) {
  return {
    ...PUBLIC_GALLERY_DEFAULTS,
    app: {
      ...PUBLIC_GALLERY_DEFAULTS.app,
      title: profile?.displayName || username || 'ChronoFrame',
      slogan: profile?.slogan || '',
      author: profile?.author || '',
      homeView: profile?.homeView || 'photos',
      avatarUrl: profile?.avatarUrl || '',
      'appearance.theme': profile?.theme || 'system',
      reactionsEnabled: false,
    },
    map: { ...PUBLIC_GALLERY_DEFAULTS.map, 'maplibre.style': mapStyle },
    system: { ...PUBLIC_GALLERY_DEFAULTS.system, 'upload.maxFileSize': 20 },
  }
}
