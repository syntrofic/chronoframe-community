import dayjsLocale_zhCN from 'dayjs/locale/zh-cn'
import dayjsLocale_zhTW from 'dayjs/locale/zh-tw'
import dayjsLocale_zhHK from 'dayjs/locale/zh-hk'

/** Keep document and calendar language aligned with the gallery language switcher. */
export function useGalleryLocale() {
  const { $i18n } = useNuxtApp()
  const dayjs = useDayjs()
  const locale = computed(() => $i18n.locale.value)
  useHead({ htmlAttrs: { lang: locale } })
  watchEffect(() => {
    dayjs.locale('zh-Hans', dayjsLocale_zhCN)
    dayjs.locale('zh-Hant-TW', dayjsLocale_zhTW)
    dayjs.locale('zh-Hant-HK', dayjsLocale_zhHK)
    dayjs.locale(locale.value)
  })
}
