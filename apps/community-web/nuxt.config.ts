import { fileURLToPath } from 'node:url'
import { galleryFontFamilies } from '../../packages/gallery/fonts'
import { dayjsLocales } from '../../packages/gallery/i18n/i18n.options'

const galleryPages = fileURLToPath(
  new URL('../../packages/gallery/app/pages/', import.meta.url),
)

const consolePages = fileURLToPath(
  new URL('../../packages/console/app/pages/dashboard/', import.meta.url),
)

export default defineNuxtConfig({
  extends: ['../../packages/console', '../../packages/gallery'],
  dir: { shared: '../../packages/gallery/shared' },
  compatibilityDate: '2025-07-15',
  devtools: { enabled: false },
  features: {
    // 登录页带着 Astryx 整套样式（约 700 kB），不内联进 HTML，改为可缓存的外链。
    inlineStyles: (id) => !id?.includes('/pages/index.vue'),
  },
  sourcemap: { client: false, server: false },
  nitro: { sourceMap: false },
  vite: { ssr: { noExternal: ['@indoorequal/vue-maplibre-gl'] } },
  modules: [
    'reka-ui/nuxt',
    '@nuxt/ui',
    '@nuxt/fonts',
    '@nuxt/icon',
    '@pinia/nuxt',
    'motion-v/nuxt',
    '@vueuse/nuxt',
    'dayjs-nuxt',
    '@nuxtjs/i18n',
    'nuxt-mapbox',
    'nuxt-maplibre',
    'nuxt-gtag',
  ],
  runtimeConfig: {
    communityApiOrigin: 'http://127.0.0.1:18330',
    public: {
      gallery: {
        accountPaths: true,
        mapStyle: '',
        sourceUrl:
          'https://github.com/syntrofic/chronoframe-community/tree/v1.3.1-community.7',
      },
      VERSION: '1.3.1-community.7',
      console: {
        apiBase: '',
        signInPath: '/',
        galleryPath: '/',
        navigation: [] as unknown[],
      },
      mapbox: { accessToken: '' },
    },
  },
  gtag: { enabled: false },
  app: {
    head: {
      titleTemplate: '%s · ChronoFrame',
      meta: [{ name: 'referrer', content: 'same-origin' }],
      link: [{ rel: 'icon', type: 'image/svg+xml', href: '/favicon.svg' }],
    },
  },
  i18n: { defaultLocale: 'zh-Hans' },
  dayjs: {
    locales: dayjsLocales,
    plugins: [
      'relativeTime',
      'utc',
      'timezone',
      'duration',
      'localizedFormat',
      'isBetween',
    ],
    defaultTimezone: 'Asia/Shanghai',
  },
  colorMode: { storageKey: 'cframe-color-mode' },
  icon: { serverBundle: 'local', clientBundle: { scan: true } },
  fonts: { families: galleryFontFamilies },
  hooks: {
    'pages:extend'(pages) {
      for (let index = pages.length - 1; index >= 0; index--) {
        const file = pages[index]?.file
        if (file?.startsWith(galleryPages) || file?.startsWith(consolePages)) {
          pages.splice(index, 1)
        }
      }
      for (const [name, path, view] of [
        ['account-gallery', '/:user', 'index.vue'],
        ['account-photos', '/:user/photos', 'photos.vue'],
        ['account-photo', '/:user/photos/:slug', '[...slug].vue'],
        ['account-albums', '/:user/albums', 'albums/index.vue'],
        ['account-album', '/:user/albums/:albumId', 'albums/[albumId].vue'],
        ['account-globe', '/:user/globe', 'globe.vue'],
      ] as const) {
        pages.push({
          name,
          path,
          file: galleryPages + view,
          meta: { accountGallery: true },
        })
      }
      for (const [name, suffix, view] of [
        ['account-console', '', 'index.vue'],
        ['account-console-photos', '/photos', 'photos.vue'],
        ['account-console-albums', '/albums', 'albums.vue'],
        ['account-console-queue', '/queue', 'queue.vue'],
        [
          'account-console-settings',
          '/settings/general',
          'settings/general.vue',
        ],
      ] as const) {
        pages.push({
          name,
          path: '/:user/manage' + suffix,
          file: consolePages + view,
          meta: { accountConsole: true },
        })
      }
    },
  },
})
