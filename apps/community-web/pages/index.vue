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
const loginButton = computed<ButtonProps>(() => ({
  icon: 'tabler:login',
  trailingIcon: 'tabler:arrow-right',
  label: '登录或注册',
  size: 'lg',
  color: 'neutral',
  variant: 'subtle',
  block: true,
  to: '/api/auth/login',
  external: true,
  disabled: !state.value?.casdoor_available,
}))
const actions = computed<ButtonProps[]>(() =>
  galleryPath.value
    ? [
        {
          icon: 'tabler:photo',
          trailingIcon: 'tabler:arrow-right',
          color: 'neutral',
          variant: 'subtle',
          size: 'lg',
          block: true,
          label: '进入我的图库',
          to: galleryPath.value,
        },
      ]
    : onboardingPath.value
      ? [
          {
            icon: 'tabler:sparkles',
            trailingIcon: 'tabler:arrow-right',
            color: 'neutral',
            variant: 'subtle',
            size: 'lg',
            block: true,
            label: '完成画廊初始化',
            to: onboardingPath.value,
          },
        ]
      : [loginButton.value],
)

async function useDevSession() {
  sessionStorage.setItem('gallery-dev-session', devToken.value.trim())
  await fetchSession()
}
</script>

<template>
  <main
    class="flex min-h-svh w-full flex-col items-center justify-center px-5 py-12"
  >
    <AuthForm
      title="ChronoFrame 公益相册"
      subtitle="联觉律动提供的公益照片托管服务"
      providers-only
      :providers="actions"
    >
      <template #description>
        <p class="text-center text-sm leading-relaxed text-muted">
          在个人图库里整理照片，按相册决定是否公开分享。公开内容经审核后展示，每个账号可存放
          2666 张照片。
        </p>
      </template>
    </AuthForm>
    <a
      :href="sourceUrl"
      class="mt-4 text-xs text-muted hover:underline"
      >本版本源代码 · AGPL-3.0</a
    >
    <p
      v-if="route.query.login === 'failed'"
      class="mt-4 text-sm text-error"
      role="status"
    >
      登录未完成，请重试。
    </p>
    <p
      v-else-if="
        !galleryPath && !state?.casdoor_available && !state?.dev_sessions
      "
      class="mt-4 text-sm text-muted"
      role="status"
    >
      登录暂不可用，请稍后重试。
    </p>
    <form
      v-if="state?.dev_sessions && !galleryPath"
      class="mt-4 flex items-end gap-2"
      @submit.prevent="useDevSession"
    >
      <UFormField label="开发会话">
        <UInput
          v-model="devToken"
          type="password"
          required
        />
      </UFormField>
      <UButton
        type="submit"
        variant="soft"
        >连接</UButton
      >
    </form>
  </main>
</template>
