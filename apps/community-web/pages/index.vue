<script setup lang="ts">
import type { ButtonProps } from '@nuxt/ui'

useHead({ title: '公益相册' })
const { state, fetch: fetchSession } = useUserSession()
const route = useRoute()
const sourceUrl = useRuntimeConfig().public.gallery.sourceUrl
const devToken = ref('')

const galleryPath = computed(() =>
  state.value?.username && state.value.initialized
    ? '/' + encodeURIComponent(state.value.username) + '/'
    : null,
)
const onboardingPath = computed(() =>
  state.value?.username && state.value.initialized === false
    ? '/onboarding'
    : null,
)

const primaryAction = computed<ButtonProps>(() => {
  if (galleryPath.value) {
    return {
      icon: 'tabler:photo',
      trailingIcon: 'tabler:arrow-right',
      label: '进入我的图库',
      size: 'xl',
      color: 'neutral',
      variant: 'solid',
      to: galleryPath.value,
      class: 'landing-primary-button',
    }
  }
  if (onboardingPath.value) {
    return {
      icon: 'tabler:sparkles',
      trailingIcon: 'tabler:arrow-right',
      label: '完成画廊初始化',
      size: 'xl',
      color: 'neutral',
      variant: 'solid',
      to: onboardingPath.value,
      class: 'landing-primary-button',
    }
  }
  return {
    icon: 'tabler:login',
    trailingIcon: 'tabler:arrow-right',
    label: '登录或注册',
    size: 'xl',
    color: 'neutral',
    variant: 'solid',
    to: '/api/auth/login',
    external: true,
    disabled: !state.value?.casdoor_available,
    class: 'landing-primary-button',
  }
})

const facts = [
  { icon: 'tabler:shield-check', label: '公开前审核' },
  { icon: 'tabler:lock-square-rounded', label: '未分享不公开' },
  { icon: 'tabler:heart-handshake', label: '免费公益服务' },
]

async function useDevSession() {
  sessionStorage.setItem('gallery-dev-session', devToken.value.trim())
  await fetchSession()
}
</script>

<template>
  <main
    class="landing-page flex h-svh flex-col overflow-hidden bg-[#FFFFFF] text-[#0A0A0A]"
  >
    <header
      class="flex h-16 shrink-0 items-center justify-between border-b border-[#0A0A0A]/10 px-5 sm:px-8"
    >
      <div class="flex items-center gap-3">
        <img
          src="/web-app-manifest-192x192.png"
          alt=""
          class="size-9 rounded-full object-cover ring-1 ring-[#0A0A0A]/15"
        />
        <span class="text-sm font-semibold tracking-tight sm:text-base">
          ChronoFrame 公益相册
        </span>
      </div>
      <a
        :href="sourceUrl"
        target="_blank"
        rel="noreferrer"
        class="hidden rounded-full px-3 py-2 text-sm font-medium text-[#0A0A0A]/70 transition hover:bg-[#F5F5F5] hover:text-[#0A0A0A] focus-visible:outline-2 focus-visible:outline-offset-3 focus-visible:outline-[#0A0A0A] sm:inline-flex"
        >源代码</a
      >
    </header>

    <section
      class="grid min-h-0 flex-1 lg:grid-cols-[0.82fr_1.18fr]"
      aria-labelledby="landing-title"
    >
      <div
        class="flex min-h-0 items-center px-5 py-5 sm:px-8 lg:px-14 lg:py-8 xl:px-20"
      >
        <div class="w-full max-w-xl">
          <p
            class="text-sm font-semibold tracking-[0.22em] text-[#737373] uppercase"
          >
            免费公益相册
          </p>
          <h1
            id="landing-title"
            class="mt-4 text-balance text-4xl font-bold leading-[1.03] tracking-[-0.045em] text-[#0A0A0A] sm:text-5xl xl:text-6xl"
          >
            把照片整理成一座公开画廊。
          </h1>
          <p
            class="mt-5 max-w-lg text-pretty text-base leading-8 text-[#737373] sm:text-lg"
          >
            上传作品，整理照片墙和相册，再决定哪些内容公开。公开前会经过审核，未分享的照片仍然只属于你。
          </p>

          <div class="mt-7 flex flex-wrap items-center gap-4">
            <UButton
              v-bind="primaryAction"
              class="rounded-md px-6"
              data-landing-action="hero"
            />
            <p class="text-sm font-medium text-[#737373]">
              统一登录入口，支持注册新账号
            </p>
          </div>

          <p
            v-if="route.query.login === 'failed'"
            class="mt-4 text-sm font-medium text-error"
            role="status"
          >
            登录未完成，请重试。
          </p>
          <p
            v-else-if="
              !galleryPath && !state?.casdoor_available && !state?.dev_sessions
            "
            class="mt-4 text-sm text-[#737373]"
            role="status"
          >
            登录暂不可用，请稍后重试。
          </p>

          <ul
            class="mt-7 hidden flex-wrap gap-x-5 gap-y-2 sm:flex"
            aria-label="服务特点"
          >
            <li
              v-for="fact in facts"
              :key="fact.label"
              class="flex items-center gap-2 text-sm font-semibold text-[#0A0A0A]/76"
            >
              <Icon
                :name="fact.icon"
                class="size-4 text-[#737373]"
              />
              {{ fact.label }}
            </li>
          </ul>

          <form
            v-if="state?.dev_sessions && !galleryPath"
            class="mt-6 flex max-w-md items-end gap-2 rounded-2xl border border-[#0A0A0A]/12 bg-white/55 p-3"
            @submit.prevent="useDevSession"
          >
            <UFormField
              label="开发会话"
              class="flex-1"
            >
              <UInput
                v-model="devToken"
                type="password"
                required
                class="w-full"
              />
            </UFormField>
            <UButton
              type="submit"
              variant="soft"
              >连接</UButton
            >
          </form>
        </div>
      </div>

      <div
        class="flex min-h-0 items-center justify-center border-t border-[#0A0A0A]/10 bg-[#FAFAFA] p-4 sm:p-6 lg:border-t-0 lg:border-l lg:p-10"
      >
        <figure
          class="w-full max-w-[920px] overflow-hidden rounded-xl border border-[#0A0A0A]/12 bg-white shadow-[0_18px_44px_rgba(0,0,0,0.08)]"
          aria-label="公开风景示例画廊界面截图"
        >
          <div
            class="flex h-10 items-center gap-3 border-b border-[#0A0A0A]/10 bg-[#FAFAFA] px-4"
          >
            <span
              class="flex gap-1.5"
              aria-hidden="true"
            >
              <span class="size-2.5 rounded-full bg-[#D4D4D4]" />
              <span class="size-2.5 rounded-full bg-[#A3A3A3]" />
              <span class="size-2.5 rounded-full bg-[#D4D4D4]" />
            </span>
            <span class="truncate text-xs font-semibold text-[#0A0A0A]/62">
              gallery.syntrofic.com/demo · 公开风景示例
            </span>
          </div>
          <img
            src="/images/gallery-live-screenshot.webp"
            alt="使用公开风景照片呈现的 ChronoFrame 公益相册真实界面截图"
            class="block w-full"
            decoding="async"
          />
        </figure>
      </div>
    </section>

    <footer
      class="flex min-h-14 shrink-0 flex-col justify-center border-t border-[#0A0A0A]/10 bg-[#FFFFFF] px-5 py-2 text-xs text-[#737373] sm:px-8 md:flex-row md:items-center md:justify-between"
    >
      <p>
        由
        <a
          href="https://www.syntrofic.com"
          target="_blank"
          rel="noreferrer"
          class="font-semibold text-[#0A0A0A] underline decoration-[#D4D4D4] underline-offset-4 hover:decoration-[#0A0A0A]"
          >上海联觉律动科技有限公司</a
        >
        （Syntrofic）提供服务 ·
        <a
          href="mailto:contact@syntrofic.com"
          class="underline decoration-[#D4D4D4] underline-offset-4 hover:decoration-[#0A0A0A]"
          >contact@syntrofic.com</a
        >
      </p>
      <a
        :href="sourceUrl"
        target="_blank"
        rel="noreferrer"
        class="mt-1 font-medium underline decoration-[#D4D4D4] underline-offset-4 hover:decoration-[#0A0A0A] md:mt-0"
        >本版本源代码 · AGPL-3.0</a
      >
    </footer>
  </main>
</template>

<style scoped>
.landing-page {
  font-family:
    ui-sans-serif,
    system-ui,
    -apple-system,
    BlinkMacSystemFont,
    'Segoe UI',
    'Noto Sans SC',
    sans-serif;
}

.landing-page ::selection {
  background: #e5e5e5;
  color: #262626;
}

.landing-primary-button {
  background: #0a0a0a;
  color: white;
}

.landing-primary-button:hover {
  background: #262626;
}
</style>
