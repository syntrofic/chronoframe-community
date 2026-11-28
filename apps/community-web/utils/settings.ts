import { PUBLIC_GALLERY_DEFAULTS } from '@chronoframe/contracts/gallery-settings'

export function communitySettings(username: string, mapStyle: string) {
  return {
    ...PUBLIC_GALLERY_DEFAULTS,
    app: {
      ...PUBLIC_GALLERY_DEFAULTS.app,
      title: username || 'ChronoFrame',
      reactionsEnabled: false,
    },
    map: { ...PUBLIC_GALLERY_DEFAULTS.map, 'maplibre.style': mapStyle },
    system: { ...PUBLIC_GALLERY_DEFAULTS.system, 'upload.maxFileSize': 20 },
  }
}
